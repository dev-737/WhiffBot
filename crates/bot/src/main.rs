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
use serde_json::Value;
use twilight_http::Client;
use twilight_http::request::Request;
use twilight_http::routing::Route;
use twilight_model::application::command::Command;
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

    let moderation = interutils_core::moderation::Moderation::new(pool.clone());
    let clans = ClanService::new(pool, DiscordRoles::new(http.clone()));
    let app: App = Arc::new(AppState::new(http.clone(), application_id, &bot_user, clans, moderation));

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
        None => set_global_commands_keeping_entry_point(app, &definitions).await?,
    };
    app.remember_command_ids(registered.into_iter().filter_map(|command| Some((command.name, command.id?))));
    tracing::info!(scope = if development_guild_id.is_some() { "server" } else { "global" }, "slash commands registered");
    Ok(())
}

const ENTRY_POINT_COMMAND: u64 = 4;

async fn set_global_commands_keeping_entry_point(app: &App, definitions: &[Command]) -> Result<Vec<Command>> {
    let application_id = app.application_id.get();
    let current = Request::builder(&Route::GetGlobalCommands { application_id, with_localizations: Some(true) }).build()?;
    let current: Vec<Value> = app.http.request::<Vec<Value>>(current).await?.model().await?;

    let mut wanted: Vec<Value> = definitions.iter().map(serde_json::to_value).collect::<Result<_, _>>()?;
    wanted.extend(current.into_iter().filter(|command| command["type"].as_u64() == Some(ENTRY_POINT_COMMAND)));

    let replace = Request::builder(&Route::SetGlobalCommands { application_id }).json(&wanted).build()?;
    Ok(app.http.request::<Vec<Command>>(replace).await?.model().await?)
}
