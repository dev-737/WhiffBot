use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};

use crate::model::{ChannelId, GuildId, UserId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseKind {
    Warn,
    Mute,
    Unmute,
    Ban,
    Unban,
}

impl CaseKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            CaseKind::Warn => "warn",
            CaseKind::Mute => "mute",
            CaseKind::Unmute => "unmute",
            CaseKind::Ban => "ban",
            CaseKind::Unban => "unban",
        }
    }

    pub fn parse(value: &str) -> Option<CaseKind> {
        match value {
            "warn" => Some(CaseKind::Warn),
            "mute" => Some(CaseKind::Mute),
            "unmute" => Some(CaseKind::Unmute),
            "ban" => Some(CaseKind::Ban),
            "unban" => Some(CaseKind::Unban),
            _ => None,
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            CaseKind::Warn => "Warn",
            CaseKind::Mute => "Mute",
            CaseKind::Unmute => "Unmute",
            CaseKind::Ban => "Ban",
            CaseKind::Unban => "Unban",
        }
    }

    pub const fn emoji(self) -> &'static str {
        match self {
            CaseKind::Warn => "⚠️",
            CaseKind::Mute => "🔇",
            CaseKind::Unmute => "🔊",
            CaseKind::Ban => "🔨",
            CaseKind::Unban => "🕊️",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub id: i64,
    pub guild_id: GuildId,
    pub number: i32,
    pub user_id: UserId,
    pub moderator_id: UserId,
    pub kind: CaseKind,
    pub reason: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(FromRow)]
struct CaseRow {
    id: i64,
    guild_id: i64,
    case_number: i32,
    user_id: i64,
    moderator_id: i64,
    kind: String,
    reason: String,
    expires_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl CaseRow {
    fn into_case(self) -> Option<Case> {
        Some(Case {
            id: self.id,
            guild_id: self.guild_id as u64,
            number: self.case_number,
            user_id: self.user_id as u64,
            moderator_id: self.moderator_id as u64,
            kind: CaseKind::parse(&self.kind)?,
            reason: self.reason,
            expires_at: self.expires_at,
            created_at: self.created_at,
        })
    }
}

const CASE_COLUMNS: &str = "id, guild_id, case_number, user_id, moderator_id, kind, reason, expires_at, created_at";

#[derive(Clone, Debug)]
pub struct NewCase {
    pub guild_id: GuildId,
    pub user_id: UserId,
    pub moderator_id: UserId,
    pub kind: CaseKind,
    pub reason: String,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaseCounts {
    pub warns: i64,
    pub mutes: i64,
    pub bans: i64,
}

impl CaseCounts {
    pub fn total(&self) -> i64 {
        self.warns + self.mutes + self.bans
    }
}

#[derive(Clone)]
pub struct Moderation {
    pool: PgPool,
}

impl Moderation {
    pub fn new(pool: PgPool) -> Self {
        Moderation { pool }
    }

    pub async fn record(&self, case: NewCase) -> sqlx::Result<Case> {
        let mut transaction = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('mod_cases', $1))")
            .bind(case.guild_id as i64)
            .execute(&mut *transaction)
            .await?;
        let row: CaseRow = sqlx::query_as(trusted_sql!(
            "INSERT INTO mod_cases (guild_id, case_number, user_id, moderator_id, kind, reason, expires_at)
             VALUES ($1, (SELECT COALESCE(max(case_number), 0) + 1 FROM mod_cases WHERE guild_id = $1),
                     $2, $3, $4, $5, $6)
             RETURNING {CASE_COLUMNS}"
        ))
        .bind(case.guild_id as i64)
        .bind(case.user_id as i64)
        .bind(case.moderator_id as i64)
        .bind(case.kind.as_str())
        .bind(&case.reason)
        .bind(case.expires_at)
        .fetch_one(&mut *transaction)
        .await?;
        transaction.commit().await?;
        row.into_case().ok_or_else(|| sqlx::Error::Protocol("unknown case kind".into()))
    }

    pub async fn cases_for(
        &self,
        guild_id: GuildId,
        user_id: UserId,
        page: i64,
        per_page: i64,
    ) -> sqlx::Result<(Vec<Case>, i64)> {
        let total: i64 = sqlx::query_scalar("SELECT count(*) FROM mod_cases WHERE guild_id = $1 AND user_id = $2")
            .bind(guild_id as i64)
            .bind(user_id as i64)
            .fetch_one(&self.pool)
            .await?;
        let rows: Vec<CaseRow> = sqlx::query_as(trusted_sql!(
            "SELECT {CASE_COLUMNS} FROM mod_cases
             WHERE guild_id = $1 AND user_id = $2
             ORDER BY created_at DESC, id DESC
             LIMIT $3 OFFSET $4"
        ))
        .bind(guild_id as i64)
        .bind(user_id as i64)
        .bind(per_page)
        .bind(page.max(0) * per_page)
        .fetch_all(&self.pool)
        .await?;
        Ok((rows.into_iter().filter_map(CaseRow::into_case).collect(), total))
    }

    pub async fn counts_for(&self, guild_id: GuildId, user_id: UserId) -> sqlx::Result<CaseCounts> {
        let (warns, mutes, bans): (i64, i64, i64) = sqlx::query_as(
            "SELECT count(*) FILTER (WHERE kind = 'warn'),
                    count(*) FILTER (WHERE kind = 'mute'),
                    count(*) FILTER (WHERE kind = 'ban')
             FROM mod_cases WHERE guild_id = $1 AND user_id = $2",
        )
        .bind(guild_id as i64)
        .bind(user_id as i64)
        .fetch_one(&self.pool)
        .await?;
        Ok(CaseCounts { warns, mutes, bans })
    }

    pub async fn log_channel(&self, guild_id: GuildId) -> sqlx::Result<Option<ChannelId>> {
        let channel: Option<Option<i64>> =
            sqlx::query_scalar("SELECT log_channel_id FROM moderation_settings WHERE guild_id = $1")
                .bind(guild_id as i64)
                .fetch_optional(&self.pool)
                .await?;
        Ok(channel.flatten().map(|id| id as u64))
    }

    pub async fn set_log_channel(&self, guild_id: GuildId, channel_id: Option<ChannelId>) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO moderation_settings (guild_id, log_channel_id) VALUES ($1, $2)
             ON CONFLICT (guild_id) DO UPDATE SET log_channel_id = EXCLUDED.log_channel_id, updated_at = now()",
        )
        .bind(guild_id as i64)
        .bind(channel_id.map(|id| id as i64))
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
