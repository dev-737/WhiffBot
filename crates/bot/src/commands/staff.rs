use anyhow::Result;
use interutils_core::{Clan, ClanError, Departure};

use crate::commands::definitions::*;
use crate::commands::{Context, EDITING};
use crate::reply::Visibility;
use crate::ui::Tone;
use crate::ui::clan_cards::{audit_history, notice, user};

const HISTORY_LENGTH: i64 = 15;

macro_rules! or_explain {
    ($context:expr, $outcome:expr) => {
        match $outcome {
            Ok(value) => value,
            Err(error) => return $context.fail(error).await,
        }
    };
}

pub async fn run(context: &Context<'_>, command: ClanStaffCommand) -> Result<()> {
    if !context.within_limit("staff", EDITING).await? {
        return Ok(());
    }
    context.reply.think(Visibility::Private).await?;
    let settings = or_explain!(context, context.app.clans.settings().for_guild(context.actor.guild_id).await.map_err(ClanError::from));
    if !settings.treats_as_staff(&context.actor) {
        return context.fail(ClanError::StaffOnly).await;
    }
    match command {
        ClanStaffCommand::Disband(options) => disband(context, options).await,
        ClanStaffCommand::Transfer(options) => transfer(context, options).await,
        ClanStaffCommand::Rename(options) => rename(context, options).await,
        ClanStaffCommand::Remove(options) => remove(context, options).await,
        ClanStaffCommand::History(options) => history(context, options).await,
    }
}

async fn find_clan(context: &Context<'_>, name: &str) -> Result<Clan, ClanError> {
    context.app.clans.clan_named(context.actor.guild_id, name).await?.ok_or(ClanError::ClanNotFound)
}

async fn disband(context: &Context<'_>, options: StaffDisband) -> Result<()> {
    let clan = or_explain!(context, find_clan(context, &options.clan).await);
    let clan = or_explain!(context, context.app.clans.staff_disband(&context.actor, clan.id, options.reason.trim()).await);
    context
        .reply
        .show(notice(
            Tone::Warning,
            "🛠️ Clan disbanded",
            format!("**{}** and its role are gone. The reason was saved to the audit log.", clan.name),
        ))
        .await
}

async fn transfer(context: &Context<'_>, options: StaffTransfer) -> Result<()> {
    let clan = or_explain!(context, find_clan(context, &options.clan).await);
    let new_leader = options.member.resolved.id.get();
    let clan = or_explain!(context, context.app.clans.staff_transfer(&context.actor, clan.id, new_leader).await);
    context
        .reply
        .show(notice(Tone::Info, "🛠️ Leadership moved", format!("{} now leads **{}**.", user(new_leader), clan.name)))
        .await
}

async fn rename(context: &Context<'_>, options: StaffRename) -> Result<()> {
    let clan = or_explain!(context, find_clan(context, &options.clan).await);
    let old_name = clan.name.clone();
    let clan = or_explain!(context, context.app.clans.staff_rename(&context.actor, clan.id, &options.name).await);
    context
        .reply
        .show(notice(Tone::Info, "🛠️ Clan renamed", format!("**{old_name}** is now **{}**.", clan.name)))
        .await
}

async fn remove(context: &Context<'_>, options: StaffRemove) -> Result<()> {
    let target = options.member.resolved.id.get();
    let departure = or_explain!(context, context.app.clans.staff_remove_member(&context.actor, target).await);
    let body = match departure {
        Departure::WasNotInClan => format!("{} wasn't in a clan.", user(target)),
        Departure::Removed { clan } => format!("{} was removed from **{}**.", user(target), clan.name),
        Departure::LeadershipPassed { clan, new_leader } => format!(
            "{} was removed from **{}**. Leadership passed to {}.",
            user(target),
            clan.name,
            user(new_leader)
        ),
        Departure::Disbanded { clan } => {
            format!("{} was the last member of **{}**, so the clan was disbanded.", user(target), clan.name)
        }
    };
    context.reply.show(notice(Tone::Warning, "🛠️ Member removed", body)).await
}

async fn history(context: &Context<'_>, options: StaffHistory) -> Result<()> {
    let clan = match options.clan {
        Some(name) => Some(or_explain!(context, find_clan(context, &name).await)),
        None => None,
    };
    let records = or_explain!(
        context,
        context
            .app
            .clans
            .audit()
            .recent(context.actor.guild_id, clan.as_ref().map(|clan| clan.id), HISTORY_LENGTH)
            .await
            .map_err(ClanError::from)
    );
    let scope = clan.map(|clan| clan.name).unwrap_or_else(|| "all clans".into());
    context.reply.show(audit_history(&records, &scope)).await
}
