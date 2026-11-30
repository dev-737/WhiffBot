use std::time::Duration;

use interutils_core::ClanError;
use twilight_model::channel::message::component::Component;

use crate::custom_id::ComponentAction;
use crate::state::App;
use crate::ui::{Card, Tone, secondary, with_emoji};

struct NextStep {
    hint: String,
    command: Option<&'static str>,
}

fn next_step(app: &App, error: &ClanError) -> NextStep {
    let step = |hint: String, command: &'static str| NextStep { hint, command: Some(command) };
    match error {
        ClanError::Database(_) | ClanError::Discord(_) => NextStep {
            hint: "If it keeps happening, let a staff member know. The bot's role may need to sit higher in \
                   the role list."
                .into(),
            command: None,
        },
        ClanError::CreationNotConfigured => step(
            format!("A server admin can turn clan creation on with {}.", app.mention("clanconfig role")),
            "clanconfig role",
        ),
        ClanError::MissingCreatorRole { .. } => step(
            format!("Meanwhile, find a clan to join with {}.", app.mention("clan list")),
            "clan list",
        ),
        ClanError::AlreadyInClan { .. } => step(
            format!("Leave first with {} if you want to switch.", app.mention("clan leave")),
            "clan leave",
        ),
        ClanError::NotInClan => step(
            format!(
                "Browse clans with {}, check your {} or start one with {}.",
                app.mention("clan list"),
                app.mention("clan invites"),
                app.mention("clan create")
            ),
            "clan list",
        ),
        ClanError::NeedsRank { .. } => step(
            format!("See what your rank can do in {}.", app.mention("help")),
            "help",
        ),
        ClanError::LeaderMustTransferFirst => step(
            format!("Use {} or {}.", app.mention("clan transfer"), app.mention("clan disband")),
            "clan transfer",
        ),
        ClanError::InvalidName(_) | ClanError::NameTaken => step(
            "Try a different name. Letters, numbers and simple punctuation work best.".into(),
            "clan create",
        ),
        ClanError::ClanFull { .. } => step(
            format!("Make room with {} or ask staff about the limit.", app.mention("clan kick")),
            "clan kick",
        ),
        ClanError::ManagerLimit { .. } => step(
            format!("Free a slot with {}.", app.mention("clan demote")),
            "clan demote",
        ),
        ClanError::InvitesTurnedOff | ClanError::TargetAlreadyInClan => step(
            format!("They can still ask to join you with {}.", app.mention("clan join")),
            "clan join",
        ),
        ClanError::InviteAlreadyPending | ClanError::DailyInviteLimit { .. } => step(
            format!("Check who's waiting with {}.", app.mention("clan requests")),
            "clan requests",
        ),
        ClanError::InviteExpired | ClanError::InviteNotFound | ClanError::InviteNotForYou => step(
            format!("Your own invites are in {}.", app.mention("clan invites")),
            "clan invites",
        ),
        ClanError::NotRecruiting | ClanError::TooManyRequests { .. } | ClanError::RequestAlreadyPending => step(
            format!("Find other clans in {}.", app.mention("clan list")),
            "clan list",
        ),
        ClanError::RenameCooldown { .. } => step(
            format!("Meanwhile you can still change the color with {}.", app.mention("clan color")),
            "clan color",
        ),
        ClanError::RejoinCooldown { .. } => NextStep {
            hint: "The cooldown stops people hopping between clans.".into(),
            command: Some("clan invites"),
        },
        _ => NextStep { hint: String::new(), command: None },
    }
}

pub fn clan_error_card(app: &App, error: &ClanError) -> Vec<Component> {
    if let ClanError::Database(source) = error {
        tracing::error!(%source, "database error while handling an interaction");
    }
    if let ClanError::Discord(source) = error {
        tracing::warn!(%source, "Discord refused a clan change");
    }
    let step = next_step(app, error);
    let hint = if step.hint.is_empty() { String::new() } else { format!("\n-# 💡 {}", step.hint) };
    let mut card = Card::new(Tone::Danger).text(format!("### ❌ That didn't work\n{error}{hint}"));
    if let Some(command) = step.command {
        card = card.buttons([with_emoji(
            secondary(format!("Help: /{command}"), ComponentAction::HelpCommand(command.into()).encode()),
            "📖",
        )]);
    }
    card.build()
}

pub fn problem_card(title: &str, explanation: impl Into<String>, help_for: Option<&str>) -> Vec<Component> {
    let mut card = Card::new(Tone::Warning).text(format!("### ⚠️ {title}\n{}", explanation.into()));
    if let Some(command) = help_for {
        card = card.buttons([with_emoji(
            secondary(format!("Help: /{command}"), ComponentAction::HelpCommand(command.into()).encode()),
            "📖",
        )]);
    }
    card.build()
}

pub fn slow_down_card(wait: Duration) -> Vec<Component> {
    let seconds = wait.as_secs().max(1);
    Card::new(Tone::Warning)
        .text(format!("### ⏱️ Slow down a little\nYou're going a bit fast. Try again in **{seconds}s**."))
        .build()
}

pub fn unexpected_card() -> Vec<Component> {
    Card::new(Tone::Danger)
        .text("### 💥 Something went wrong\nThat didn't go through. Please try again in a moment.")
        .buttons([with_emoji(secondary("Open help", ComponentAction::HelpHome.encode()), "🧭")])
        .build()
}
