use interutils_core::audit::{AuditAction, AuditRecord};
use interutils_core::clans::SYSTEM_ACTOR;
use interutils_core::settings::GuildSettings;
use interutils_core::{Clan, ClanMember, ClanSummary, Invite, JoinRequest, Rank};
use twilight_model::channel::message::component::Component;

use crate::commands::catalog;
use crate::custom_id::ComponentAction;
use crate::state::App;
use crate::ui::{Card, Tone, danger, disabled, hex, primary, secondary, success, truncate, with_emoji};

const MEMBERS_SHOWN: usize = 40;
const CLAN_CREATED_GIF: &str = "https://i.pinimg.com/originals/c7/34/23/c73423c66887eaac133f6451853e0672.gif";
const INVITES_SHOWN: usize = 6;
const BLOCKED_WORDS_SHOWN: usize = 30;
pub const CLANS_PER_PAGE: i64 = 6;

pub fn user(user_id: u64) -> String {
    if user_id == SYSTEM_ACTOR { "the bot".into() } else { format!("<@{user_id}>") }
}

pub fn relative_time(moment: chrono::DateTime<chrono::Utc>) -> String {
    format!("<t:{}:R>", moment.timestamp())
}

fn color_description(clan: &Clan) -> String {
    match (clan.primary_color, clan.secondary_color) {
        (Some(primary), Some(secondary)) => format!("{} → {}", hex(primary), hex(secondary)),
        (Some(primary), None) => hex(primary),
        _ => "Default".into(),
    }
}

pub struct ProfileView<'a> {
    pub clan: &'a Clan,
    pub roster: &'a [ClanMember],
    pub max_members: i32,
    pub viewer_can_ask_to_join: bool,
}

pub fn clan_profile(view: ProfileView<'_>) -> Vec<Component> {
    let clan = view.clan;
    let leader = view.roster.iter().find(|member| member.rank == Rank::Leader);
    let managers: Vec<String> =
        view.roster.iter().filter(|member| member.rank == Rank::Manager).map(|member| user(member.user_id)).collect();
    let members: Vec<&ClanMember> = view.roster.iter().filter(|member| member.rank == Rank::Member).collect();

    let mut card = Card::new(Tone::Brand).accent(clan.primary_color).text(format!(
        "# 🛡️ {}\n-# <@&{}>  ·  founded <t:{}:D>",
        clan.name,
        clan.role_id,
        clan.created_at.timestamp()
    ));
    if let Some(description) = &clan.description {
        card = card.text(format!("> {}", description.replace('\n', "\n> ")));
    }
    card = card.wide_divider().text(format!(
        "👑 **Leader**  {}\n👥 **Members**  {} / {}\n📬 **Join requests**  {}\n🎨 **Color**  {}",
        leader.map(|leader| user(leader.user_id)).unwrap_or_else(|| "Nobody yet".into()),
        view.roster.len(),
        view.max_members,
        if clan.recruiting { "🟢 Open" } else { "⚪ Closed" },
        color_description(clan),
    ));

    if !managers.is_empty() || !members.is_empty() {
        card = card.wide_divider();
    }
    if !managers.is_empty() {
        card = card.text(format!("### 🛠️ Managers  ·  {}\n{}", managers.len(), managers.join("  ")));
    }
    if !members.is_empty() {
        let shown: Vec<String> = members.iter().take(MEMBERS_SHOWN).map(|member| user(member.user_id)).collect();
        let hidden = members.len().saturating_sub(MEMBERS_SHOWN);
        let more = if hidden > 0 { format!("\n-# and {hidden} more") } else { String::new() };
        card = card.text(format!("### 👤 Members  ·  {}\n{}{more}", members.len(), shown.join("  ")));
    }

    let mut buttons = Vec::new();
    if view.viewer_can_ask_to_join && clan.recruiting {
        buttons.push(with_emoji(primary("Ask to join", ComponentAction::RequestToJoin(clan.id).encode()), "📨"));
    }
    buttons.push(with_emoji(secondary("All clans", ComponentAction::ClanListPage(0).encode()), "📜"));
    buttons.push(with_emoji(secondary("Help", ComponentAction::HelpCommand("clan info".into()).encode()), "📖"));
    card.space().buttons(buttons).build()
}

pub fn clan_created(app: &App, clan: &Clan) -> Vec<Component> {
    Card::new(Tone::Success)
        .text(format!(
            "## 🛡️ {} is born\nYou're the leader of **{}** and wear its role <@&{}>.",
            clan.name, clan.name, clan.role_id
        ))
        .gif(CLAN_CREATED_GIF, "A celebration for the new clan")
        .wide_divider()
        .text("### ➡️ Next steps")
        .with_button(
            format!("**{}**\n-# Bring your first members in.", app.mention("clan invite")),
            guide_button("clan invite"),
        )
        .with_button(
            format!("**{}**\n-# Pick a color, or a gradient if the server supports it.", app.mention("clan color")),
            guide_button("clan color"),
        )
        .with_button(
            format!("**{}**\n-# Tell everyone what you're about.", app.mention("clan profile")),
            guide_button("clan profile"),
        )
        .build()
}

fn guide_button(path: &str) -> twilight_model::channel::message::component::Button {
    with_emoji(secondary("Guide", ComponentAction::HelpCommand(path.into()).encode()), "📖")
}

pub fn clan_list(app: &App, summaries: &[ClanSummary], page: i64, total: i64) -> Vec<Component> {
    let pages = ((total + CLANS_PER_PAGE - 1) / CLANS_PER_PAGE).max(1);
    let mut card = Card::new(Tone::Brand)
        .title("📜 Clans in this server")
        .footnote(format!("{total} clans · page {} of {pages}", page + 1));

    if summaries.is_empty() {
        card = card.text(format!(
            "There are no clans yet. Be the first with {}!",
            app.mention("clan create")
        ));
    }
    for summary in summaries {
        let leader = summary.leader_id.map(user).unwrap_or_else(|| "no leader".into());
        let status = if summary.clan.recruiting { "🟢 recruiting" } else { "⚪ closed" };
        let mut line = format!(
            "**{}**\n{} members · 👑 {} · {}",
            summary.clan.name, summary.member_count, leader, status
        );
        if let Some(description) = &summary.clan.description {
            line.push_str(&format!("\n-# {}", truncate(description, 90)));
        }
        card = card.with_button(line, secondary("View", ComponentAction::ShowClan(summary.clan.id).encode()));
    }

    let previous = secondary("Previous", ComponentAction::ClanListPage(page - 1).encode());
    let next = secondary("Next", ComponentAction::ClanListPage(page + 1).encode());
    card = card.buttons([
        with_emoji(if page > 0 { previous } else { disabled(previous) }, "◀️"),
        with_emoji(if page + 1 < pages { next } else { disabled(next) }, "▶️"),
    ]);
    card.build()
}

pub fn invite_announcement(app: &App, invite: &Invite) -> Vec<Component> {
    Card::new(Tone::Info)
        .title("📨 Clan invite")
        .text(format!("{}, **{}** wants you to join!", user(invite.user_id), invite.clan_name))
        .footnote(format!("Sent by {} · expires {}", user(invite.invited_by), relative_time(invite.expires_at)))
        .buttons([
            with_emoji(success("Accept", ComponentAction::AcceptInvite(invite.id).encode()), "✅"),
            secondary("Decline", ComponentAction::DeclineInvite(invite.id).encode()),
            secondary("Show clan", ComponentAction::ShowClan(invite.clan_id).encode()),
        ])
        .footnote(format!(
            "Only the invited member can answer. Don't want invites? Use {}.",
            app.mention("clan invites")
        ))
        .build()
}

pub fn invite_closed(invite: &Invite, outcome: &str, tone: Tone) -> Vec<Component> {
    Card::new(tone)
        .title(format!("📨 Invite to {}", invite.clan_name))
        .text(format!("{} {outcome}", user(invite.user_id)))
        .build()
}

pub fn invites_overview(app: &App, invites: &[Invite], invites_turned_off: bool) -> Vec<Component> {
    let mut card = Card::new(Tone::Info).title("📨 Your clan invites");
    if invites.is_empty() {
        card = card.text(format!(
            "No pending invites. Browse clans with {} and ask to join one with {}.",
            app.mention("clan list"),
            app.mention("clan join")
        ));
    }
    for invite in invites.iter().take(INVITES_SHOWN) {
        card = card
            .text(format!(
                "**{}** · from {} · expires {}",
                invite.clan_name,
                user(invite.invited_by),
                relative_time(invite.expires_at)
            ))
            .buttons([
                with_emoji(success("Accept", ComponentAction::AcceptInvite(invite.id).encode()), "✅"),
                secondary("Decline", ComponentAction::DeclineInvite(invite.id).encode()),
                secondary("Show clan", ComponentAction::ShowClan(invite.clan_id).encode()),
            ]);
    }
    if invites.len() > INVITES_SHOWN {
        card = card.footnote(format!("{} more invites are waiting. Answer these to see them.", invites.len() - INVITES_SHOWN));
    }
    card = card.divider();
    let toggle = if invites_turned_off {
        card.text("🔕 Clans **can't** invite you right now.")
            .buttons([with_emoji(secondary("Allow invites", ComponentAction::TurnInvitesOff(false).encode()), "🔔")])
    } else {
        card.text("🔔 Clans **can** invite you.")
            .buttons([with_emoji(secondary("Turn invites off", ComponentAction::TurnInvitesOff(true).encode()), "🔕")])
    };
    toggle.build()
}

pub fn requests_review(app: &App, clan: &Clan, requests: &[JoinRequest]) -> Vec<Component> {
    let mut card = Card::new(Tone::Info).title(format!("📬 Join requests for {}", clan.name));
    if requests.is_empty() {
        let status = if clan.recruiting {
            format!("Nobody is waiting right now. Invite people directly with {}.", app.mention("clan invite"))
        } else {
            format!("Join requests are closed. Open them with {}.", app.mention("clan profile"))
        };
        card = card.text(status);
    }
    for request in requests.iter().take(8) {
        card = card.text(format!("{} · asked {}", user(request.user_id), relative_time(request.created_at))).buttons([
            with_emoji(success("Approve", ComponentAction::ApproveRequest(request.id).encode()), "✅"),
            danger("Deny", ComponentAction::DenyRequest(request.id).encode()),
        ]);
    }
    if requests.len() > 8 {
        card = card.footnote(format!("{} more waiting. Handle these first to see them.", requests.len() - 8));
    }
    card.buttons([with_emoji(secondary("Refresh", ComponentAction::ReviewRequests.encode()), "🔄")]).build()
}

pub fn join_request_sent(request: &JoinRequest) -> Vec<Component> {
    Card::new(Tone::Success)
        .title("📨 Request sent")
        .text(format!(
            "You asked to join **{}**. Its leader or managers will review it. You'll get the clan role \
             once someone approves.",
            request.clan_name
        ))
        .buttons([secondary("Withdraw request", ComponentAction::WithdrawRequest(request.id).encode())])
        .build()
}

pub fn notice(tone: Tone, title: &str, body: impl Into<String>) -> Vec<Component> {
    Card::new(tone).text(format!("### {title}\n{}", body.into())).build()
}

pub fn notice_with_next(app: &App, tone: Tone, title: &str, body: impl Into<String>, next_steps: &[&str]) -> Vec<Component> {
    let mut card = Card::new(tone).text(format!("### {title}\n{}", body.into()));
    let steps: Vec<_> = next_steps.iter().filter_map(|path| catalog::guide(path)).take(3).collect();
    if !steps.is_empty() {
        card = card.divider().text("-# ➡️ What's next");
        for step in steps {
            card = card.with_button(format!("**{}**\n-# {}", app.mention(step.path), step.summary), guide_button(step.path));
        }
    }
    card.build()
}

pub fn disband_confirmation(clan: &Clan, member_count: usize) -> Vec<Component> {
    Card::new(Tone::Danger)
        .title(format!("Disband {}?", clan.name))
        .text(format!(
            "This deletes the clan and its role for all **{member_count}** members. It can't be undone."
        ))
        .buttons([
            danger("Yes, disband it", ComponentAction::ConfirmDisband(clan.id).encode()),
            secondary("Keep my clan", ComponentAction::KeepClan.encode()),
        ])
        .build()
}

pub fn settings_overview(settings: &GuildSettings, headline: Option<&str>) -> Vec<Component> {
    let role = |role_id: Option<u64>| role_id.map(|id| format!("<@&{id}>")).unwrap_or_else(|| "`not set`".into());
    let hours = |minutes: i32| {
        if minutes % 60 == 0 { format!("{}h", minutes / 60) } else { format!("{minutes}m") }
    };
    let words = if settings.blocked_words.is_empty() {
        "-# No extra words. Staff and system words are always blocked.".into()
    } else {
        let shown: Vec<String> =
            settings.blocked_words.iter().take(BLOCKED_WORDS_SHOWN).map(|word| format!("||{word}||")).collect();
        let hidden = settings.blocked_words.len().saturating_sub(BLOCKED_WORDS_SHOWN);
        let more = if hidden > 0 { format!(" and {hidden} more") } else { String::new() };
        format!("{}{more}", shown.join(", "))
    };

    let mut card = Card::new(Tone::Neutral).text("## ⚙️ Clan settings");
    if let Some(headline) = headline {
        card = card.text(format!("-# ✅ {headline}"));
    }
    card = card
        .wide_divider()
        .text(format!(
            "### 🎭 Roles\n**Creator**  {}\n**Staff**  {}\n**Anchor**  {}\n**Log channel**  {}",
            role(settings.creator_role_id),
            role(settings.staff_role_id),
            role(settings.anchor_role_id),
            settings.log_channel_id.map(|id| format!("<#{id}>")).unwrap_or_else(|| "`not set`".into()),
        ))
        .divider()
        .text(format!(
            "### 📏 Limits\n**Members per clan**  {}\n**Managers per clan**  {}\n**Clans in server**  {}\n\
             **Invites per day**  {}",
            settings.max_members, settings.max_managers, settings.max_clans, settings.daily_invite_limit,
        ))
        .divider()
        .text(format!(
            "### ⏳ Timers\n**Invites expire after**  {}\n**Rejoin cooldown**  {}\n**Rename cooldown**  {}",
            hours(settings.invite_ttl_minutes),
            hours(settings.rejoin_cooldown_minutes),
            hours(settings.rename_cooldown_minutes),
        ))
        .divider()
        .text(format!("### 🚫 Blocked words\n{words}"));
    if settings.creator_role_id.is_none() {
        card = card.space().footnote("⚠️ Clan creation stays off until a creator role is chosen with /clanconfig role.");
    }
    card.build()
}

fn describe(action: AuditAction) -> (&'static str, &'static str, Tone) {
    match action {
        AuditAction::ClanCreated => ("🛡️", "Clan created", Tone::Success),
        AuditAction::ClanDisbanded => ("🗑️", "Clan disbanded", Tone::Danger),
        AuditAction::ClanRenamed => ("✏️", "Clan renamed", Tone::Info),
        AuditAction::ColorsChanged => ("🎨", "Colors changed", Tone::Info),
        AuditAction::IconChanged => ("🖼️", "Icon changed", Tone::Info),
        AuditAction::ProfileChanged => ("📝", "Profile edited", Tone::Info),
        AuditAction::InviteSent => ("📨", "Invite sent", Tone::Neutral),
        AuditAction::InviteAccepted => ("✅", "Invite accepted", Tone::Success),
        AuditAction::InviteDeclined => ("✖️", "Invite declined", Tone::Neutral),
        AuditAction::InviteRevoked => ("↩️", "Invite revoked", Tone::Neutral),
        AuditAction::JoinRequested => ("📬", "Join requested", Tone::Neutral),
        AuditAction::JoinApproved => ("✅", "Join request approved", Tone::Success),
        AuditAction::JoinDenied => ("✖️", "Join request denied", Tone::Neutral),
        AuditAction::MemberLeft => ("🚪", "Member left", Tone::Warning),
        AuditAction::MemberKicked => ("👢", "Member kicked", Tone::Warning),
        AuditAction::MemberPromoted => ("⬆️", "Member promoted", Tone::Info),
        AuditAction::MemberDemoted => ("⬇️", "Member demoted", Tone::Info),
        AuditAction::LeadershipTransferred => ("👑", "Leadership transferred", Tone::Info),
        AuditAction::MemberLeftServer => ("🚪", "Member left the server", Tone::Warning),
        AuditAction::RoleRecreated => ("♻️", "Clan role rebuilt", Tone::Warning),
        AuditAction::StaffOverride => ("🛠️", "Staff override", Tone::Danger),
        AuditAction::SettingsChanged => ("⚙️", "Settings changed", Tone::Neutral),
    }
}

fn audit_line(record: &AuditRecord) -> String {
    let event = &record.event;
    let (emoji, label, _) = describe(event.action);
    let mut line = format!("{emoji} **{label}**");
    if !event.clan_name.is_empty() {
        line.push_str(&format!(" · {}", event.clan_name));
    }
    line.push_str(&format!("\nby {}", user(event.actor_id)));
    if let Some(target) = event.target_id {
        line.push_str(&format!(" → {}", user(target)));
    }
    let interesting: Vec<String> = event
        .details
        .as_object()
        .map(|details| {
            details
                .iter()
                .filter(|(key, value)| key.as_str() != "clan_name" && !value.is_null())
                .map(|(key, value)| {
                    let value = value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string());
                    format!("{}: {}", key.replace('_', " "), truncate(&value, 80))
                })
                .collect()
        })
        .unwrap_or_default();
    if !interesting.is_empty() {
        line.push_str(&format!("\n-# {}", interesting.join(" · ")));
    }
    line
}

pub fn audit_entry(record: &AuditRecord) -> Vec<Component> {
    let (_, _, tone) = describe(record.event.action);
    Card::new(tone)
        .text(audit_line(record))
        .footnote(format!("<t:{}:f>", record.created_at.timestamp()))
        .build()
}

pub fn audit_history(records: &[AuditRecord], scope: &str) -> Vec<Component> {
    let mut card = Card::new(Tone::Neutral).title(format!("🗂️ Recent activity · {scope}"));
    if records.is_empty() {
        card = card.text("Nothing has happened yet.");
    }
    for (shown, record) in records.iter().enumerate() {
        let line = format!("{} · {}", audit_line(record), relative_time(record.created_at));
        if !card.has_room_for(&format!("{line}{:80}", "")) {
            card = card.footnote(format!("{} older entries didn't fit.", records.len() - shown));
            break;
        }
        card = card.text(line);
    }
    card.build()
}
