use anyhow::Result;
use chrono::{Duration, Utc};
use interutils_core::moderation::{Case, CaseKind, NewCase};
use twilight_http::error::ErrorType;
use twilight_http::request::AuditLogReason;
use twilight_interactions::command::{CommandInputData, CommandModel, ResolvedUser};
use twilight_model::channel::message::component::Component;
use twilight_model::guild::{Member, Permissions, Role};
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, UserMarker};
use twilight_model::util::Timestamp;

use crate::commands::definitions::*;
use crate::commands::{Context, MODERATING, help};
use crate::reply::Visibility;
use crate::ui::errors::problem_card;
use crate::ui::moderation_cards::{
    MODLOGS_PER_PAGE, WhoisView, case_announcement, case_dm, case_done, case_log_entry, modlogs, whois,
};

const MAX_MUTE: Duration = Duration::days(28);
const WHOIS_RECENT_CASES: i64 = 3;

pub async fn run(context: &Context<'_>, name: &str, input: CommandInputData<'_>) -> Result<()> {
    macro_rules! parsed {
        ($command:ty) => {
            match <$command>::from_interaction(input) {
                Ok(command) => command,
                Err(error) => {
                    tracing::warn!(command = name, %error, "could not read command options");
                    return context.reply.send_now(help::unknown_command(context.app, name), Visibility::Private).await;
                }
            }
        };
    }
    match name {
        "ban" => ban(context, parsed!(BanCommand)).await,
        "unban" => unban(context, parsed!(UnbanCommand)).await,
        "mute" => mute(context, parsed!(MuteCommand)).await,
        "unmute" => unmute(context, parsed!(UnmuteCommand)).await,
        "warn" => warn(context, parsed!(WarnCommand)).await,
        "modlogs" => show_modlogs(context, parsed!(ModlogsCommand)).await,
        "whois" => show_whois(context, parsed!(WhoisCommand)).await,
        _ => configure(context, parsed!(ModConfigCommand)).await,
    }
}

pub fn is_moderator(permissions: Permissions) -> bool {
    permissions.intersects(Permissions::MODERATE_MEMBERS | Permissions::BAN_MEMBERS | Permissions::ADMINISTRATOR)
}

fn guild_id(context: &Context<'_>) -> Id<GuildMarker> {
    Id::new(context.actor.guild_id)
}

async fn begin(context: &Context<'_>) -> Result<bool> {
    if !context.within_limit("moderate", MODERATING).await? {
        return Ok(false);
    }
    context.reply.think(Visibility::Private).await?;
    Ok(true)
}

async fn refuse(context: &Context<'_>, title: &str, explanation: impl Into<String>) -> Result<()> {
    context.reply.show(problem_card(title, explanation, None)).await
}

fn is_missing(error: &twilight_http::Error) -> bool {
    matches!(error.kind(), ErrorType::Response { status, .. } if status.get() == 404)
}

async fn fetch_member(context: &Context<'_>, user_id: Id<UserMarker>) -> Result<Option<Member>> {
    match context.app.http.guild_member(guild_id(context), user_id).await {
        Ok(response) => Ok(Some(response.model().await?)),
        Err(error) if is_missing(&error) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn top_position(roles: &[Role], held: impl IntoIterator<Item = u64>) -> i64 {
    let held: Vec<u64> = held.into_iter().collect();
    roles.iter().filter(|role| held.contains(&role.id.get())).map(|role| role.position).max().unwrap_or(0)
}

struct Reach {
    guild_name: String,
    member: Option<Member>,
}

async fn check_reach(context: &Context<'_>, target: Id<UserMarker>, must_be_member: bool) -> Result<Result<Reach, String>> {
    if target.get() == context.actor.user_id {
        return Ok(Err("You can't use this on yourself.".into()));
    }
    if target == context.app.bot_user_id {
        return Ok(Err("I can't use this on myself.".into()));
    }
    let http = &context.app.http;
    let guild = http.guild(guild_id(context)).await?.model().await?;
    let member = fetch_member(context, target).await?;
    if must_be_member && member.is_none() {
        return Ok(Err("They aren't in the server.".into()));
    }
    if target == guild.owner_id {
        return Ok(Err("Nobody can moderate the server owner.".into()));
    }
    if let Some(member) = &member {
        let roles = http.roles(guild_id(context)).await?.models().await?;
        let target_top = top_position(&roles, member.roles.iter().map(|role| role.get()));
        let actor_is_owner = context.actor.user_id == guild.owner_id.get();
        if !actor_is_owner && target_top >= top_position(&roles, context.actor.role_ids.iter().copied()) {
            return Ok(Err("Their highest role is the same as or above yours.".into()));
        }
        let me = fetch_member(context, context.app.bot_user_id).await?;
        let my_top = me.map(|me| top_position(&roles, me.roles.iter().map(|role| role.get()))).unwrap_or(0);
        if target_top >= my_top {
            return Ok(Err(
                "My highest role needs to be above theirs. Move my role up in **Server Settings → Roles**.".into()
            ));
        }
    }
    Ok(Ok(Reach { guild_name: guild.name, member }))
}

async fn send_dm(context: &Context<'_>, user: Id<UserMarker>, components: Vec<Component>) -> bool {
    let http = &context.app.http;
    let Ok(response) = http.create_private_channel(user).await else {
        return false;
    };
    let Ok(channel) = response.model().await else {
        return false;
    };
    http.create_message(channel.id)
        .flags(twilight_model::channel::message::MessageFlags::IS_COMPONENTS_V2)
        .components(&components)
        .await
        .is_ok()
}

async fn record(context: &Context<'_>, user: Id<UserMarker>, kind: CaseKind, reason: &str, expires_at: Option<chrono::DateTime<Utc>>) -> Result<Case> {
    Ok(context
        .app
        .moderation
        .record(NewCase {
            guild_id: context.actor.guild_id,
            user_id: user.get(),
            moderator_id: context.actor.user_id,
            kind,
            reason: reason.trim().to_owned(),
            expires_at,
        })
        .await?)
}

async fn announce(context: &Context<'_>, case: &Case, delivered: Option<bool>) -> Result<()> {
    context.reply.show(case_done(case, delivered)).await?;
    context.reply.follow_up(case_announcement(case), Visibility::Public, None).await?;
    post_to_mod_log(context, case).await;
    Ok(())
}

async fn post_to_mod_log(context: &Context<'_>, case: &Case) {
    let channel = match context.app.moderation.log_channel(case.guild_id).await {
        Ok(Some(channel)) => channel,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%error, "could not read the mod log channel");
            return;
        }
    };
    let card = case_log_entry(case);
    let posted = context
        .app
        .http
        .create_message(Id::new(channel))
        .flags(twilight_model::channel::message::MessageFlags::IS_COMPONENTS_V2)
        .components(&card)
        .allowed_mentions(Some(&Default::default()))
        .await;
    if let Err(error) = posted {
        tracing::warn!(channel, %error, "could not post to the mod log channel");
    }
}

fn audit_reason(context: &Context<'_>, reason: &str) -> String {
    crate::ui::truncate(&format!("{} (by {})", reason.trim(), context.actor.user_id), 500)
}

async fn ban(context: &Context<'_>, command: BanCommand) -> Result<()> {
    if !begin(context).await? {
        return Ok(());
    }
    let target = command.user.resolved.id;
    let reach = match check_reach(context, target, false).await? {
        Ok(reach) => reach,
        Err(why) => return refuse(context, "Can't ban them", why).await,
    };
    let delivered = if reach.member.is_some() {
        Some(send_dm(context, target, case_dm_preview(CaseKind::Ban, &reach.guild_name, &command.reason)).await)
    } else {
        None
    };
    let reason = audit_reason(context, &command.reason);
    let seconds = command.delete_messages.map(DeleteMessages::seconds).unwrap_or(0);
    context.app.http.create_ban(guild_id(context), target).delete_message_seconds(seconds).reason(&reason).await?;
    let case = record(context, target, CaseKind::Ban, &command.reason, None).await?;
    announce(context, &case, delivered).await
}

fn case_dm_preview(kind: CaseKind, guild_name: &str, reason: &str) -> Vec<Component> {
    case_dm(kind, guild_name, reason, None)
}

async fn unban(context: &Context<'_>, command: UnbanCommand) -> Result<()> {
    if !begin(context).await? {
        return Ok(());
    }
    let target = command.user.resolved.id;
    if target.get() == context.actor.user_id || target == context.app.bot_user_id {
        return refuse(context, "Can't unban them", "That one isn't banned.").await;
    }
    let reason = audit_reason(context, &command.reason);
    match context.app.http.delete_ban(guild_id(context), target).reason(&reason).await {
        Ok(_) => {}
        Err(error) if is_missing(&error) => {
            return refuse(context, "Not banned", format!("<@{target}> isn't banned here.")).await;
        }
        Err(error) => return Err(error.into()),
    }
    let case = record(context, target, CaseKind::Unban, &command.reason, None).await?;
    announce(context, &case, None).await
}

pub fn parse_duration(raw: &str) -> Option<Duration> {
    let mut total = Duration::zero();
    let mut number = String::new();
    for character in raw.trim().to_lowercase().chars().filter(|character| !character.is_whitespace()) {
        if character.is_ascii_digit() {
            number.push(character);
            continue;
        }
        let amount: i64 = number.parse().ok()?;
        number.clear();
        total += match character {
            's' => Duration::seconds(amount),
            'm' => Duration::minutes(amount),
            'h' => Duration::hours(amount),
            'd' => Duration::days(amount),
            'w' => Duration::weeks(amount),
            _ => return None,
        };
    }
    if !number.is_empty() {
        total += Duration::minutes(number.parse().ok()?);
    }
    (total > Duration::zero()).then_some(total)
}

async fn mute(context: &Context<'_>, command: MuteCommand) -> Result<()> {
    if !begin(context).await? {
        return Ok(());
    }
    let Some(length) = parse_duration(&command.duration) else {
        return refuse(context, "That's not a duration", "Use something like `10m`, `2h`, `1d`, `1w` or `1h30m`.").await;
    };
    if length > MAX_MUTE {
        return refuse(context, "Too long", "Discord allows mutes of up to 28 days.").await;
    }
    let target = command.member.resolved.id;
    let reach = match check_reach(context, target, true).await? {
        Ok(reach) => reach,
        Err(why) => return refuse(context, "Can't mute them", why).await,
    };
    let until = Utc::now() + length;
    let reason = audit_reason(context, &command.reason);
    context
        .app
        .http
        .update_guild_member(guild_id(context), target)
        .communication_disabled_until(Some(Timestamp::from_secs(until.timestamp())?))
        .reason(&reason)
        .await?;
    let case = record(context, target, CaseKind::Mute, &command.reason, Some(until)).await?;
    let delivered = send_dm(context, target, case_dm(CaseKind::Mute, &reach.guild_name, &command.reason, Some(&case))).await;
    announce(context, &case, Some(delivered)).await
}

async fn unmute(context: &Context<'_>, command: UnmuteCommand) -> Result<()> {
    if !begin(context).await? {
        return Ok(());
    }
    let target = command.member.resolved.id;
    let reach = match check_reach(context, target, true).await? {
        Ok(reach) => reach,
        Err(why) => return refuse(context, "Can't unmute them", why).await,
    };
    let still_muted = reach
        .member
        .as_ref()
        .and_then(|member| member.communication_disabled_until)
        .is_some_and(|until| until.as_secs() > Utc::now().timestamp());
    if !still_muted {
        return refuse(context, "Not muted", format!("<@{target}> isn't muted right now.")).await;
    }
    let reason = audit_reason(context, &command.reason);
    context
        .app
        .http
        .update_guild_member(guild_id(context), target)
        .communication_disabled_until(None)
        .reason(&reason)
        .await?;
    let case = record(context, target, CaseKind::Unmute, &command.reason, None).await?;
    announce(context, &case, None).await
}

async fn warn(context: &Context<'_>, command: WarnCommand) -> Result<()> {
    if !begin(context).await? {
        return Ok(());
    }
    let target = command.member.resolved.id;
    if command.member.resolved.bot {
        return refuse(context, "Can't warn them", "Bots don't read warnings.").await;
    }
    let reach = match check_reach(context, target, true).await? {
        Ok(reach) => reach,
        Err(why) => return refuse(context, "Can't warn them", why).await,
    };
    let case = record(context, target, CaseKind::Warn, &command.reason, None).await?;
    let delivered = send_dm(context, target, case_dm(CaseKind::Warn, &reach.guild_name, &command.reason, Some(&case))).await;
    announce(context, &case, Some(delivered)).await
}

pub async fn modlogs_card(context: &Context<'_>, user_id: u64, page: i64) -> Result<Vec<Component>> {
    let moderation = &context.app.moderation;
    let guild = context.actor.guild_id;
    let counts = moderation.counts_for(guild, user_id).await?;
    let (cases, total) = moderation.cases_for(guild, user_id, page, MODLOGS_PER_PAGE).await?;
    Ok(modlogs(user_id, &cases, counts, page, total))
}

async fn show_modlogs(context: &Context<'_>, command: ModlogsCommand) -> Result<()> {
    context.reply.think(Visibility::Private).await?;
    if !is_moderator(context.permissions) {
        return refuse(context, "Moderators only", "Mod logs are only visible to people who can moderate members.").await;
    }
    let card = modlogs_card(context, command.user.resolved.id.get(), 0).await?;
    context.reply.show(card).await
}

async fn show_whois(context: &Context<'_>, command: WhoisCommand) -> Result<()> {
    context.reply.think(Visibility::Private).await?;
    let resolved: ResolvedUser = match command.user {
        Some(user) => user,
        None => match context.interaction.member.as_ref().and_then(|member| member.user.clone()) {
            Some(user) => ResolvedUser { resolved: user, member: None },
            None => return Ok(()),
        },
    };
    let user = resolved.resolved;
    let member = fetch_member(context, user.id).await?;
    let mut roles = Vec::new();
    if let Some(member) = &member {
        let mut known = context.app.http.roles(guild_id(context)).await?.models().await?;
        known.retain(|role| member.roles.contains(&role.id));
        known.sort_by_key(|role| std::cmp::Reverse(role.position));
        roles = known.into_iter().map(|role| role.id.get()).collect();
    }
    let clan = context.app.clans.membership_of(context.actor.guild_id, user.id.get()).await.ok().flatten();
    let records = if is_moderator(context.permissions) {
        let moderation = &context.app.moderation;
        let counts = moderation.counts_for(context.actor.guild_id, user.id.get()).await?;
        let (recent, _) = moderation.cases_for(context.actor.guild_id, user.id.get(), 0, WHOIS_RECENT_CASES).await?;
        Some((counts, recent))
    } else {
        None
    };
    context
        .reply
        .show(whois(WhoisView { user: &user, member: member.as_ref(), roles: &roles, clan: clan.as_ref(), records }))
        .await
}

async fn configure(context: &Context<'_>, command: ModConfigCommand) -> Result<()> {
    context.reply.think(Visibility::Private).await?;
    if !context.permissions.intersects(Permissions::MANAGE_GUILD | Permissions::ADMINISTRATOR) {
        return refuse(context, "Admins only", "Changing moderation settings needs **Manage Server**.").await;
    }
    let ModConfigCommand::Logs(options) = command;
    let channel = options.channel.map(|channel| channel.id.get());
    context.app.moderation.set_log_channel(context.actor.guild_id, channel).await?;
    let body = match channel {
        Some(id) => format!("Every warn, mute and ban will be posted in <#{id}>."),
        None => "Cases will no longer be posted anywhere. They're still kept for /modlogs.".into(),
    };
    context.reply.show(crate::ui::clan_cards::notice(crate::ui::Tone::Success, "🛡️ Mod log updated", body)).await
}
