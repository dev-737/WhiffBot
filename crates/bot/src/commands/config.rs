use anyhow::Result;
use interutils_core::ClanError;
use interutils_core::audit::{AuditAction, AuditEvent};
use interutils_core::naming::validate_clan_name;
use interutils_core::settings::{GuildSettings, LimitChanges, RoleSetting};

use crate::commands::definitions::*;
use crate::commands::{Context, EDITING};
use crate::reply::Visibility;
use crate::ui::clan_cards::settings_overview;
use crate::ui::errors::problem_card;

macro_rules! or_explain {
    ($context:expr, $outcome:expr) => {
        match $outcome.map_err(ClanError::from) {
            Ok(value) => value,
            Err(error) => return $context.fail(error).await,
        }
    };
}

pub async fn run(context: &Context<'_>, command: ClanConfigCommand) -> Result<()> {
    if !context.within_limit("config", EDITING).await? {
        return Ok(());
    }
    context.reply.think(Visibility::Private).await?;
    if !context.actor.can_manage_server {
        return context
            .reply
            .show(problem_card(
                "Admins only",
                "Changing clan settings needs the **Manage Server** permission.",
                Some("clanconfig view"),
            ))
            .await;
    }
    match command {
        ClanConfigCommand::View(_) => view(context).await,
        ClanConfigCommand::Role(options) => role(context, options).await,
        ClanConfigCommand::Logs(options) => logs(context, options).await,
        ClanConfigCommand::Limits(options) => limits(context, options).await,
        ClanConfigCommand::Words(options) => words(context, options).await,
    }
}

async fn record_change(context: &Context<'_>, setting: &str, value: impl Into<serde_json::Value>) {
    let event = AuditEvent::new(context.actor.guild_id, context.actor.user_id, AuditAction::SettingsChanged, "")
        .detail("setting", setting)
        .detail("value", value);
    if let Err(error) = context.app.clans.audit().write_now(event).await {
        tracing::warn!(%error, "could not record a settings change");
    }
}

async fn show_saved(context: &Context<'_>, settings: &GuildSettings, headline: &str) -> Result<()> {
    context.reply.show(settings_overview(settings, Some(headline))).await
}

async fn view(context: &Context<'_>) -> Result<()> {
    let settings = or_explain!(context, context.app.clans.settings().for_guild(context.actor.guild_id).await);
    context.reply.show(settings_overview(&settings, None)).await
}

async fn role(context: &Context<'_>, options: ConfigRole) -> Result<()> {
    let (setting, label) = match options.setting {
        RoleChoice::Creator => (RoleSetting::Creator, "creator role"),
        RoleChoice::Staff => (RoleSetting::Staff, "staff role"),
        RoleChoice::Anchor => (RoleSetting::Anchor, "anchor role"),
    };
    let role_id = options.role.as_ref().map(|role| role.id.get());
    if let Some(role) = &options.role
        && role.managed
    {
        return context
            .reply
            .show(problem_card("Pick another role", "That role belongs to a bot or integration.", Some("clanconfig role")))
            .await;
    }
    let settings =
        or_explain!(context, context.app.clans.settings().set_role(context.actor.guild_id, setting, role_id).await);
    record_change(context, label, role_id.map(|id| id.to_string())).await;
    let headline = match (options.setting, role_id) {
        (_, None) => format!("The {label} was cleared."),
        (RoleChoice::Anchor, Some(id)) => format!(
            "New clan roles will be placed just below <@&{id}>. Make sure the bot's own role sits above it."
        ),
        (_, Some(id)) => format!("The {label} is now <@&{id}>."),
    };
    show_saved(context, &settings, &headline).await
}

async fn logs(context: &Context<'_>, options: ConfigLogs) -> Result<()> {
    let channel_id = options.channel.as_ref().map(|channel| channel.id.get());
    let settings =
        or_explain!(context, context.app.clans.settings().set_log_channel(context.actor.guild_id, channel_id).await);
    record_change(context, "log channel", channel_id.map(|id| id.to_string())).await;
    let headline = match channel_id {
        Some(id) => format!("Clan activity will be posted in <#{id}>."),
        None => "Clan activity will no longer be posted anywhere. It is still kept for /clanstaff history.".into(),
    };
    show_saved(context, &settings, &headline).await
}

fn hours_to_minutes(hours: Option<i64>) -> Option<i32> {
    hours.map(|hours| (hours * 60) as i32)
}

async fn limits(context: &Context<'_>, options: ConfigLimits) -> Result<()> {
    let changes = LimitChanges {
        max_members: options.max_members.map(|value| value as i32),
        max_managers: options.max_managers.map(|value| value as i32),
        max_clans: options.max_clans.map(|value| value as i32),
        invite_ttl_minutes: hours_to_minutes(options.invite_hours),
        rejoin_cooldown_minutes: hours_to_minutes(options.rejoin_hours),
        rename_cooldown_minutes: hours_to_minutes(options.rename_hours),
        daily_invite_limit: options.daily_invites.map(|value| value as i32),
    };
    if changes == LimitChanges::default() {
        return view(context).await;
    }
    let settings =
        or_explain!(context, context.app.clans.settings().change_limits(context.actor.guild_id, changes).await);
    record_change(context, "limits", format!("{changes:?}")).await;
    show_saved(context, &settings, "The new limits apply right away. Existing clans keep their members.").await
}

async fn words(context: &Context<'_>, options: ConfigWords) -> Result<()> {
    let store = context.app.clans.settings();
    let guild_id = context.actor.guild_id;
    let word = options.word.as_deref().map(str::trim).filter(|word| !word.is_empty()).map(str::to_lowercase);
    let needs_word = || {
        problem_card("Which word?", "Fill in the **word** option for that action.", Some("clanconfig words"))
    };
    match (options.action, word) {
        (WordAction::List, _) => view(context).await,
        (WordAction::Add, Some(word)) => {
            let settings = or_explain!(context, store.block_word(guild_id, &word).await);
            record_change(context, "blocked word added", word.clone()).await;
            let existing = existing_clans_using(context, &settings).await;
            let mut headline = format!("Clan names can no longer contain ||{word}||.");
            if !existing.is_empty() {
                headline.push_str(&format!(
                    "\nThese clans already break the rule: {}. Use /clanstaff rename to fix them.",
                    existing.join(", ")
                ));
            }
            show_saved(context, &settings, &headline).await
        }
        (WordAction::Remove, Some(word)) => {
            let settings = or_explain!(context, store.unblock_word(guild_id, &word).await);
            record_change(context, "blocked word removed", word.clone()).await;
            show_saved(context, &settings, &format!("||{word}|| is allowed again.")).await
        }
        (_, None) => context.reply.show(needs_word()).await,
    }
}

async fn existing_clans_using(context: &Context<'_>, settings: &GuildSettings) -> Vec<String> {
    let (clans, _) = match context.app.clans.clans_page(context.actor.guild_id, 0, i64::from(settings.max_clans)).await {
        Ok(page) => page,
        Err(_) => return Vec::new(),
    };
    clans
        .into_iter()
        .filter(|summary| validate_clan_name(&summary.clan.name, &settings.blocked_words).is_err())
        .map(|summary| format!("**{}**", summary.clan.name))
        .take(10)
        .collect()
}
