use sqlx::{FromRow, PgPool};

use crate::model::{Actor, ChannelId, GuildId, RoleId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuildSettings {
    pub guild_id: GuildId,
    pub creator_role_id: Option<RoleId>,
    pub staff_role_id: Option<RoleId>,
    pub log_channel_id: Option<ChannelId>,
    pub anchor_role_id: Option<RoleId>,
    pub max_members: i32,
    pub max_managers: i32,
    pub max_clans: i32,
    pub invite_ttl_minutes: i32,
    pub rejoin_cooldown_minutes: i32,
    pub rename_cooldown_minutes: i32,
    pub daily_invite_limit: i32,
    pub blocked_words: Vec<String>,
}

impl GuildSettings {
    pub fn treats_as_staff(&self, actor: &Actor) -> bool {
        actor.can_manage_server || actor.has_role(self.staff_role_id)
    }
}

#[derive(FromRow)]
struct GuildSettingsRow {
    guild_id: i64,
    creator_role_id: Option<i64>,
    staff_role_id: Option<i64>,
    log_channel_id: Option<i64>,
    anchor_role_id: Option<i64>,
    max_members: i32,
    max_managers: i32,
    max_clans: i32,
    invite_ttl_minutes: i32,
    rejoin_cooldown_minutes: i32,
    rename_cooldown_minutes: i32,
    daily_invite_limit: i32,
    blocked_words: Vec<String>,
}

impl From<GuildSettingsRow> for GuildSettings {
    fn from(row: GuildSettingsRow) -> Self {
        let snowflake = |value: Option<i64>| value.map(|id| id as u64);
        GuildSettings {
            guild_id: row.guild_id as u64,
            creator_role_id: snowflake(row.creator_role_id),
            staff_role_id: snowflake(row.staff_role_id),
            log_channel_id: snowflake(row.log_channel_id),
            anchor_role_id: snowflake(row.anchor_role_id),
            max_members: row.max_members,
            max_managers: row.max_managers,
            max_clans: row.max_clans,
            invite_ttl_minutes: row.invite_ttl_minutes,
            rejoin_cooldown_minutes: row.rejoin_cooldown_minutes,
            rename_cooldown_minutes: row.rename_cooldown_minutes,
            daily_invite_limit: row.daily_invite_limit,
            blocked_words: row.blocked_words,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleSetting {
    Creator,
    Staff,
    Anchor,
}

impl RoleSetting {
    const fn column(self) -> &'static str {
        match self {
            RoleSetting::Creator => "creator_role_id",
            RoleSetting::Staff => "staff_role_id",
            RoleSetting::Anchor => "anchor_role_id",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LimitChanges {
    pub max_members: Option<i32>,
    pub max_managers: Option<i32>,
    pub max_clans: Option<i32>,
    pub invite_ttl_minutes: Option<i32>,
    pub rejoin_cooldown_minutes: Option<i32>,
    pub rename_cooldown_minutes: Option<i32>,
    pub daily_invite_limit: Option<i32>,
}

#[derive(Clone)]
pub struct SettingsStore {
    pool: PgPool,
}

impl SettingsStore {
    pub fn new(pool: PgPool) -> Self {
        SettingsStore { pool }
    }

    pub async fn for_guild(&self, guild_id: GuildId) -> sqlx::Result<GuildSettings> {
        let row: GuildSettingsRow = sqlx::query_as(
            "INSERT INTO guild_settings (guild_id) VALUES ($1)
             ON CONFLICT (guild_id) DO UPDATE SET guild_id = EXCLUDED.guild_id
             RETURNING *",
        )
        .bind(guild_id as i64)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.into())
    }

    pub async fn set_role(
        &self,
        guild_id: GuildId,
        setting: RoleSetting,
        role_id: Option<RoleId>,
    ) -> sqlx::Result<GuildSettings> {
        self.for_guild(guild_id).await?;
        let statement = format!(
            "UPDATE guild_settings SET {} = $2, updated_at = now() WHERE guild_id = $1",
            setting.column()
        );
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(guild_id as i64)
            .bind(role_id.map(|id| id as i64))
            .execute(&self.pool)
            .await?;
        self.for_guild(guild_id).await
    }

    pub async fn set_log_channel(
        &self,
        guild_id: GuildId,
        channel_id: Option<ChannelId>,
    ) -> sqlx::Result<GuildSettings> {
        self.for_guild(guild_id).await?;
        sqlx::query("UPDATE guild_settings SET log_channel_id = $2, updated_at = now() WHERE guild_id = $1")
            .bind(guild_id as i64)
            .bind(channel_id.map(|id| id as i64))
            .execute(&self.pool)
            .await?;
        self.for_guild(guild_id).await
    }

    pub async fn change_limits(&self, guild_id: GuildId, changes: LimitChanges) -> sqlx::Result<GuildSettings> {
        self.for_guild(guild_id).await?;
        sqlx::query(
            "UPDATE guild_settings SET
                max_members             = COALESCE($2, max_members),
                max_managers            = COALESCE($3, max_managers),
                max_clans               = COALESCE($4, max_clans),
                invite_ttl_minutes      = COALESCE($5, invite_ttl_minutes),
                rejoin_cooldown_minutes = COALESCE($6, rejoin_cooldown_minutes),
                rename_cooldown_minutes = COALESCE($7, rename_cooldown_minutes),
                daily_invite_limit      = COALESCE($8, daily_invite_limit),
                updated_at              = now()
             WHERE guild_id = $1",
        )
        .bind(guild_id as i64)
        .bind(changes.max_members)
        .bind(changes.max_managers)
        .bind(changes.max_clans)
        .bind(changes.invite_ttl_minutes)
        .bind(changes.rejoin_cooldown_minutes)
        .bind(changes.rename_cooldown_minutes)
        .bind(changes.daily_invite_limit)
        .execute(&self.pool)
        .await?;
        self.for_guild(guild_id).await
    }

    pub async fn block_word(&self, guild_id: GuildId, word: &str) -> sqlx::Result<GuildSettings> {
        self.for_guild(guild_id).await?;
        sqlx::query(
            "UPDATE guild_settings
             SET blocked_words = array_append(array_remove(blocked_words, $2), $2), updated_at = now()
             WHERE guild_id = $1",
        )
        .bind(guild_id as i64)
        .bind(word.trim().to_lowercase())
        .execute(&self.pool)
        .await?;
        self.for_guild(guild_id).await
    }

    pub async fn unblock_word(&self, guild_id: GuildId, word: &str) -> sqlx::Result<GuildSettings> {
        self.for_guild(guild_id).await?;
        sqlx::query(
            "UPDATE guild_settings SET blocked_words = array_remove(blocked_words, $2), updated_at = now()
             WHERE guild_id = $1",
        )
        .bind(guild_id as i64)
        .bind(word.trim().to_lowercase())
        .execute(&self.pool)
        .await?;
        self.for_guild(guild_id).await
    }
}
