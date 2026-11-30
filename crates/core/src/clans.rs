use chrono::{DateTime, Duration, Utc};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};

use crate::audit::{AuditAction, AuditEvent, AuditLog, AuditRecord};
use crate::error::{ClanError, is_unique_violation};
use crate::model::{
    Actor, CLAN_COLUMNS, Clan, ClanId, ClanMember, ClanMemberRow, ClanRow, ClanSummary, GuildId, Invite,
    InviteRow, JoinRequest, JoinRequestRow, Membership, Rank, RoleId, UserId,
};
use crate::naming::validate_clan_name;
use crate::roles::{RoleColors, RoleGateway, RoleIcon};
use crate::settings::{GuildSettings, SettingsStore};

pub type ClanResult<T> = Result<T, ClanError>;

pub const MAX_PENDING_REQUESTS_PER_USER: i64 = 3;
pub const MAX_DESCRIPTION_LENGTH: usize = 200;
pub const SYSTEM_ACTOR: UserId = 0;
const REJOIN_COOLDOWN: &str = "rejoin";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileChanges {
    pub description: Option<Option<String>>,
    pub recruiting: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Departure {
    WasNotInClan,
    Removed { clan: Clan },
    LeadershipPassed { clan: Clan, new_leader: UserId },
    Disbanded { clan: Clan },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoleRepair {
    pub granted: Vec<RoleId>,
    pub revoked: Vec<RoleId>,
}

pub struct ClanService<R: RoleGateway> {
    pool: PgPool,
    roles: R,
    settings: SettingsStore,
    audit: AuditLog,
}

struct Journal {
    records: Vec<AuditRecord>,
}

impl<R: RoleGateway> ClanService<R> {
    pub fn new(pool: PgPool, roles: R) -> Self {
        ClanService {
            settings: SettingsStore::new(pool.clone()),
            audit: AuditLog::new(pool.clone()),
            pool,
            roles,
        }
    }

    pub fn settings(&self) -> &SettingsStore {
        &self.settings
    }

    pub fn audit(&self) -> &AuditLog {
        &self.audit
    }

    pub fn roles(&self) -> &R {
        &self.roles
    }

    pub async fn membership_of(&self, guild_id: GuildId, user_id: UserId) -> ClanResult<Option<Membership>> {
        let mut connection = self.pool.acquire().await?;
        membership_of(&mut connection, guild_id, user_id, false).await
    }

    pub async fn clan(&self, clan_id: ClanId) -> ClanResult<Clan> {
        let mut connection = self.pool.acquire().await?;
        clan_by_id(&mut connection, clan_id, false).await
    }

    pub async fn clan_named(&self, guild_id: GuildId, name: &str) -> ClanResult<Option<Clan>> {
        let row: Option<ClanRow> = sqlx::query_as(trusted_sql!(
            "SELECT {CLAN_COLUMNS} FROM clans WHERE guild_id = $1 AND lower(name) = lower($2)"
        ))
        .bind(guild_id as i64)
        .bind(name.trim())
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(Clan::from))
    }

    pub async fn clan_with_role(&self, role_id: RoleId) -> ClanResult<Option<Clan>> {
        let row: Option<ClanRow> = sqlx::query_as(trusted_sql!("SELECT {CLAN_COLUMNS} FROM clans WHERE role_id = $1"))
            .bind(role_id as i64)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(Clan::from))
    }

    pub async fn roster(&self, clan_id: ClanId) -> ClanResult<Vec<ClanMember>> {
        let rows: Vec<ClanMemberRow> = sqlx::query_as(
            "SELECT user_id, rank, joined_at FROM clan_members WHERE clan_id = $1
             ORDER BY CASE rank WHEN 'leader' THEN 0 WHEN 'manager' THEN 1 ELSE 2 END, joined_at",
        )
        .bind(clan_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(ClanMember::from).collect())
    }

    pub async fn clans_page(&self, guild_id: GuildId, page: i64, per_page: i64) -> ClanResult<(Vec<ClanSummary>, i64)> {
        let total: i64 = sqlx::query_scalar("SELECT count(*) FROM clans WHERE guild_id = $1")
            .bind(guild_id as i64)
            .fetch_one(&self.pool)
            .await?;
        let rows: Vec<(i64, Option<i64>, i64)> = sqlx::query_as(
            "SELECT c.id,
                    (SELECT user_id FROM clan_members WHERE clan_id = c.id AND rank = 'leader'),
                    (SELECT count(*) FROM clan_members WHERE clan_id = c.id)
             FROM clans c
             WHERE c.guild_id = $1
             ORDER BY (SELECT count(*) FROM clan_members WHERE clan_id = c.id) DESC, c.created_at
             LIMIT $2 OFFSET $3",
        )
        .bind(guild_id as i64)
        .bind(per_page)
        .bind(page.max(0) * per_page)
        .fetch_all(&self.pool)
        .await?;

        let mut summaries = Vec::with_capacity(rows.len());
        for (clan_id, leader_id, member_count) in rows {
            summaries.push(ClanSummary {
                clan: self.clan(clan_id).await?,
                leader_id: leader_id.map(|id| id as u64),
                member_count,
            });
        }
        Ok((summaries, total))
    }

    pub async fn clans_matching(&self, guild_id: GuildId, query: &str, limit: i64) -> ClanResult<Vec<Clan>> {
        let rows: Vec<ClanRow> = sqlx::query_as(trusted_sql!(
            "SELECT {CLAN_COLUMNS} FROM clans
             WHERE guild_id = $1 AND name ILIKE '%' || $2 || '%'
             ORDER BY position(lower($2) IN lower(name)), name
             LIMIT $3"
        ))
        .bind(guild_id as i64)
        .bind(query.replace(['%', '_'], ""))
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(Clan::from).collect())
    }

    pub async fn pending_invites_for(&self, guild_id: GuildId, user_id: UserId) -> ClanResult<Vec<Invite>> {
        let rows: Vec<InviteRow> = sqlx::query_as(
            "SELECT i.id, i.clan_id, c.name AS clan_name, i.user_id, i.invited_by, i.status, i.expires_at
             FROM clan_invites i JOIN clans c ON c.id = i.clan_id
             WHERE i.guild_id = $1 AND i.user_id = $2 AND i.status = 'pending' AND i.expires_at > now()
             ORDER BY i.created_at DESC",
        )
        .bind(guild_id as i64)
        .bind(user_id as i64)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(Invite::from).collect())
    }

    pub async fn pending_requests_for(&self, clan_id: ClanId) -> ClanResult<Vec<JoinRequest>> {
        let rows: Vec<JoinRequestRow> = sqlx::query_as(
            "SELECT r.id, r.clan_id, c.name AS clan_name, r.user_id, r.status, r.created_at
             FROM clan_join_requests r JOIN clans c ON c.id = r.clan_id
             WHERE r.clan_id = $1 AND r.status = 'pending'
             ORDER BY r.created_at",
        )
        .bind(clan_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(JoinRequest::from).collect())
    }

    pub async fn invites_turned_off(&self, guild_id: GuildId, user_id: UserId) -> ClanResult<bool> {
        let turned_off: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM invite_opt_outs WHERE guild_id = $1 AND user_id = $2)",
        )
        .bind(guild_id as i64)
        .bind(user_id as i64)
        .fetch_one(&self.pool)
        .await?;
        Ok(turned_off)
    }

    pub async fn set_invites_turned_off(&self, guild_id: GuildId, user_id: UserId, turned_off: bool) -> ClanResult<()> {
        let statement = if turned_off {
            "INSERT INTO invite_opt_outs (guild_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING"
        } else {
            "DELETE FROM invite_opt_outs WHERE guild_id = $1 AND user_id = $2"
        };
        sqlx::query(statement)
            .bind(guild_id as i64)
            .bind(user_id as i64)
            .execute(&self.pool)
            .await?;
        if turned_off {
            sqlx::query(
                "UPDATE clan_invites SET status = 'declined'
                 WHERE guild_id = $1 AND user_id = $2 AND status = 'pending'",
            )
            .bind(guild_id as i64)
            .bind(user_id as i64)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    pub async fn create_clan(&self, actor: &Actor, requested_name: &str) -> ClanResult<Clan> {
        let settings = self.settings.for_guild(actor.guild_id).await?;
        let is_staff = settings.treats_as_staff(actor);
        match settings.creator_role_id {
            None if !is_staff => return Err(ClanError::CreationNotConfigured),
            Some(role_id) if !is_staff && !actor.has_role(Some(role_id)) => {
                return Err(ClanError::MissingCreatorRole { role_id });
            }
            _ => {}
        }
        let name = validate_clan_name(requested_name, &settings.blocked_words).map_err(ClanError::InvalidName)?;

        let mut transaction = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(actor.guild_id as i64)
            .execute(&mut *transaction)
            .await?;

        if let Some(membership) = membership_of(&mut transaction, actor.guild_id, actor.user_id, true).await? {
            return Err(ClanError::AlreadyInClan { clan_name: membership.clan.name });
        }
        ensure_no_rejoin_cooldown(&mut transaction, actor.guild_id, actor.user_id).await?;

        let clan_count: i64 = sqlx::query_scalar("SELECT count(*) FROM clans WHERE guild_id = $1")
            .bind(actor.guild_id as i64)
            .fetch_one(&mut *transaction)
            .await?;
        if clan_count >= i64::from(settings.max_clans) {
            return Err(ClanError::ServerClanLimit { limit: settings.max_clans });
        }
        if clan_name_taken(&mut transaction, actor.guild_id, &name, None).await?
            || self.roles.role_name_in_use(actor.guild_id, &name, None).await?
        {
            return Err(ClanError::NameTaken);
        }

        let role_id = self.roles.create_clan_role(actor.guild_id, &name, settings.anchor_role_id).await?;

        let inserted = async {
            let row: ClanRow = sqlx::query_as(trusted_sql!(
                "INSERT INTO clans (guild_id, name, role_id) VALUES ($1, $2, $3) RETURNING {CLAN_COLUMNS}"
            ))
            .bind(actor.guild_id as i64)
            .bind(&name)
            .bind(role_id as i64)
            .fetch_one(&mut *transaction)
            .await?;
            let clan = Clan::from(row);
            insert_member(&mut transaction, &clan, actor.user_id, Rank::Leader).await?;
            let record = self
                .audit
                .write(
                    &mut transaction,
                    AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::ClanCreated, &clan.name).clan(clan.id),
                )
                .await?;
            transaction.commit().await?;
            Ok::<_, sqlx::Error>((clan, record))
        }
        .await;

        match inserted {
            Ok((clan, record)) => {
                self.audit.announce([record]);
                self.grant_quietly(clan.guild_id, actor.user_id, clan.role_id).await;
                Ok(clan)
            }
            Err(error) => {
                if let Err(cleanup_error) = self.roles.delete_role(actor.guild_id, role_id).await {
                    tracing::warn!(%cleanup_error, role_id, "could not remove role after failed clan creation");
                }
                if is_unique_violation(&error, "clans_unique_name_per_guild") {
                    Err(ClanError::NameTaken)
                } else if is_unique_violation(&error, "clan_members_pkey") {
                    Err(ClanError::AlreadyInClan { clan_name: name })
                } else {
                    Err(error.into())
                }
            }
        }
    }

    pub async fn invite_member(&self, actor: &Actor, target_id: UserId, target_is_bot: bool) -> ClanResult<Invite> {
        let settings = self.settings.for_guild(actor.guild_id).await?;
        if target_is_bot {
            return Err(ClanError::BotsCannotJoin);
        }
        if target_id == actor.user_id {
            return Err(ClanError::CannotTargetSelf);
        }

        let mut transaction = self.pool.begin().await?;
        let membership = require_rank(&mut transaction, actor, Rank::Manager).await?;
        let clan = lock_clan(&mut transaction, membership.clan.id).await?;

        if membership_of(&mut transaction, actor.guild_id, target_id, false).await?.is_some() {
            return Err(ClanError::TargetAlreadyInClan);
        }
        if self.invites_turned_off(actor.guild_id, target_id).await? {
            return Err(ClanError::InvitesTurnedOff);
        }
        if member_count(&mut transaction, clan.id).await? >= i64::from(settings.max_members) {
            return Err(ClanError::ClanFull { limit: settings.max_members });
        }
        let invites_today: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM clan_invites WHERE clan_id = $1 AND created_at > now() - interval '1 day'",
        )
        .bind(clan.id)
        .fetch_one(&mut *transaction)
        .await?;
        if invites_today >= i64::from(settings.daily_invite_limit) {
            return Err(ClanError::DailyInviteLimit { limit: settings.daily_invite_limit });
        }

        sqlx::query(
            "UPDATE clan_invites SET status = 'expired'
             WHERE clan_id = $1 AND user_id = $2 AND status = 'pending' AND expires_at <= now()",
        )
        .bind(clan.id)
        .bind(target_id as i64)
        .execute(&mut *transaction)
        .await?;

        let expires_at = Utc::now() + Duration::minutes(i64::from(settings.invite_ttl_minutes));
        let invite_id: i64 = sqlx::query_scalar(
            "INSERT INTO clan_invites (clan_id, guild_id, user_id, invited_by, expires_at)
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(clan.id)
        .bind(actor.guild_id as i64)
        .bind(target_id as i64)
        .bind(actor.user_id as i64)
        .bind(expires_at)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|error| {
            if is_unique_violation(&error, "clan_invites_one_pending") {
                ClanError::InviteAlreadyPending
            } else {
                error.into()
            }
        })?;

        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::InviteSent, &clan.name)
                    .clan(clan.id)
                    .target(target_id),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);

        Ok(Invite {
            id: invite_id,
            clan_id: clan.id,
            clan_name: clan.name,
            user_id: target_id,
            invited_by: actor.user_id,
            expires_at,
        })
    }

    pub async fn accept_invite(&self, actor: &Actor, invite_id: i64) -> ClanResult<Membership> {
        let settings = self.settings.for_guild(actor.guild_id).await?;
        let mut transaction = self.pool.begin().await?;
        let invite = lock_invite(&mut transaction, invite_id).await?;

        if invite.user_id as u64 != actor.user_id {
            return Err(ClanError::InviteNotForYou);
        }
        if invite.status != "pending" {
            return Err(ClanError::InviteNotFound);
        }
        if invite.expires_at <= Utc::now() {
            set_invite_status(&mut transaction, invite_id, "expired").await?;
            transaction.commit().await?;
            return Err(ClanError::InviteExpired);
        }

        let clan = lock_clan(&mut transaction, invite.clan_id).await?;
        let membership = self
            .admit(&mut transaction, &settings, &clan, actor.user_id, actor.user_id)
            .await
            .map_err(|error| match error {
                ClanError::TargetAlreadyInClan => ClanError::AlreadyInClan { clan_name: String::from("a clan") },
                other => other,
            })?;
        set_invite_status(&mut transaction, invite_id, "accepted").await?;

        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::InviteAccepted, &clan.name)
                    .clan(clan.id)
                    .detail("invited_by", invite.invited_by),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);

        self.grant_quietly(clan.guild_id, actor.user_id, clan.role_id).await;
        Ok(membership)
    }

    pub async fn decline_invite(&self, actor: &Actor, invite_id: i64) -> ClanResult<Invite> {
        let mut transaction = self.pool.begin().await?;
        let invite = lock_invite(&mut transaction, invite_id).await?;
        if invite.user_id as u64 != actor.user_id {
            return Err(ClanError::InviteNotForYou);
        }
        if invite.status != "pending" {
            return Err(ClanError::InviteNotFound);
        }
        set_invite_status(&mut transaction, invite_id, "declined").await?;
        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::InviteDeclined, &invite.clan_name)
                    .clan(invite.clan_id),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);
        Ok(Invite::from(&invite))
    }

    pub async fn revoke_invite(&self, actor: &Actor, invite_id: i64) -> ClanResult<Invite> {
        let mut transaction = self.pool.begin().await?;
        let invite = lock_invite(&mut transaction, invite_id).await?;
        let membership = require_rank(&mut transaction, actor, Rank::Manager).await?;
        if membership.clan.id != invite.clan_id {
            return Err(ClanError::InviteNotFound);
        }
        if invite.status != "pending" {
            return Err(ClanError::InviteNotFound);
        }
        set_invite_status(&mut transaction, invite_id, "revoked").await?;
        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::InviteRevoked, &invite.clan_name)
                    .clan(invite.clan_id)
                    .target(invite.user_id as u64),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);
        Ok(Invite::from(&invite))
    }

    pub async fn request_to_join(&self, actor: &Actor, clan_id: ClanId) -> ClanResult<JoinRequest> {
        let settings = self.settings.for_guild(actor.guild_id).await?;
        let mut transaction = self.pool.begin().await?;

        if let Some(membership) = membership_of(&mut transaction, actor.guild_id, actor.user_id, false).await? {
            return Err(ClanError::AlreadyInClan { clan_name: membership.clan.name });
        }
        ensure_no_rejoin_cooldown(&mut transaction, actor.guild_id, actor.user_id).await?;

        let clan = clan_by_id(&mut transaction, clan_id, false).await?;
        if clan.guild_id != actor.guild_id {
            return Err(ClanError::ClanNotFound);
        }
        if !clan.recruiting {
            return Err(ClanError::NotRecruiting);
        }
        if member_count(&mut transaction, clan.id).await? >= i64::from(settings.max_members) {
            return Err(ClanError::ClanFull { limit: settings.max_members });
        }
        let pending_requests: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM clan_join_requests WHERE guild_id = $1 AND user_id = $2 AND status = 'pending'",
        )
        .bind(actor.guild_id as i64)
        .bind(actor.user_id as i64)
        .fetch_one(&mut *transaction)
        .await?;
        if pending_requests >= MAX_PENDING_REQUESTS_PER_USER {
            return Err(ClanError::TooManyRequests { limit: MAX_PENDING_REQUESTS_PER_USER });
        }

        let (request_id, created_at): (i64, DateTime<Utc>) = sqlx::query_as(
            "INSERT INTO clan_join_requests (clan_id, guild_id, user_id) VALUES ($1, $2, $3)
             RETURNING id, created_at",
        )
        .bind(clan.id)
        .bind(actor.guild_id as i64)
        .bind(actor.user_id as i64)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|error| {
            if is_unique_violation(&error, "clan_join_requests_one_pending") {
                ClanError::RequestAlreadyPending
            } else {
                error.into()
            }
        })?;

        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::JoinRequested, &clan.name).clan(clan.id),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);

        Ok(JoinRequest { id: request_id, clan_id: clan.id, clan_name: clan.name, user_id: actor.user_id, created_at })
    }

    pub async fn withdraw_request(&self, actor: &Actor, request_id: i64) -> ClanResult<JoinRequest> {
        let mut transaction = self.pool.begin().await?;
        let request = lock_request(&mut transaction, request_id).await?;
        if request.user_id as u64 != actor.user_id || request.status != "pending" {
            return Err(ClanError::RequestNotFound);
        }
        set_request_status(&mut transaction, request_id, "withdrawn", None).await?;
        transaction.commit().await?;
        Ok(JoinRequest::from(&request))
    }

    pub async fn approve_request(&self, actor: &Actor, request_id: i64) -> ClanResult<JoinRequest> {
        let settings = self.settings.for_guild(actor.guild_id).await?;
        let mut transaction = self.pool.begin().await?;
        let request = lock_request(&mut transaction, request_id).await?;
        if request.status != "pending" {
            return Err(ClanError::RequestNotFound);
        }
        let reviewer = require_rank(&mut transaction, actor, Rank::Manager).await?;
        if reviewer.clan.id != request.clan_id {
            return Err(ClanError::RequestNotFound);
        }

        let clan = lock_clan(&mut transaction, request.clan_id).await?;
        let applicant_id = request.user_id as u64;
        let admitted = self.admit(&mut transaction, &settings, &clan, applicant_id, actor.user_id).await;
        if let Err(ClanError::TargetAlreadyInClan) = admitted {
            set_request_status(&mut transaction, request_id, "withdrawn", None).await?;
            transaction.commit().await?;
            return Err(ClanError::TargetAlreadyInClan);
        }
        admitted?;
        set_request_status(&mut transaction, request_id, "approved", Some(actor.user_id)).await?;

        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::JoinApproved, &clan.name)
                    .clan(clan.id)
                    .target(applicant_id),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);

        self.grant_quietly(clan.guild_id, applicant_id, clan.role_id).await;
        Ok(JoinRequest::from(&request))
    }

    pub async fn deny_request(&self, actor: &Actor, request_id: i64) -> ClanResult<JoinRequest> {
        let mut transaction = self.pool.begin().await?;
        let request = lock_request(&mut transaction, request_id).await?;
        if request.status != "pending" {
            return Err(ClanError::RequestNotFound);
        }
        let reviewer = require_rank(&mut transaction, actor, Rank::Manager).await?;
        if reviewer.clan.id != request.clan_id {
            return Err(ClanError::RequestNotFound);
        }
        set_request_status(&mut transaction, request_id, "denied", Some(actor.user_id)).await?;
        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::JoinDenied, &request.clan_name)
                    .clan(request.clan_id)
                    .target(request.user_id as u64),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);
        Ok(JoinRequest::from(&request))
    }

    pub async fn leave_clan(&self, actor: &Actor) -> ClanResult<Clan> {
        let settings = self.settings.for_guild(actor.guild_id).await?;
        let mut transaction = self.pool.begin().await?;
        let membership = membership_of(&mut transaction, actor.guild_id, actor.user_id, true)
            .await?
            .ok_or(ClanError::NotInClan)?;
        if membership.rank == Rank::Leader {
            return Err(ClanError::LeaderMustTransferFirst);
        }
        remove_member(&mut transaction, actor.guild_id, actor.user_id).await?;
        start_rejoin_cooldown(&mut transaction, &settings, actor.user_id).await?;

        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::MemberLeft, &membership.clan.name)
                    .clan(membership.clan.id),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);

        self.revoke_quietly(actor.guild_id, actor.user_id, membership.clan.role_id).await;
        Ok(membership.clan)
    }

    pub async fn kick_member(&self, actor: &Actor, target_id: UserId) -> ClanResult<Clan> {
        if target_id == actor.user_id {
            return Err(ClanError::CannotTargetSelf);
        }
        let settings = self.settings.for_guild(actor.guild_id).await?;
        let mut transaction = self.pool.begin().await?;
        let kicker = require_rank(&mut transaction, actor, Rank::Manager).await?;
        let target = clanmate(&mut transaction, &kicker, target_id).await?;
        if !kicker.rank.outranks(target.rank) {
            return Err(ClanError::TargetOutranksYou);
        }
        remove_member(&mut transaction, actor.guild_id, target_id).await?;
        start_rejoin_cooldown(&mut transaction, &settings, target_id).await?;

        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::MemberKicked, &kicker.clan.name)
                    .clan(kicker.clan.id)
                    .target(target_id),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);

        self.revoke_quietly(actor.guild_id, target_id, kicker.clan.role_id).await;
        Ok(kicker.clan)
    }

    pub async fn promote(&self, actor: &Actor, target_id: UserId) -> ClanResult<Rank> {
        self.change_rank(actor, target_id, Rank::Manager).await
    }

    pub async fn demote(&self, actor: &Actor, target_id: UserId) -> ClanResult<Rank> {
        self.change_rank(actor, target_id, Rank::Member).await
    }

    async fn change_rank(&self, actor: &Actor, target_id: UserId, new_rank: Rank) -> ClanResult<Rank> {
        if target_id == actor.user_id {
            return Err(ClanError::CannotTargetSelf);
        }
        let settings = self.settings.for_guild(actor.guild_id).await?;
        let mut transaction = self.pool.begin().await?;
        let leader = require_rank(&mut transaction, actor, Rank::Leader).await?;
        lock_clan(&mut transaction, leader.clan.id).await?;
        let target = clanmate(&mut transaction, &leader, target_id).await?;
        if target.rank == new_rank {
            return Err(ClanError::AlreadyHasRank { rank: new_rank });
        }
        if new_rank == Rank::Manager
            && manager_count(&mut transaction, leader.clan.id).await? >= i64::from(settings.max_managers)
        {
            return Err(ClanError::ManagerLimit { limit: settings.max_managers });
        }
        set_rank(&mut transaction, actor.guild_id, target_id, new_rank).await?;

        let action = if new_rank == Rank::Manager { AuditAction::MemberPromoted } else { AuditAction::MemberDemoted };
        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, action, &leader.clan.name)
                    .clan(leader.clan.id)
                    .target(target_id),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);
        Ok(new_rank)
    }

    pub async fn transfer_leadership(&self, actor: &Actor, new_leader_id: UserId) -> ClanResult<Clan> {
        if new_leader_id == actor.user_id {
            return Err(ClanError::CannotTargetSelf);
        }
        let settings = self.settings.for_guild(actor.guild_id).await?;
        let mut transaction = self.pool.begin().await?;
        let leader = require_rank(&mut transaction, actor, Rank::Leader).await?;
        let clan = lock_clan(&mut transaction, leader.clan.id).await?;
        let successor = clanmate(&mut transaction, &leader, new_leader_id).await?;

        hand_over_leadership(&mut transaction, &settings, &clan, actor.user_id, successor.user_id).await?;

        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::LeadershipTransferred, &clan.name)
                    .clan(clan.id)
                    .target(new_leader_id),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);
        Ok(clan)
    }

    pub async fn disband(&self, actor: &Actor) -> ClanResult<Clan> {
        let mut transaction = self.pool.begin().await?;
        let leader = require_rank(&mut transaction, actor, Rank::Leader).await?;
        let clan = lock_clan(&mut transaction, leader.clan.id).await?;
        self.delete_clan(transaction, &clan, actor.user_id, AuditAction::ClanDisbanded, None).await?;
        Ok(clan)
    }

    pub async fn rename(&self, actor: &Actor, requested_name: &str) -> ClanResult<Clan> {
        let mut transaction = self.pool.begin().await?;
        let leader = require_rank(&mut transaction, actor, Rank::Leader).await?;
        let clan = lock_clan(&mut transaction, leader.clan.id).await?;
        let settings = self.settings.for_guild(actor.guild_id).await?;
        if let Some(renamed_at) = clan.renamed_at {
            let available_at = renamed_at + Duration::minutes(i64::from(settings.rename_cooldown_minutes));
            if available_at > Utc::now() {
                return Err(ClanError::RenameCooldown { until: available_at });
            }
        }
        self.apply_rename(transaction, &settings, &clan, actor.user_id, requested_name, AuditAction::ClanRenamed)
            .await
    }

    pub async fn recolor(&self, actor: &Actor, colors: RoleColors) -> ClanResult<Clan> {
        let mut transaction = self.pool.begin().await?;
        let leader = require_rank(&mut transaction, actor, Rank::Leader).await?;
        let clan = lock_clan(&mut transaction, leader.clan.id).await?;
        let row: ClanRow = sqlx::query_as(trusted_sql!(
            "UPDATE clans SET primary_color = $2, secondary_color = $3 WHERE id = $1 RETURNING {CLAN_COLUMNS}"
        ))
        .bind(clan.id)
        .bind(colors.primary.map(|color| color as i32))
        .bind(colors.secondary.map(|color| color as i32))
        .fetch_one(&mut *transaction)
        .await?;

        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::ColorsChanged, &clan.name)
                    .clan(clan.id)
                    .detail("primary", colors.primary.map(|color| format!("#{color:06X}")))
                    .detail("secondary", colors.secondary.map(|color| format!("#{color:06X}"))),
            )
            .await?;
        self.roles.recolor_role(clan.guild_id, clan.role_id, colors).await?;
        transaction.commit().await?;
        journal.announce(&self.audit);
        Ok(row.into())
    }

    pub async fn change_icon(&self, actor: &Actor, icon: RoleIcon) -> ClanResult<Clan> {
        let mut connection = self.pool.acquire().await?;
        let leader = require_rank(&mut connection, actor, Rank::Leader).await?;
        drop(connection);
        self.roles.set_role_icon(leader.clan.guild_id, leader.clan.role_id, &icon).await?;
        let kind = match icon {
            RoleIcon::Image { .. } => "image",
            RoleIcon::Emoji(_) => "emoji",
            RoleIcon::Removed => "removed",
        };
        self.audit
            .write_now(
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::IconChanged, &leader.clan.name)
                    .clan(leader.clan.id)
                    .detail("icon", kind),
            )
            .await?;
        Ok(leader.clan)
    }

    pub async fn update_profile(&self, actor: &Actor, changes: ProfileChanges) -> ClanResult<Clan> {
        let description = match changes.description {
            Some(Some(text)) => {
                let tidy = text.trim().to_owned();
                if tidy.chars().count() > MAX_DESCRIPTION_LENGTH {
                    return Err(ClanError::DescriptionTooLong { limit: MAX_DESCRIPTION_LENGTH });
                }
                Some(Some(tidy).filter(|text| !text.is_empty()))
            }
            other => other,
        };
        let mut transaction = self.pool.begin().await?;
        let leader = require_rank(&mut transaction, actor, Rank::Leader).await?;
        let row: ClanRow = sqlx::query_as(trusted_sql!(
            "UPDATE clans SET
                description = CASE WHEN $2 THEN $3 ELSE description END,
                recruiting  = COALESCE($4, recruiting)
             WHERE id = $1 RETURNING {CLAN_COLUMNS}"
        ))
        .bind(leader.clan.id)
        .bind(description.is_some())
        .bind(description.clone().flatten())
        .bind(changes.recruiting)
        .fetch_one(&mut *transaction)
        .await?;
        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::ProfileChanged, &leader.clan.name)
                    .clan(leader.clan.id)
                    .detail("description_changed", description.is_some())
                    .detail("recruiting", changes.recruiting),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);
        Ok(row.into())
    }

    pub async fn staff_disband(&self, actor: &Actor, clan_id: ClanId, reason: &str) -> ClanResult<Clan> {
        self.require_staff(actor).await?;
        let mut transaction = self.pool.begin().await?;
        let clan = lock_clan_in_guild(&mut transaction, clan_id, actor.guild_id).await?;
        self.delete_clan(transaction, &clan, actor.user_id, AuditAction::StaffOverride, Some(("disband", reason)))
            .await?;
        Ok(clan)
    }

    pub async fn staff_transfer(&self, actor: &Actor, clan_id: ClanId, new_leader_id: UserId) -> ClanResult<Clan> {
        let settings = self.require_staff(actor).await?;
        let mut transaction = self.pool.begin().await?;
        let clan = lock_clan_in_guild(&mut transaction, clan_id, actor.guild_id).await?;
        let successor = membership_of(&mut transaction, actor.guild_id, new_leader_id, true)
            .await?
            .filter(|membership| membership.clan.id == clan.id)
            .ok_or(ClanError::TargetNotInClan)?;
        if successor.rank == Rank::Leader {
            return Err(ClanError::AlreadyHasRank { rank: Rank::Leader });
        }
        let current_leader = leader_of(&mut transaction, clan.id).await?;
        match current_leader {
            Some(leader_id) => {
                hand_over_leadership(&mut transaction, &settings, &clan, leader_id, new_leader_id).await?;
            }
            None => set_rank(&mut transaction, actor.guild_id, new_leader_id, Rank::Leader).await?,
        }
        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(actor.guild_id, actor.user_id, AuditAction::StaffOverride, &clan.name)
                    .clan(clan.id)
                    .target(new_leader_id)
                    .detail("override", "transfer"),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);
        Ok(clan)
    }

    pub async fn staff_rename(&self, actor: &Actor, clan_id: ClanId, requested_name: &str) -> ClanResult<Clan> {
        let settings = self.require_staff(actor).await?;
        let mut transaction = self.pool.begin().await?;
        let clan = lock_clan_in_guild(&mut transaction, clan_id, actor.guild_id).await?;
        self.apply_rename(transaction, &settings, &clan, actor.user_id, requested_name, AuditAction::StaffOverride)
            .await
    }

    pub async fn staff_remove_member(&self, actor: &Actor, target_id: UserId) -> ClanResult<Departure> {
        self.require_staff(actor).await?;
        self.depart(actor.guild_id, target_id, actor.user_id, AuditAction::StaffOverride).await
    }

    pub async fn forget_member_who_left_server(&self, guild_id: GuildId, user_id: UserId) -> ClanResult<Departure> {
        self.depart(guild_id, user_id, SYSTEM_ACTOR, AuditAction::MemberLeftServer).await
    }

    pub async fn rebuild_deleted_role(&self, guild_id: GuildId, deleted_role_id: RoleId) -> ClanResult<Option<Clan>> {
        let Some(clan) = self.clan_with_role(deleted_role_id).await? else {
            return Ok(None);
        };
        if clan.guild_id != guild_id {
            return Ok(None);
        }
        let settings = self.settings.for_guild(guild_id).await?;
        let new_role_id = self.roles.create_clan_role(guild_id, &clan.name, settings.anchor_role_id).await?;
        if clan.primary_color.is_some() {
            let colors = RoleColors { primary: clan.primary_color, secondary: clan.secondary_color };
            if let Err(error) = self.roles.recolor_role(guild_id, new_role_id, colors).await {
                tracing::warn!(%error, clan = clan.id, "could not restore clan colors");
            }
        }

        let mut transaction = self.pool.begin().await?;
        let row: ClanRow = sqlx::query_as(trusted_sql!(
            "UPDATE clans SET role_id = $2 WHERE id = $1 RETURNING {CLAN_COLUMNS}"
        ))
        .bind(clan.id)
        .bind(new_role_id as i64)
        .fetch_one(&mut *transaction)
        .await?;
        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                AuditEvent::new(guild_id, SYSTEM_ACTOR, AuditAction::RoleRecreated, &clan.name).clan(clan.id),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);

        let rebuilt = Clan::from(row);
        for member in self.roster(rebuilt.id).await? {
            self.grant_quietly(guild_id, member.user_id, rebuilt.role_id).await;
        }
        Ok(Some(rebuilt))
    }

    pub async fn repair_member_roles(
        &self,
        guild_id: GuildId,
        user_id: UserId,
        current_role_ids: &[RoleId],
    ) -> ClanResult<RoleRepair> {
        let held_role_ids: Vec<i64> = current_role_ids.iter().map(|id| *id as i64).collect();
        let held_clan_roles: Vec<i64> =
            sqlx::query_scalar("SELECT role_id FROM clans WHERE guild_id = $1 AND role_id = ANY($2)")
                .bind(guild_id as i64)
                .bind(&held_role_ids)
                .fetch_all(&self.pool)
                .await?;
        let rightful_role = self.membership_of(guild_id, user_id).await?.map(|membership| membership.clan.role_id);

        let mut repair = RoleRepair::default();
        for role_id in held_clan_roles.into_iter().map(|id| id as u64) {
            if Some(role_id) != rightful_role {
                self.revoke_quietly(guild_id, user_id, role_id).await;
                repair.revoked.push(role_id);
            }
        }
        if let Some(role_id) = rightful_role
            && !current_role_ids.contains(&role_id)
        {
            self.grant_quietly(guild_id, user_id, role_id).await;
            repair.granted.push(role_id);
        }
        Ok(repair)
    }

    pub async fn clan_role_ids(&self, guild_id: GuildId) -> ClanResult<Vec<RoleId>> {
        let role_ids: Vec<i64> = sqlx::query_scalar("SELECT role_id FROM clans WHERE guild_id = $1")
            .bind(guild_id as i64)
            .fetch_all(&self.pool)
            .await?;
        Ok(role_ids.into_iter().map(|id| id as u64).collect())
    }

    pub async fn members_in_guild(&self, guild_id: GuildId) -> ClanResult<Vec<UserId>> {
        let user_ids: Vec<i64> = sqlx::query_scalar("SELECT user_id FROM clan_members WHERE guild_id = $1")
            .bind(guild_id as i64)
            .fetch_all(&self.pool)
            .await?;
        Ok(user_ids.into_iter().map(|id| id as u64).collect())
    }

    pub async fn expire_stale_invites(&self) -> ClanResult<u64> {
        let expired = sqlx::query("UPDATE clan_invites SET status = 'expired' WHERE status = 'pending' AND expires_at <= now()")
            .execute(&self.pool)
            .await?;
        Ok(expired.rows_affected())
    }

    async fn require_staff(&self, actor: &Actor) -> ClanResult<GuildSettings> {
        let settings = self.settings.for_guild(actor.guild_id).await?;
        if settings.treats_as_staff(actor) { Ok(settings) } else { Err(ClanError::StaffOnly) }
    }

    async fn admit(
        &self,
        transaction: &mut PgConnection,
        settings: &GuildSettings,
        clan: &Clan,
        user_id: UserId,
        admitted_by: UserId,
    ) -> ClanResult<Membership> {
        if membership_of(transaction, clan.guild_id, user_id, false).await?.is_some() {
            return Err(ClanError::TargetAlreadyInClan);
        }
        ensure_no_rejoin_cooldown(transaction, clan.guild_id, user_id).await?;
        if member_count(transaction, clan.id).await? >= i64::from(settings.max_members) {
            return Err(ClanError::ClanFull { limit: settings.max_members });
        }
        let joined_at = insert_member(transaction, clan, user_id, Rank::Member).await.map_err(|error| {
            if is_unique_violation(&error, "clan_members_pkey") {
                ClanError::TargetAlreadyInClan
            } else {
                error.into()
            }
        })?;
        close_other_pending(transaction, clan.guild_id, user_id).await?;
        tracing::debug!(clan = clan.id, user_id, admitted_by, "member admitted");
        Ok(Membership { clan: clan.clone(), rank: Rank::Member, joined_at })
    }

    async fn apply_rename(
        &self,
        mut transaction: Transaction<'static, Postgres>,
        settings: &GuildSettings,
        clan: &Clan,
        actor_id: UserId,
        requested_name: &str,
        action: AuditAction,
    ) -> ClanResult<Clan> {
        let name = validate_clan_name(requested_name, &settings.blocked_words).map_err(ClanError::InvalidName)?;
        if clan_name_taken(&mut transaction, clan.guild_id, &name, Some(clan.id)).await?
            || self.roles.role_name_in_use(clan.guild_id, &name, Some(clan.role_id)).await?
        {
            return Err(ClanError::NameTaken);
        }
        let row: ClanRow = sqlx::query_as(trusted_sql!(
            "UPDATE clans SET name = $2, renamed_at = now() WHERE id = $1 RETURNING {CLAN_COLUMNS}"
        ))
        .bind(clan.id)
        .bind(&name)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|error| {
            if is_unique_violation(&error, "clans_unique_name_per_guild") {
                ClanError::NameTaken
            } else {
                error.into()
            }
        })?;
        let mut journal = Journal::new();
        let mut event = AuditEvent::new(clan.guild_id, actor_id, action, &name)
            .clan(clan.id)
            .detail("previous_name", clan.name.clone());
        if action == AuditAction::StaffOverride {
            event = event.detail("override", "rename");
        }
        journal.write(&self.audit, &mut transaction, event).await?;
        self.roles.rename_role(clan.guild_id, clan.role_id, &name).await?;
        transaction.commit().await?;
        journal.announce(&self.audit);
        Ok(row.into())
    }

    async fn delete_clan(
        &self,
        mut transaction: Transaction<'static, Postgres>,
        clan: &Clan,
        actor_id: UserId,
        action: AuditAction,
        staff_override: Option<(&str, &str)>,
    ) -> ClanResult<()> {
        let member_count = member_count(&mut transaction, clan.id).await?;
        sqlx::query("DELETE FROM clans WHERE id = $1").bind(clan.id).execute(&mut *transaction).await?;
        let mut event = AuditEvent::new(clan.guild_id, actor_id, action, &clan.name)
            .clan(clan.id)
            .detail("member_count", member_count);
        if let Some((kind, reason)) = staff_override {
            event = event.detail("override", kind).detail("reason", reason);
        }
        let mut journal = Journal::new();
        journal.write(&self.audit, &mut transaction, event).await?;
        transaction.commit().await?;
        journal.announce(&self.audit);

        if let Err(error) = self.roles.delete_role(clan.guild_id, clan.role_id).await {
            tracing::warn!(%error, clan = clan.id, "clan removed but its role could not be deleted");
        }
        Ok(())
    }

    async fn depart(
        &self,
        guild_id: GuildId,
        user_id: UserId,
        actor_id: UserId,
        action: AuditAction,
    ) -> ClanResult<Departure> {
        let settings = self.settings.for_guild(guild_id).await?;
        let mut transaction = self.pool.begin().await?;
        let Some(membership) = membership_of(&mut transaction, guild_id, user_id, true).await? else {
            close_other_pending(&mut transaction, guild_id, user_id).await?;
            transaction.commit().await?;
            return Ok(Departure::WasNotInClan);
        };
        let clan = lock_clan(&mut transaction, membership.clan.id).await?;
        let override_detail = |event: AuditEvent| {
            if action == AuditAction::StaffOverride { event.detail("override", "remove_member") } else { event }
        };

        if membership.rank == Rank::Leader {
            let successor: Option<i64> = sqlx::query_scalar(
                "SELECT user_id FROM clan_members WHERE clan_id = $1 AND user_id <> $2
                 ORDER BY CASE rank WHEN 'manager' THEN 0 ELSE 1 END, joined_at
                 LIMIT 1",
            )
            .bind(clan.id)
            .bind(user_id as i64)
            .fetch_optional(&mut *transaction)
            .await?;

            let Some(successor_id) = successor.map(|id| id as u64) else {
                let event = override_detail(AuditEvent::new(guild_id, actor_id, action, &clan.name).target(user_id));
                self.delete_clan(transaction, &clan, actor_id, AuditAction::ClanDisbanded, None).await?;
                self.audit.write_now(event.clan(clan.id)).await?;
                return Ok(Departure::Disbanded { clan });
            };

            remove_member(&mut transaction, guild_id, user_id).await?;
            set_rank(&mut transaction, guild_id, successor_id, Rank::Leader).await?;
            let mut journal = Journal::new();
            journal
                .write(
                    &self.audit,
                    &mut transaction,
                    override_detail(
                        AuditEvent::new(guild_id, actor_id, action, &clan.name)
                            .clan(clan.id)
                            .target(user_id)
                            .detail("new_leader", successor_id),
                    ),
                )
                .await?;
            transaction.commit().await?;
            journal.announce(&self.audit);
            self.revoke_quietly(guild_id, user_id, clan.role_id).await;
            return Ok(Departure::LeadershipPassed { clan, new_leader: successor_id });
        }

        remove_member(&mut transaction, guild_id, user_id).await?;
        if action == AuditAction::StaffOverride {
            start_rejoin_cooldown(&mut transaction, &settings, user_id).await?;
        }
        let mut journal = Journal::new();
        journal
            .write(
                &self.audit,
                &mut transaction,
                override_detail(AuditEvent::new(guild_id, actor_id, action, &clan.name).clan(clan.id).target(user_id)),
            )
            .await?;
        transaction.commit().await?;
        journal.announce(&self.audit);
        self.revoke_quietly(guild_id, user_id, clan.role_id).await;
        Ok(Departure::Removed { clan })
    }

    async fn grant_quietly(&self, guild_id: GuildId, user_id: UserId, role_id: RoleId) {
        if let Err(error) = self.roles.grant_role(guild_id, user_id, role_id).await {
            tracing::warn!(%error, guild_id, user_id, role_id, "could not grant clan role");
        }
    }

    async fn revoke_quietly(&self, guild_id: GuildId, user_id: UserId, role_id: RoleId) {
        if let Err(error) = self.roles.revoke_role(guild_id, user_id, role_id).await {
            tracing::warn!(%error, guild_id, user_id, role_id, "could not remove clan role");
        }
    }
}

impl Journal {
    fn new() -> Self {
        Journal { records: Vec::new() }
    }

    async fn write(&mut self, audit: &AuditLog, connection: &mut PgConnection, event: AuditEvent) -> sqlx::Result<()> {
        self.records.push(audit.write(connection, event).await?);
        Ok(())
    }

    fn announce(self, audit: &AuditLog) {
        audit.announce(self.records);
    }
}

async fn membership_of(
    connection: &mut PgConnection,
    guild_id: GuildId,
    user_id: UserId,
    for_update: bool,
) -> ClanResult<Option<Membership>> {
    let lock = if for_update { " FOR UPDATE" } else { "" };
    let row: Option<(i64, String, DateTime<Utc>)> = sqlx::query_as(trusted_sql!(
        "SELECT clan_id, rank, joined_at FROM clan_members WHERE guild_id = $1 AND user_id = $2{lock}"
    ))
    .bind(guild_id as i64)
    .bind(user_id as i64)
    .fetch_optional(&mut *connection)
    .await?;
    let Some((clan_id, rank, joined_at)) = row else {
        return Ok(None);
    };
    let clan = clan_by_id(connection, clan_id, false).await?;
    Ok(Some(Membership { clan, rank: Rank::parse(&rank).unwrap_or(Rank::Member), joined_at }))
}

async fn clan_by_id(connection: &mut PgConnection, clan_id: ClanId, for_update: bool) -> ClanResult<Clan> {
    let lock = if for_update { " FOR UPDATE" } else { "" };
    let row: Option<ClanRow> = sqlx::query_as(trusted_sql!("SELECT {CLAN_COLUMNS} FROM clans WHERE id = $1{lock}"))
        .bind(clan_id)
        .fetch_optional(connection)
        .await?;
    row.map(Clan::from).ok_or(ClanError::ClanNotFound)
}

async fn lock_clan(connection: &mut PgConnection, clan_id: ClanId) -> ClanResult<Clan> {
    clan_by_id(connection, clan_id, true).await
}

async fn lock_clan_in_guild(connection: &mut PgConnection, clan_id: ClanId, guild_id: GuildId) -> ClanResult<Clan> {
    let clan = lock_clan(connection, clan_id).await?;
    if clan.guild_id == guild_id { Ok(clan) } else { Err(ClanError::ClanNotFound) }
}

async fn require_rank(connection: &mut PgConnection, actor: &Actor, required: Rank) -> ClanResult<Membership> {
    let membership = membership_of(connection, actor.guild_id, actor.user_id, true)
        .await?
        .ok_or(ClanError::NotInClan)?;
    if membership.rank < required {
        return Err(ClanError::NeedsRank { required });
    }
    Ok(membership)
}

async fn clanmate(connection: &mut PgConnection, of: &Membership, user_id: UserId) -> ClanResult<ClanMember> {
    let row: Option<ClanMemberRow> = sqlx::query_as(
        "SELECT user_id, rank, joined_at FROM clan_members WHERE clan_id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(of.clan.id)
    .bind(user_id as i64)
    .fetch_optional(connection)
    .await?;
    row.map(ClanMember::from).ok_or(ClanError::TargetNotInClan)
}

async fn leader_of(connection: &mut PgConnection, clan_id: ClanId) -> ClanResult<Option<UserId>> {
    let leader: Option<i64> =
        sqlx::query_scalar("SELECT user_id FROM clan_members WHERE clan_id = $1 AND rank = 'leader'")
            .bind(clan_id)
            .fetch_optional(connection)
            .await?;
    Ok(leader.map(|id| id as u64))
}

async fn member_count(connection: &mut PgConnection, clan_id: ClanId) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM clan_members WHERE clan_id = $1")
        .bind(clan_id)
        .fetch_one(connection)
        .await
}

async fn manager_count(connection: &mut PgConnection, clan_id: ClanId) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM clan_members WHERE clan_id = $1 AND rank = 'manager'")
        .bind(clan_id)
        .fetch_one(connection)
        .await
}

async fn clan_name_taken(
    connection: &mut PgConnection,
    guild_id: GuildId,
    name: &str,
    ignoring: Option<ClanId>,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM clans WHERE guild_id = $1 AND lower(name) = lower($2) AND ($3::BIGINT IS NULL OR id <> $3)
        )",
    )
    .bind(guild_id as i64)
    .bind(name)
    .bind(ignoring)
    .fetch_one(connection)
    .await
}

async fn insert_member(
    connection: &mut PgConnection,
    clan: &Clan,
    user_id: UserId,
    rank: Rank,
) -> sqlx::Result<DateTime<Utc>> {
    sqlx::query_scalar(
        "INSERT INTO clan_members (guild_id, user_id, clan_id, rank) VALUES ($1, $2, $3, $4) RETURNING joined_at",
    )
    .bind(clan.guild_id as i64)
    .bind(user_id as i64)
    .bind(clan.id)
    .bind(rank.as_str())
    .fetch_one(connection)
    .await
}

async fn remove_member(connection: &mut PgConnection, guild_id: GuildId, user_id: UserId) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM clan_members WHERE guild_id = $1 AND user_id = $2")
        .bind(guild_id as i64)
        .bind(user_id as i64)
        .execute(connection)
        .await?;
    Ok(())
}

async fn set_rank(connection: &mut PgConnection, guild_id: GuildId, user_id: UserId, rank: Rank) -> sqlx::Result<()> {
    sqlx::query("UPDATE clan_members SET rank = $3 WHERE guild_id = $1 AND user_id = $2")
        .bind(guild_id as i64)
        .bind(user_id as i64)
        .bind(rank.as_str())
        .execute(connection)
        .await?;
    Ok(())
}

async fn hand_over_leadership(
    connection: &mut PgConnection,
    settings: &GuildSettings,
    clan: &Clan,
    old_leader_id: UserId,
    new_leader_id: UserId,
) -> ClanResult<()> {
    let managers_after_handover: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM clan_members WHERE clan_id = $1 AND rank = 'manager' AND user_id <> $2",
    )
    .bind(clan.id)
    .bind(new_leader_id as i64)
    .fetch_one(&mut *connection)
    .await?;
    let old_leader_rank =
        if managers_after_handover < i64::from(settings.max_managers) { Rank::Manager } else { Rank::Member };
    set_rank(connection, clan.guild_id, old_leader_id, old_leader_rank).await?;
    set_rank(connection, clan.guild_id, new_leader_id, Rank::Leader).await?;
    Ok(())
}

async fn ensure_no_rejoin_cooldown(connection: &mut PgConnection, guild_id: GuildId, user_id: UserId) -> ClanResult<()> {
    let until: Option<DateTime<Utc>> = sqlx::query_scalar(
        "SELECT until FROM member_cooldowns WHERE guild_id = $1 AND user_id = $2 AND kind = $3 AND until > now()",
    )
    .bind(guild_id as i64)
    .bind(user_id as i64)
    .bind(REJOIN_COOLDOWN)
    .fetch_optional(connection)
    .await?;
    match until {
        Some(until) => Err(ClanError::RejoinCooldown { until }),
        None => Ok(()),
    }
}

async fn start_rejoin_cooldown(connection: &mut PgConnection, settings: &GuildSettings, user_id: UserId) -> sqlx::Result<()> {
    if settings.rejoin_cooldown_minutes <= 0 {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO member_cooldowns (guild_id, user_id, kind, until)
         VALUES ($1, $2, $3, now() + make_interval(mins => $4))
         ON CONFLICT (guild_id, user_id, kind) DO UPDATE SET until = EXCLUDED.until",
    )
    .bind(settings.guild_id as i64)
    .bind(user_id as i64)
    .bind(REJOIN_COOLDOWN)
    .bind(settings.rejoin_cooldown_minutes)
    .execute(connection)
    .await?;
    Ok(())
}

async fn close_other_pending(connection: &mut PgConnection, guild_id: GuildId, user_id: UserId) -> sqlx::Result<()> {
    sqlx::query("UPDATE clan_invites SET status = 'revoked' WHERE guild_id = $1 AND user_id = $2 AND status = 'pending'")
        .bind(guild_id as i64)
        .bind(user_id as i64)
        .execute(&mut *connection)
        .await?;
    sqlx::query(
        "UPDATE clan_join_requests SET status = 'withdrawn' WHERE guild_id = $1 AND user_id = $2 AND status = 'pending'",
    )
    .bind(guild_id as i64)
    .bind(user_id as i64)
    .execute(connection)
    .await?;
    Ok(())
}

async fn lock_invite(connection: &mut PgConnection, invite_id: i64) -> ClanResult<InviteRow> {
    let row: Option<InviteRow> = sqlx::query_as(
        "SELECT i.id, i.clan_id, c.name AS clan_name, i.user_id, i.invited_by, i.status, i.expires_at
         FROM clan_invites i JOIN clans c ON c.id = i.clan_id
         WHERE i.id = $1
         FOR UPDATE OF i",
    )
    .bind(invite_id)
    .fetch_optional(connection)
    .await?;
    row.ok_or(ClanError::InviteNotFound)
}

async fn set_invite_status(connection: &mut PgConnection, invite_id: i64, status: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE clan_invites SET status = $2 WHERE id = $1")
        .bind(invite_id)
        .bind(status)
        .execute(connection)
        .await?;
    Ok(())
}

async fn lock_request(connection: &mut PgConnection, request_id: i64) -> ClanResult<JoinRequestRow> {
    let row: Option<JoinRequestRow> = sqlx::query_as(
        "SELECT r.id, r.clan_id, c.name AS clan_name, r.user_id, r.status, r.created_at
         FROM clan_join_requests r JOIN clans c ON c.id = r.clan_id
         WHERE r.id = $1
         FOR UPDATE OF r",
    )
    .bind(request_id)
    .fetch_optional(connection)
    .await?;
    row.ok_or(ClanError::RequestNotFound)
}

async fn set_request_status(
    connection: &mut PgConnection,
    request_id: i64,
    status: &str,
    decided_by: Option<UserId>,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE clan_join_requests SET status = $2, decided_by = $3 WHERE id = $1")
        .bind(request_id)
        .bind(status)
        .bind(decided_by.map(|id| id as i64))
        .execute(connection)
        .await?;
    Ok(())
}
