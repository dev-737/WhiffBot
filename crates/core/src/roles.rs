use std::future::Future;

use crate::model::{GuildId, RoleId, UserId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleGatewayError(pub String);

impl std::fmt::Display for RoleGatewayError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl From<RoleGatewayError> for crate::ClanError {
    fn from(error: RoleGatewayError) -> Self {
        crate::ClanError::Discord(error.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoleIcon {
    Image { data_uri: String },
    Emoji(String),
    Removed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoleColors {
    pub primary: Option<u32>,
    pub secondary: Option<u32>,
}

pub type RoleResult<T> = Result<T, RoleGatewayError>;

pub trait RoleGateway: Send + Sync + 'static {
    fn create_clan_role(
        &self,
        guild_id: GuildId,
        name: &str,
        place_below: Option<RoleId>,
    ) -> impl Future<Output = RoleResult<RoleId>> + Send;

    fn rename_role(
        &self,
        guild_id: GuildId,
        role_id: RoleId,
        name: &str,
    ) -> impl Future<Output = RoleResult<()>> + Send;

    fn recolor_role(
        &self,
        guild_id: GuildId,
        role_id: RoleId,
        colors: RoleColors,
    ) -> impl Future<Output = RoleResult<()>> + Send;

    fn set_role_icon(
        &self,
        guild_id: GuildId,
        role_id: RoleId,
        icon: &RoleIcon,
    ) -> impl Future<Output = RoleResult<()>> + Send;

    fn delete_role(&self, guild_id: GuildId, role_id: RoleId) -> impl Future<Output = RoleResult<()>> + Send;

    fn grant_role(
        &self,
        guild_id: GuildId,
        user_id: UserId,
        role_id: RoleId,
    ) -> impl Future<Output = RoleResult<()>> + Send;

    fn revoke_role(
        &self,
        guild_id: GuildId,
        user_id: UserId,
        role_id: RoleId,
    ) -> impl Future<Output = RoleResult<()>> + Send;

    fn role_name_in_use(
        &self,
        guild_id: GuildId,
        name: &str,
        ignoring: Option<RoleId>,
    ) -> impl Future<Output = RoleResult<bool>> + Send;
}
