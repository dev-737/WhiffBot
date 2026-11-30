use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection, PgPool};
use tokio::sync::broadcast;

use crate::model::{ClanId, GuildId, UserId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AuditAction {
    ClanCreated,
    ClanDisbanded,
    ClanRenamed,
    ColorsChanged,
    IconChanged,
    ProfileChanged,
    InviteSent,
    InviteAccepted,
    InviteDeclined,
    InviteRevoked,
    JoinRequested,
    JoinApproved,
    JoinDenied,
    MemberLeft,
    MemberKicked,
    MemberPromoted,
    MemberDemoted,
    LeadershipTransferred,
    MemberLeftServer,
    RoleRecreated,
    StaffOverride,
    SettingsChanged,
}

impl AuditAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            AuditAction::ClanCreated => "clan_created",
            AuditAction::ClanDisbanded => "clan_disbanded",
            AuditAction::ClanRenamed => "clan_renamed",
            AuditAction::ColorsChanged => "colors_changed",
            AuditAction::IconChanged => "icon_changed",
            AuditAction::ProfileChanged => "profile_changed",
            AuditAction::InviteSent => "invite_sent",
            AuditAction::InviteAccepted => "invite_accepted",
            AuditAction::InviteDeclined => "invite_declined",
            AuditAction::InviteRevoked => "invite_revoked",
            AuditAction::JoinRequested => "join_requested",
            AuditAction::JoinApproved => "join_approved",
            AuditAction::JoinDenied => "join_denied",
            AuditAction::MemberLeft => "member_left",
            AuditAction::MemberKicked => "member_kicked",
            AuditAction::MemberPromoted => "member_promoted",
            AuditAction::MemberDemoted => "member_demoted",
            AuditAction::LeadershipTransferred => "leadership_transferred",
            AuditAction::MemberLeftServer => "member_left_server",
            AuditAction::RoleRecreated => "role_recreated",
            AuditAction::StaffOverride => "staff_override",
            AuditAction::SettingsChanged => "settings_changed",
        }
    }

    pub const ALL: [AuditAction; 22] = [
        AuditAction::ClanCreated,
        AuditAction::ClanDisbanded,
        AuditAction::ClanRenamed,
        AuditAction::ColorsChanged,
        AuditAction::IconChanged,
        AuditAction::ProfileChanged,
        AuditAction::InviteSent,
        AuditAction::InviteAccepted,
        AuditAction::InviteDeclined,
        AuditAction::InviteRevoked,
        AuditAction::JoinRequested,
        AuditAction::JoinApproved,
        AuditAction::JoinDenied,
        AuditAction::MemberLeft,
        AuditAction::MemberKicked,
        AuditAction::MemberPromoted,
        AuditAction::MemberDemoted,
        AuditAction::LeadershipTransferred,
        AuditAction::MemberLeftServer,
        AuditAction::RoleRecreated,
        AuditAction::StaffOverride,
        AuditAction::SettingsChanged,
    ];

    pub fn parse(value: &str) -> Option<AuditAction> {
        Self::ALL.into_iter().find(|action| action.as_str() == value)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuditEvent {
    pub guild_id: GuildId,
    pub clan_id: Option<ClanId>,
    pub clan_name: String,
    pub actor_id: UserId,
    pub action: AuditAction,
    pub target_id: Option<UserId>,
    pub details: Value,
}

impl AuditEvent {
    pub fn new(guild_id: GuildId, actor_id: UserId, action: AuditAction, clan_name: impl Into<String>) -> Self {
        AuditEvent {
            guild_id,
            clan_id: None,
            clan_name: clan_name.into(),
            actor_id,
            action,
            target_id: None,
            details: json!({}),
        }
    }

    pub fn clan(mut self, clan_id: ClanId) -> Self {
        self.clan_id = Some(clan_id);
        self
    }

    pub fn target(mut self, target_id: UserId) -> Self {
        self.target_id = Some(target_id);
        self
    }

    pub fn detail(mut self, key: &str, value: impl Into<Value>) -> Self {
        if let Value::Object(map) = &mut self.details {
            map.insert(key.to_owned(), value.into());
        }
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuditRecord {
    pub id: i64,
    pub event: AuditEvent,
    pub created_at: DateTime<Utc>,
}

#[derive(FromRow)]
struct AuditRow {
    id: i64,
    guild_id: i64,
    clan_id: Option<i64>,
    actor_id: i64,
    action: String,
    target_id: Option<i64>,
    details: Value,
    created_at: DateTime<Utc>,
}

impl AuditRow {
    fn into_record(self) -> Option<AuditRecord> {
        let clan_name = self.details.get("clan_name").and_then(Value::as_str).unwrap_or_default().to_owned();
        Some(AuditRecord {
            id: self.id,
            created_at: self.created_at,
            event: AuditEvent {
                guild_id: self.guild_id as u64,
                clan_id: self.clan_id,
                clan_name,
                actor_id: self.actor_id as u64,
                action: AuditAction::parse(&self.action)?,
                target_id: self.target_id.map(|id| id as u64),
                details: self.details,
            },
        })
    }
}

#[derive(Clone)]
pub struct AuditLog {
    pool: PgPool,
    feed: broadcast::Sender<AuditRecord>,
}

impl AuditLog {
    pub fn new(pool: PgPool) -> Self {
        let (feed, _) = broadcast::channel(256);
        AuditLog { pool, feed }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AuditRecord> {
        self.feed.subscribe()
    }

    pub async fn write(&self, connection: &mut PgConnection, event: AuditEvent) -> sqlx::Result<AuditRecord> {
        let stored_details = {
            let mut details = event.details.clone();
            if let Value::Object(map) = &mut details {
                map.insert("clan_name".into(), Value::String(event.clan_name.clone()));
            }
            details
        };
        let (id, created_at): (i64, DateTime<Utc>) = sqlx::query_as(
            "INSERT INTO audit_log (guild_id, clan_id, actor_id, action, target_id, details)
             VALUES ($1, $2, $3, $4, $5, $6)
             RETURNING id, created_at",
        )
        .bind(event.guild_id as i64)
        .bind(event.clan_id)
        .bind(event.actor_id as i64)
        .bind(event.action.as_str())
        .bind(event.target_id.map(|id| id as i64))
        .bind(&stored_details)
        .fetch_one(connection)
        .await?;
        Ok(AuditRecord { id, event, created_at })
    }

    pub async fn write_now(&self, event: AuditEvent) -> sqlx::Result<()> {
        let mut connection = self.pool.acquire().await?;
        let record = self.write(&mut connection, event).await?;
        self.announce([record]);
        Ok(())
    }

    pub fn announce(&self, records: impl IntoIterator<Item = AuditRecord>) {
        for record in records {
            let _ = self.feed.send(record);
        }
    }

    pub async fn recent(
        &self,
        guild_id: GuildId,
        clan_id: Option<ClanId>,
        limit: i64,
    ) -> sqlx::Result<Vec<AuditRecord>> {
        let rows: Vec<AuditRow> = sqlx::query_as(
            "SELECT id, guild_id, clan_id, actor_id, action, target_id, details, created_at
             FROM audit_log
             WHERE guild_id = $1 AND ($2::BIGINT IS NULL OR clan_id = $2)
             ORDER BY created_at DESC, id DESC
             LIMIT $3",
        )
        .bind(guild_id as i64)
        .bind(clan_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().filter_map(AuditRow::into_record).collect())
    }
}
