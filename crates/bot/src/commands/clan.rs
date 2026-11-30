use anyhow::Result;
use base64::Engine;
use interutils_core::roles::{RoleColors, RoleIcon};
use interutils_core::{Clan, ClanError, Membership, ProfileChanges, Rank};
use twilight_interactions::command::ResolvedUser;
use twilight_model::channel::Attachment;
use twilight_model::channel::message::component::Component;
use twilight_model::guild::GuildFeature;

use crate::commands::definitions::*;
use crate::commands::{ASKING_TO_JOIN, Context, EDITING, FOUNDING, INVITING};
use crate::reply::Visibility;
use crate::ui::clan_cards::{
    CLANS_PER_PAGE, ProfileView, clan_list, clan_profile, disband_confirmation, invite_announcement, invites_overview,
    join_request_sent, notice, notice_with_next, requests_review, user,
};
use crate::ui::errors::problem_card;
use crate::ui::{Tone, hex};

const MAX_ICON_BYTES: u64 = 256 * 1024;
const ICON_TYPES: [&str; 3] = ["image/png", "image/jpeg", "image/gif"];

pub async fn run(context: &Context<'_>, command: ClanCommand) -> Result<()> {
    match command {
        ClanCommand::Create(options) => create(context, options).await,
        ClanCommand::Info(options) => info(context, options).await,
        ClanCommand::List(options) => list(context, options).await,
        ClanCommand::Join(options) => join(context, options).await,
        ClanCommand::Invites(options) => invites(context, options).await,
        ClanCommand::Leave(_) => leave(context).await,
        ClanCommand::Invite(options) => invite(context, options).await,
        ClanCommand::Requests(_) => requests(context).await,
        ClanCommand::Kick(options) => kick(context, options.member).await,
        ClanCommand::Promote(options) => promote(context, options.member).await,
        ClanCommand::Demote(options) => demote(context, options.member).await,
        ClanCommand::Transfer(options) => transfer(context, options.member).await,
        ClanCommand::Disband(_) => disband(context).await,
        ClanCommand::Rename(options) => rename(context, options).await,
        ClanCommand::Color(options) => color(context, options).await,
        ClanCommand::Icon(options) => icon(context, options).await,
        ClanCommand::Profile(options) => profile(context, options).await,
    }
}

macro_rules! or_explain {
    ($context:expr, $outcome:expr) => {
        match $outcome {
            Ok(value) => value,
            Err(error) => return $context.fail(error).await,
        }
    };
}

async fn private_turn(context: &Context<'_>, action: &'static str, limit: interutils_core::rate_limit::Limit) -> Result<bool> {
    if !context.within_limit(action, limit).await? {
        return Ok(false);
    }
    context.reply.think(Visibility::Private).await?;
    Ok(true)
}

async fn my_membership(context: &Context<'_>) -> Result<Membership, ClanError> {
    let actor = &context.actor;
    context.app.clans.membership_of(actor.guild_id, actor.user_id).await?.ok_or(ClanError::NotInClan)
}

async fn require_rank(context: &Context<'_>, required: Rank) -> Result<Membership, ClanError> {
    let membership = my_membership(context).await?;
    if membership.rank >= required { Ok(membership) } else { Err(ClanError::NeedsRank { required }) }
}

async fn find_clan(context: &Context<'_>, name: &str) -> Result<Clan, ClanError> {
    context.app.clans.clan_named(context.actor.guild_id, name).await?.ok_or(ClanError::ClanNotFound)
}

pub async fn profile_card(context: &Context<'_>, clan: &Clan) -> Result<Vec<Component>, ClanError> {
    let clans = &context.app.clans;
    let roster = clans.roster(clan.id).await?;
    let settings = clans.settings().for_guild(clan.guild_id).await?;
    let viewer_is_clanless = clans.membership_of(context.actor.guild_id, context.actor.user_id).await?.is_none();
    Ok(clan_profile(ProfileView {
        clan,
        roster: &roster,
        max_members: settings.max_members,
        viewer_can_ask_to_join: viewer_is_clanless,
    }))
}

pub async fn list_card(context: &Context<'_>, page: i64) -> Result<Vec<Component>, ClanError> {
    let (summaries, total) = context.app.clans.clans_page(context.actor.guild_id, page, CLANS_PER_PAGE).await?;
    let last_page = ((total - 1).max(0)) / CLANS_PER_PAGE;
    if page > last_page && total > 0 {
        let (summaries, total) = context.app.clans.clans_page(context.actor.guild_id, last_page, CLANS_PER_PAGE).await?;
        return Ok(clan_list(context.app, &summaries, last_page, total));
    }
    Ok(clan_list(context.app, &summaries, page.max(0), total))
}

pub async fn invites_card(context: &Context<'_>) -> Result<Vec<Component>, ClanError> {
    let actor = &context.actor;
    let clans = &context.app.clans;
    let pending = clans.pending_invites_for(actor.guild_id, actor.user_id).await?;
    let turned_off = clans.invites_turned_off(actor.guild_id, actor.user_id).await?;
    Ok(invites_overview(context.app, &pending, turned_off))
}

pub async fn requests_card(context: &Context<'_>) -> Result<Vec<Component>, ClanError> {
    let membership = require_rank(context, Rank::Manager).await?;
    let pending = context.app.clans.pending_requests_for(membership.clan.id).await?;
    Ok(requests_review(context.app, &membership.clan, &pending))
}

async fn create(context: &Context<'_>, options: ClanCreate) -> Result<()> {
    if !private_turn(context, "found", FOUNDING).await? {
        return Ok(());
    }
    let clan = or_explain!(context, context.app.clans.create_clan(&context.actor, &options.name).await);
    let app = context.app;
    context
        .reply
        .show(notice_with_next(
            Tone::Success,
            &format!("🛡️ {} is born", clan.name),
            format!(
                "You're the leader of **{}** and wear its role <@&{}>.\nInvite people with {}, pick a color with {} \
                 and tell everyone what you're about with {}.",
                clan.name,
                clan.role_id,
                app.mention("clan invite"),
                app.mention("clan color"),
                app.mention("clan profile"),
            ),
            &["clan invite", "clan color", "clan profile", "clan promote"],
        ))
        .await
}

async fn info(context: &Context<'_>, options: ClanInfo) -> Result<()> {
    context.reply.think(Visibility::Public).await?;
    let clans = &context.app.clans;
    let guild_id = context.actor.guild_id;
    let clan = match (options.clan, options.member) {
        (Some(name), _) => or_explain!(context, find_clan(context, &name).await),
        (None, Some(member)) => match or_explain!(context, clans.membership_of(guild_id, member.resolved.id.get()).await) {
            Some(membership) => membership.clan,
            None => {
                return context
                    .reply
                    .show(notice(Tone::Neutral, "No clan", format!("{} isn't in a clan.", user(member.resolved.id.get()))))
                    .await;
            }
        },
        (None, None) => or_explain!(context, my_membership(context).await).clan,
    };
    let card = or_explain!(context, profile_card(context, &clan).await);
    context.reply.show(card).await
}

async fn list(context: &Context<'_>, options: ClanList) -> Result<()> {
    context.reply.think(Visibility::Private).await?;
    let page = options.page.unwrap_or(1) - 1;
    let card = or_explain!(context, list_card(context, page).await);
    context.reply.show(card).await
}

async fn join(context: &Context<'_>, options: ClanJoin) -> Result<()> {
    if !private_turn(context, "ask", ASKING_TO_JOIN).await? {
        return Ok(());
    }
    let clan = or_explain!(context, find_clan(context, &options.clan).await);
    let request = or_explain!(context, context.app.clans.request_to_join(&context.actor, clan.id).await);
    context.reply.show(join_request_sent(&request)).await
}

async fn invites(context: &Context<'_>, options: ClanInvites) -> Result<()> {
    context.reply.think(Visibility::Private).await?;
    if let Some(allow) = options.allow {
        let actor = &context.actor;
        or_explain!(context, context.app.clans.set_invites_turned_off(actor.guild_id, actor.user_id, !allow).await);
    }
    let card = or_explain!(context, invites_card(context).await);
    context.reply.show(card).await
}

async fn leave(context: &Context<'_>) -> Result<()> {
    if !private_turn(context, "edit", EDITING).await? {
        return Ok(());
    }
    let clan = or_explain!(context, context.app.clans.leave_clan(&context.actor).await);
    context
        .reply
        .show(notice_with_next(
            Tone::Neutral,
            "🚪 You left",
            format!("You're no longer in **{}** and its role was removed.", clan.name),
            &["clan list", "clan invites"],
        ))
        .await
}

async fn invite(context: &Context<'_>, options: ClanInvite) -> Result<()> {
    if !private_turn(context, "invite", INVITING).await? {
        return Ok(());
    }
    let target = &options.member.resolved;
    let invite = or_explain!(context, context.app.clans.invite_member(&context.actor, target.id.get(), target.bot).await);
    context
        .reply
        .show(notice(
            Tone::Success,
            "📨 Invite sent",
            format!(
                "{} can accept below. It expires <t:{}:R>. They join only if they click Accept.",
                user(invite.user_id),
                invite.expires_at.timestamp()
            ),
        ))
        .await?;
    context.reply.follow_up(invite_announcement(context.app, &invite), Visibility::Public, Some(target.id)).await
}

async fn requests(context: &Context<'_>) -> Result<()> {
    context.reply.think(Visibility::Private).await?;
    let card = or_explain!(context, requests_card(context).await);
    context.reply.show(card).await
}

async fn kick(context: &Context<'_>, member: ResolvedUser) -> Result<()> {
    if !private_turn(context, "edit", EDITING).await? {
        return Ok(());
    }
    let clan = or_explain!(context, context.app.clans.kick_member(&context.actor, member.resolved.id.get()).await);
    context
        .reply
        .show(notice(
            Tone::Warning,
            "👢 Removed",
            format!("{} is no longer in **{}**.", user(member.resolved.id.get()), clan.name),
        ))
        .await
}

async fn promote(context: &Context<'_>, member: ResolvedUser) -> Result<()> {
    if !private_turn(context, "edit", EDITING).await? {
        return Ok(());
    }
    let rank = or_explain!(context, context.app.clans.promote(&context.actor, member.resolved.id.get()).await);
    context
        .reply
        .show(notice_with_next(
            Tone::Success,
            "⬆️ Promoted",
            format!("{} is now a **{}** and can invite people and review requests.", user(member.resolved.id.get()), rank.title()),
            &["clan demote", "clan invite"],
        ))
        .await
}

async fn demote(context: &Context<'_>, member: ResolvedUser) -> Result<()> {
    if !private_turn(context, "edit", EDITING).await? {
        return Ok(());
    }
    let rank = or_explain!(context, context.app.clans.demote(&context.actor, member.resolved.id.get()).await);
    context
        .reply
        .show(notice(
            Tone::Info,
            "⬇️ Demoted",
            format!("{} is now a **{}**.", user(member.resolved.id.get()), rank.title()),
        ))
        .await
}

async fn transfer(context: &Context<'_>, member: ResolvedUser) -> Result<()> {
    if !private_turn(context, "edit", EDITING).await? {
        return Ok(());
    }
    let clan = or_explain!(context, context.app.clans.transfer_leadership(&context.actor, member.resolved.id.get()).await);
    context
        .reply
        .show(notice(
            Tone::Info,
            "👑 New leader",
            format!("{} now leads **{}**. You stay on as a manager.", user(member.resolved.id.get()), clan.name),
        ))
        .await
}

async fn disband(context: &Context<'_>) -> Result<()> {
    if !private_turn(context, "found", FOUNDING).await? {
        return Ok(());
    }
    let membership = or_explain!(context, require_rank(context, Rank::Leader).await);
    let roster = or_explain!(context, context.app.clans.roster(membership.clan.id).await);
    context.reply.show(disband_confirmation(&membership.clan, roster.len())).await
}

async fn rename(context: &Context<'_>, options: ClanRename) -> Result<()> {
    if !private_turn(context, "edit", EDITING).await? {
        return Ok(());
    }
    let clan = or_explain!(context, context.app.clans.rename(&context.actor, &options.name).await);
    context
        .reply
        .show(notice(Tone::Success, "✏️ Renamed", format!("Your clan and its role are now called **{}**.", clan.name)))
        .await
}

fn parse_hex(raw: &str) -> Option<u32> {
    let digits = raw.trim().trim_start_matches('#');
    if digits.len() != 6 {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

fn wants_reset(raw: &str) -> bool {
    matches!(raw.trim().to_lowercase().as_str(), "none" | "reset" | "default" | "clear")
}

async fn color(context: &Context<'_>, options: ClanColor) -> Result<()> {
    if !private_turn(context, "edit", EDITING).await? {
        return Ok(());
    }
    let colors = if wants_reset(&options.color) {
        RoleColors { primary: None, secondary: None }
    } else {
        let Some(primary) = parse_hex(&options.color) else {
            return context.reply.show(bad_color(&options.color)).await;
        };
        let secondary = match options.gradient.as_deref() {
            None => None,
            Some(raw) => match parse_hex(raw) {
                Some(secondary) => Some(secondary),
                None => return context.reply.show(bad_color(raw)).await,
            },
        };
        RoleColors { primary: Some(primary), secondary }
    };
    if colors.secondary.is_some() && context.server_has(GuildFeature::EnhancedRoleColors) == Some(false) {
        return context
            .reply
            .show(problem_card(
                "Gradients aren't available here",
                "This server can't use gradient role colors yet. Pick a single color instead.",
                Some("clan color"),
            ))
            .await;
    }
    let clan = or_explain!(context, context.app.clans.recolor(&context.actor, colors).await);
    let described = match (clan.primary_color, clan.secondary_color) {
        (Some(primary), Some(secondary)) => format!("a **{}** → **{}** gradient", hex(primary), hex(secondary)),
        (Some(primary), None) => format!("**{}**", hex(primary)),
        _ => "the default color".into(),
    };
    context
        .reply
        .show(crate::ui::Card::new(Tone::Brand).accent(clan.primary_color).title("🎨 New colors").text(format!(
            "<@&{}> now uses {described}.",
            clan.role_id
        )).build())
        .await
}

fn bad_color(raw: &str) -> Vec<Component> {
    problem_card(
        "That's not a color",
        format!("`{}` isn't a hex color. Use six digits like `#7C5CFF`, or `none` to reset.", crate::ui::truncate(raw, 16)),
        Some("clan color"),
    )
}

async fn icon(context: &Context<'_>, options: ClanIcon) -> Result<()> {
    if !private_turn(context, "edit", EDITING).await? {
        return Ok(());
    }
    let choices = usize::from(options.image.is_some()) + usize::from(options.emoji.is_some()) + usize::from(options.remove == Some(true));
    if choices != 1 {
        return context
            .reply
            .show(problem_card(
                "Pick one",
                "Give an **image**, an **emoji**, or set **remove** to true. Just one of them.",
                Some("clan icon"),
            ))
            .await;
    }
    if options.remove != Some(true) && context.server_has(GuildFeature::RoleIcons) == Some(false) {
        return context
            .reply
            .show(problem_card(
                "Role icons are locked",
                "Discord only allows role icons once a server reaches boost level 2.",
                Some("clan icon"),
            ))
            .await;
    }
    let icon = match (options.image, options.emoji) {
        (Some(image), _) => match download_icon(context, &image).await {
            Ok(data_uri) => RoleIcon::Image { data_uri },
            Err(reason) => return context.reply.show(problem_card("That image won't work", reason, Some("clan icon"))).await,
        },
        (None, Some(emoji)) => RoleIcon::Emoji(emoji.trim().to_owned()),
        (None, None) => RoleIcon::Removed,
    };
    let removed = icon == RoleIcon::Removed;
    let clan = or_explain!(context, context.app.clans.change_icon(&context.actor, icon).await);
    let body = if removed {
        format!("<@&{}> no longer has an icon.", clan.role_id)
    } else {
        format!("<@&{}> has a new icon.", clan.role_id)
    };
    context.reply.show(notice(Tone::Success, "🖼️ Icon updated", body)).await
}

async fn download_icon(context: &Context<'_>, image: &Attachment) -> Result<String, String> {
    let content_type = image.content_type.as_deref().unwrap_or_default().split(';').next().unwrap_or_default().trim();
    if !ICON_TYPES.contains(&content_type) {
        return Err("Use a PNG, JPEG or GIF image.".into());
    }
    if image.size > MAX_ICON_BYTES {
        return Err("The image must be under 256 KB.".into());
    }
    let bytes = context
        .app
        .web
        .get(&image.url)
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|_| "I couldn't download that image. Try uploading it again.".to_owned())?
        .bytes()
        .await
        .map_err(|_| "I couldn't download that image. Try uploading it again.".to_owned())?;
    if bytes.len() as u64 > MAX_ICON_BYTES {
        return Err("The image must be under 256 KB.".into());
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(format!("data:{content_type};base64,{encoded}"))
}

async fn profile(context: &Context<'_>, options: ClanProfile) -> Result<()> {
    if !private_turn(context, "edit", EDITING).await? {
        return Ok(());
    }
    if options.description.is_none() && options.recruiting.is_none() {
        let membership = or_explain!(context, my_membership(context).await);
        let card = or_explain!(context, profile_card(context, &membership.clan).await);
        return context.reply.show(card).await;
    }
    let changes = ProfileChanges {
        description: options.description.map(|text| if wants_reset(&text) { None } else { Some(text.trim().to_owned()) }),
        recruiting: options.recruiting,
    };
    let clan = or_explain!(context, context.app.clans.update_profile(&context.actor, changes).await);
    let card = or_explain!(context, profile_card(context, &clan).await);
    context.reply.show(card).await
}
