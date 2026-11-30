use std::collections::HashSet;
use std::time::Duration;

use anyhow::Result;
use tokio::sync::broadcast::error::RecvError;
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, UserMarker};

use crate::state::App;
use crate::ui::clan_cards::audit_entry;

const MEMBERS_PER_PAGE: u16 = 1000;
const CHORE_INTERVAL: Duration = Duration::from_secs(10 * 60);

pub async fn reconcile_guild(app: App, guild_id: Id<GuildMarker>) {
    if let Err(error) = reconcile(&app, guild_id).await {
        tracing::warn!(guild = guild_id.get(), %error, "could not reconcile clan roles");
    }
}

async fn reconcile(app: &App, guild_id: Id<GuildMarker>) -> Result<()> {
    let guild = guild_id.get();
    let clan_roles: HashSet<u64> = app.clans.clan_role_ids(guild).await?.into_iter().collect();
    let mut clan_members: HashSet<u64> = app.clans.members_in_guild(guild).await?.into_iter().collect();
    if clan_roles.is_empty() && clan_members.is_empty() {
        return Ok(());
    }

    let mut after: Option<Id<UserMarker>> = None;
    let mut repaired = 0usize;
    loop {
        let mut request = app.http.guild_members(guild_id).limit(MEMBERS_PER_PAGE);
        if let Some(last) = after {
            request = request.after(last);
        }
        let members = request.await?.models().await?;
        for member in &members {
            let user_id = member.user.id.get();
            let roles: Vec<u64> = member.roles.iter().map(|role| role.get()).collect();
            let wears_clan_role = roles.iter().any(|role| clan_roles.contains(role));
            let is_clan_member = clan_members.remove(&user_id);
            if wears_clan_role || is_clan_member {
                let repair = app.clans.repair_member_roles(guild, user_id, &roles).await?;
                repaired += repair.granted.len() + repair.revoked.len();
            }
        }
        after = members.last().map(|member| member.user.id);
        if members.len() < usize::from(MEMBERS_PER_PAGE) {
            break;
        }
    }

    for departed in clan_members {
        app.clans.forget_member_who_left_server(guild, departed).await?;
    }
    if repaired > 0 {
        tracing::info!(guild, repaired, "fixed clan roles that drifted while the bot was offline");
    }
    Ok(())
}

pub async fn post_audit_log(app: App) {
    let mut feed = app.clans.audit().subscribe();
    loop {
        let record = match feed.recv().await {
            Ok(record) => record,
            Err(RecvError::Lagged(missed)) => {
                tracing::warn!(missed, "audit log channel fell behind; some entries were not posted");
                continue;
            }
            Err(RecvError::Closed) => return,
        };
        let settings = match app.clans.settings().for_guild(record.event.guild_id).await {
            Ok(settings) => settings,
            Err(error) => {
                tracing::warn!(%error, "could not load settings for the audit log");
                continue;
            }
        };
        let Some(channel_id) = settings.log_channel_id else {
            continue;
        };
        let card = audit_entry(&record);
        let posted = app
            .http
            .create_message(Id::new(channel_id))
            .components(&card)
            .flags(MessageFlags::IS_COMPONENTS_V2)
            .allowed_mentions(Some(&AllowedMentions::default()))
            .await;
        if let Err(error) = posted {
            tracing::warn!(channel = channel_id, %error, "could not post to the clan log channel");
        }
    }
}

pub async fn do_chores(app: App) {
    let mut every = tokio::time::interval(CHORE_INTERVAL);
    loop {
        every.tick().await;
        match app.clans.expire_stale_invites().await {
            Ok(0) => {}
            Ok(expired) => tracing::debug!(expired, "expired old invites"),
            Err(error) => tracing::warn!(%error, "could not expire old invites"),
        }
        app.limiter.forget_idle(CHORE_INTERVAL);
    }
}
