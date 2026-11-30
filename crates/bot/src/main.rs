mod commands;
mod components;
mod config;
mod custom_id;
mod discord_roles;
mod events;
mod reply;
mod state;
mod sync;
mod ui;

use std::sync::Arc;

use anyhow::{Context, Result};
use interutils_core::ClanService;
use interutils_core::schema_version::ensure_schema_is_current;
use tracing_subscriber::EnvFilter;
use twilight_gateway::{CloseFrame, EventTypeFlags, Intents, Shard, ShardId, StreamExt as _};
use twilight_http::Client;
use twilight_model::id::Id;

use crate::config::Config;
use crate::discord_roles::DiscordRoles;
use crate::state::{App, AppState};

const INTENTS: Intents = Intents::GUILDS.union(Intents::GUILD_MEMBERS).union(Intents::GUILD_MESSAGES);

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,interutils=debug")))
        .init();
    let _ = rustls::crypto::ring::default_provider().install_default();

    let config = Config::from_environment()?;
    for problem in commands::catalog::mismatches_with(&commands::definitions::all()) {
        tracing::warn!("help is out of sync: {problem}");
    }
    let pool = interutils_core::connect(&config.database_url).await.context("could not connect to Postgres")?;
    ensure_schema_is_current(&pool).await?;

    let http = Arc::new(Client::new(config.discord_token.clone()));
    let application_id = http.current_user_application().await?.model().await?.id;
    let bot_user = http.current_user().await?.model().await?;

    let clans = ClanService::new(pool, DiscordRoles::new(http.clone()));
    let app: App = Arc::new(AppState::new(http.clone(), application_id, bot_user.id, clans));

    register_commands(&app, config.development_guild_id).await?;
    tokio::spawn(sync::post_audit_log(app.clone()));
    tokio::spawn(sync::do_chores(app.clone()));

    let mut shard = Shard::new(ShardId::ONE, config.discord_token, INTENTS);
    tracing::info!(bot = %bot_user.name, "starting the gateway");
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("shutting down");
                shard.close(CloseFrame::NORMAL);
                return Ok(());
            }
            next = shard.next_event(EventTypeFlags::all()) => match next {
                Some(Ok(event)) => {
                    tokio::spawn(events::handle(app.clone(), event));
                }
                Some(Err(error)) => tracing::warn!(%error, "gateway hiccup"),
                None => return Ok(()),
            },
        }
    }
}

async fn register_commands(app: &App, development_guild_id: Option<u64>) -> Result<()> {
    let definitions = commands::definitions::all();
    let interactions = app.http.interaction(app.application_id);
    let registered = match development_guild_id {
        Some(guild_id) => interactions.set_guild_commands(Id::new(guild_id), &definitions).await?.models().await?,
        None => interactions.set_global_commands(&definitions).await?.models().await?,
    };
    app.remember_command_ids(registered.into_iter().filter_map(|command| Some((command.name, command.id?))));
    tracing::info!(scope = if development_guild_id.is_some() { "server" } else { "global" }, "slash commands registered");
    Ok(())
}
