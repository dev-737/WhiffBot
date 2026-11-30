use std::time::Duration;

use anyhow::Result;
use interutils_core::rate_limit::Limit;
use twilight_model::application::interaction::{Interaction, InteractionData, InteractionType};
use twilight_model::channel::Message;
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::gateway::event::Event;

use crate::commands::{self, catalog, help};
use crate::reply::{Reply, Visibility};
use crate::state::App;
use crate::sync;
use crate::ui::errors::unexpected_card;

const MENTIONS: Limit = Limit::new(3, Duration::from_secs(10));

pub async fn handle(app: App, event: Event) {
    let outcome = match event {
        Event::InteractionCreate(created) => on_interaction(&app, created.0).await,
        Event::MemberRemove(removed) => {
            let guild_id = removed.guild_id.get();
            app.clans.forget_member_who_left_server(guild_id, removed.user.id.get()).await.map(drop).map_err(Into::into)
        }
        Event::MemberUpdate(updated) => {
            let roles: Vec<u64> = updated.roles.iter().map(|role| role.get()).collect();
            app.clans
                .repair_member_roles(updated.guild_id.get(), updated.user.id.get(), &roles)
                .await
                .map(|repair| {
                    if !repair.revoked.is_empty() {
                        tracing::info!(user = updated.user.id.get(), roles = ?repair.revoked, "removed clan roles given by hand");
                    }
                })
                .map_err(Into::into)
        }
        Event::RoleDelete(deleted) => app
            .clans
            .rebuild_deleted_role(deleted.guild_id.get(), deleted.role_id.get())
            .await
            .map(|rebuilt| {
                if let Some(clan) = rebuilt {
                    tracing::warn!(clan = clan.id, "clan role was deleted by hand and has been rebuilt");
                }
            })
            .map_err(Into::into),
        Event::MessageCreate(created) => on_mention(&app, &created.message).await,
        Event::GuildCreate(created) => {
            let guild_id = created.id();
            tokio::spawn(sync::reconcile_guild(app.clone(), guild_id));
            Ok(())
        }
        Event::Ready(ready) => {
            tracing::info!(user = %ready.user.name, guilds = ready.guilds.len(), "connected to Discord");
            Ok(())
        }
        _ => Ok(()),
    };
    if let Err(error) = outcome {
        tracing::error!(error = %error, "event handling failed");
    }
}

async fn on_interaction(app: &App, interaction: Interaction) -> Result<()> {
    let outcome = match (&interaction.kind, &interaction.data) {
        (InteractionType::ApplicationCommandAutocomplete, Some(InteractionData::ApplicationCommand(data))) => {
            commands::autocomplete(app, &interaction, (**data).clone()).await
        }
        (InteractionType::ApplicationCommand, Some(InteractionData::ApplicationCommand(data))) => {
            commands::run(app, &interaction, (**data).clone()).await
        }
        (InteractionType::MessageComponent, Some(InteractionData::MessageComponent(data))) => {
            crate::components::run(app, &interaction, data).await
        }
        _ => Ok(()),
    };
    if let Err(error) = &outcome {
        tracing::error!(error = %error, "interaction failed");
        let reply = Reply::to(app, &interaction);
        if reply.show(unexpected_card()).await.is_err() {
            let _ = reply.send_now(unexpected_card(), Visibility::Private).await;
        }
    }
    Ok(())
}

async fn on_mention(app: &App, message: &Message) -> Result<()> {
    if message.author.bot || message.guild_id.is_none() {
        return Ok(());
    }
    let bot = app.bot_user_id.get();
    let plain_mention = format!("<@{bot}>");
    let nickname_mention = format!("<@!{bot}>");
    if !message.content.contains(&plain_mention) && !message.content.contains(&nickname_mention) {
        return Ok(());
    }
    if app.limiter.try_take(message.author.id.get(), "mention", MENTIONS).is_err() {
        return Ok(());
    }
    let asked = message.content.replace(&plain_mention, " ").replace(&nickname_mention, " ");
    let asked = catalog::tidy_query(&asked);
    let card = if asked.is_empty() {
        help::home(app, None)
    } else {
        match catalog::guide(&asked) {
            Some(guide) => help::command_page(app, guide),
            None => help::unknown_command(app, &asked),
        }
    };
    app.http
        .create_message(message.channel_id)
        .reply(message.id)
        .fail_if_not_exists(false)
        .flags(MessageFlags::IS_COMPONENTS_V2)
        .components(&card)
        .allowed_mentions(Some(&AllowedMentions::default()))
        .await?;
    Ok(())
}
