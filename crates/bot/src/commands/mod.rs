pub mod catalog;
pub mod clan;
pub mod config;
pub mod definitions;
pub mod help;
pub mod moderation;
pub mod staff;

use std::time::Duration;

use anyhow::Result;
use interutils_core::rate_limit::Limit;
use interutils_core::{Actor, ClanError};
use twilight_interactions::command::{CommandInputData, CommandModel};
use twilight_model::application::command::{CommandOptionChoice, CommandOptionChoiceValue};
use twilight_model::application::interaction::Interaction;
use twilight_model::application::interaction::application_command::{CommandData, CommandDataOption, CommandOptionValue};
use twilight_model::guild::{GuildFeature, Permissions};

use crate::reply::{Reply, Visibility};
use crate::state::App;
use crate::ui::errors::{clan_error_card, problem_card, slow_down_card};

pub const ANY_COMMAND: Limit = Limit::new(8, Duration::from_millis(1250));
pub const INVITING: Limit = Limit::new(5, Duration::from_secs(12));
pub const EDITING: Limit = Limit::new(3, Duration::from_secs(20));
pub const FOUNDING: Limit = Limit::new(2, Duration::from_secs(60));
pub const ASKING_TO_JOIN: Limit = Limit::new(3, Duration::from_secs(20));
pub const MODERATING: Limit = Limit::new(5, Duration::from_secs(6));
pub const CLICKING: Limit = Limit::new(10, Duration::from_secs(1));

pub struct Context<'a> {
    pub app: &'a App,
    pub interaction: &'a Interaction,
    pub reply: Reply<'a>,
    pub actor: Actor,
    pub permissions: Permissions,
}

impl<'a> Context<'a> {
    pub fn new(app: &'a App, interaction: &'a Interaction) -> Option<Self> {
        let guild_id = interaction.guild_id?.get();
        let member = interaction.member.as_ref()?;
        let user_id = interaction.author_id()?.get();
        let permissions = member.permissions.unwrap_or_else(Permissions::empty);
        Some(Context {
            app,
            interaction,
            reply: Reply::to(app, interaction),
            permissions,
            actor: Actor {
                guild_id,
                user_id,
                role_ids: member.roles.iter().map(|role| role.get()).collect(),
                can_manage_server: permissions.intersects(Permissions::MANAGE_GUILD | Permissions::ADMINISTRATOR),
            },
        })
    }

    pub async fn within_limit(&self, action: &'static str, limit: Limit) -> Result<bool> {
        match self.app.limiter.try_take(self.actor.user_id, action, limit) {
            Ok(()) => Ok(true),
            Err(wait) => {
                self.reply.send_now(slow_down_card(wait), Visibility::Private).await?;
                Ok(false)
            }
        }
    }

    pub async fn fail(&self, error: ClanError) -> Result<()> {
        self.reply.show(clan_error_card(self.app, &error)).await
    }

    pub fn server_has(&self, feature: GuildFeature) -> Option<bool> {
        let features = self.interaction.guild.as_ref()?.features.as_ref()?;
        Some(features.contains(&feature))
    }
}

pub async fn run(app: &App, interaction: &Interaction, data: CommandData) -> Result<()> {
    let Some(context) = Context::new(app, interaction) else {
        return Reply::to(app, interaction)
            .send_now(problem_card("Server only", "Clan commands only work inside a server.", None), Visibility::Private)
            .await;
    };
    if !context.within_limit("command", ANY_COMMAND).await? {
        return Ok(());
    }

    let name = data.name.clone();
    let input = CommandInputData::from(data);
    match name.as_str() {
        "help" => match definitions::HelpCommand::from_interaction(input) {
            Ok(command) => help::run(&context, command).await,
            Err(error) => unreadable(&context, &name, error).await,
        },
        "clan" => match definitions::ClanCommand::from_interaction(input) {
            Ok(command) => clan::run(&context, command).await,
            Err(error) => unreadable(&context, &name, error).await,
        },
        "clanstaff" => match definitions::ClanStaffCommand::from_interaction(input) {
            Ok(command) => staff::run(&context, command).await,
            Err(error) => unreadable(&context, &name, error).await,
        },
        "clanconfig" => match definitions::ClanConfigCommand::from_interaction(input) {
            Ok(command) => config::run(&context, command).await,
            Err(error) => unreadable(&context, &name, error).await,
        },
        "ban" | "unban" | "mute" | "unmute" | "warn" | "modlogs" | "whois" | "modconfig" => {
            moderation::run(&context, &name, input).await
        }
        unknown => {
            context.reply.send_now(help::unknown_command(app, unknown), Visibility::Private).await
        }
    }
}

async fn unreadable(context: &Context<'_>, name: &str, error: impl std::fmt::Display) -> Result<()> {
    tracing::warn!(command = name, %error, "could not read command options");
    context.reply.send_now(help::unknown_command(context.app, name), Visibility::Private).await
}

pub async fn autocomplete(app: &App, interaction: &Interaction, data: CommandData) -> Result<()> {
    let reply = Reply::to(app, interaction);
    let Some((option_name, typed)) = focused_option(&data.options) else {
        return reply.suggest(Vec::new()).await;
    };
    let choices = match (data.name.as_str(), option_name.as_str()) {
        ("help", "command") => help::suggestions(&typed),
        (_, "clan") => match interaction.guild_id {
            Some(guild_id) => app
                .clans
                .clans_matching(guild_id.get(), &typed, 25)
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|clan| choice(&clan.name, &clan.name))
                .collect(),
            None => Vec::new(),
        },
        _ => Vec::new(),
    };
    reply.suggest(choices).await
}

pub fn choice(label: &str, value: &str) -> CommandOptionChoice {
    CommandOptionChoice {
        name: label.chars().take(100).collect(),
        name_localizations: None,
        value: CommandOptionChoiceValue::String(value.chars().take(100).collect()),
    }
}

fn focused_option(options: &[CommandDataOption]) -> Option<(String, String)> {
    options.iter().find_map(|option| match &option.value {
        CommandOptionValue::Focused(typed, _) => Some((option.name.clone(), typed.clone())),
        CommandOptionValue::SubCommand(nested) | CommandOptionValue::SubCommandGroup(nested) => focused_option(nested),
        _ => None,
    })
}
