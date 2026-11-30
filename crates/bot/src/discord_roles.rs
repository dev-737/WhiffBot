use std::sync::Arc;

use interutils_core::model::{GuildId, RoleId, UserId};
use interutils_core::roles::{RoleColors, RoleGateway, RoleGatewayError, RoleIcon, RoleResult};
use twilight_http::Client;
use twilight_http::request::AuditLogReason;
use twilight_model::guild::{Permissions, RoleColors as DiscordRoleColors};
use twilight_model::id::Id;

pub struct DiscordRoles {
    http: Arc<Client>,
}

impl DiscordRoles {
    pub fn new(http: Arc<Client>) -> Self {
        DiscordRoles { http }
    }
}

fn refused(error: impl std::fmt::Display) -> RoleGatewayError {
    RoleGatewayError(error.to_string())
}

const AUDIT_REASON: &str = "Clan system";

impl RoleGateway for DiscordRoles {
    async fn create_clan_role(&self, guild_id: GuildId, name: &str, place_below: Option<RoleId>) -> RoleResult<RoleId> {
        let guild = Id::new(guild_id);
        let role = self
            .http
            .create_role(guild)
            .name(name)
            .permissions(Permissions::empty())
            .mentionable(false)
            .hoist(true)
            .reason(AUDIT_REASON)
            .await
            .map_err(refused)?
            .model()
            .await
            .map_err(refused)?;

        if let Some(anchor_id) = place_below {
            let roles = self.http.roles(guild).await.map_err(refused)?.models().await.map_err(refused)?;
            if let Some(anchor) = roles.iter().find(|role| role.id.get() == anchor_id) {
                let position = anchor.position.saturating_sub(1).max(1) as u64;
                let placement = [twilight_model::guild::RolePosition { id: role.id, position }];
                if let Err(error) = self.http.update_role_positions(guild, &placement).await {
                    tracing::warn!(%error, role = role.id.get(), "created clan role but could not move it below the anchor");
                }
            }
        }
        Ok(role.id.get())
    }

    async fn rename_role(&self, guild_id: GuildId, role_id: RoleId, name: &str) -> RoleResult<()> {
        self.http
            .update_role(Id::new(guild_id), Id::new(role_id))
            .name(Some(name))
            .reason(AUDIT_REASON)
            .await
            .map_err(refused)?;
        Ok(())
    }

    async fn recolor_role(&self, guild_id: GuildId, role_id: RoleId, colors: RoleColors) -> RoleResult<()> {
        let request = self.http.update_role(Id::new(guild_id), Id::new(role_id)).reason(AUDIT_REASON);
        let request = match colors.primary {
            Some(primary) => request.colors(Some(DiscordRoleColors {
                primary_color: primary,
                secondary_color: colors.secondary,
                tertiary_color: None,
            })),
            None => request.color(None),
        };
        request.await.map_err(refused)?;
        Ok(())
    }

    async fn set_role_icon(&self, guild_id: GuildId, role_id: RoleId, icon: &RoleIcon) -> RoleResult<()> {
        let request = self.http.update_role(Id::new(guild_id), Id::new(role_id)).reason(AUDIT_REASON);
        let request = match icon {
            RoleIcon::Image { data_uri } => request.icon(Some(data_uri)).unicode_emoji(None),
            RoleIcon::Emoji(emoji) => request.unicode_emoji(Some(emoji)).icon(None),
            RoleIcon::Removed => request.icon(None).unicode_emoji(None),
        };
        request.await.map_err(refused)?;
        Ok(())
    }

    async fn delete_role(&self, guild_id: GuildId, role_id: RoleId) -> RoleResult<()> {
        self.http
            .delete_role(Id::new(guild_id), Id::new(role_id))
            .reason(AUDIT_REASON)
            .await
            .map_err(refused)?;
        Ok(())
    }

    async fn grant_role(&self, guild_id: GuildId, user_id: UserId, role_id: RoleId) -> RoleResult<()> {
        self.http
            .add_guild_member_role(Id::new(guild_id), Id::new(user_id), Id::new(role_id))
            .reason(AUDIT_REASON)
            .await
            .map_err(refused)?;
        Ok(())
    }

    async fn revoke_role(&self, guild_id: GuildId, user_id: UserId, role_id: RoleId) -> RoleResult<()> {
        self.http
            .remove_guild_member_role(Id::new(guild_id), Id::new(user_id), Id::new(role_id))
            .reason(AUDIT_REASON)
            .await
            .map_err(refused)?;
        Ok(())
    }

    async fn role_name_in_use(&self, guild_id: GuildId, name: &str, ignoring: Option<RoleId>) -> RoleResult<bool> {
        let roles = self.http.roles(Id::new(guild_id)).await.map_err(refused)?.models().await.map_err(refused)?;
        let wanted = name.to_lowercase();
        Ok(roles
            .iter()
            .filter(|role| Some(role.id.get()) != ignoring)
            .any(|role| role.name.to_lowercase() == wanted))
    }
}
