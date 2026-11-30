use interutils_core::Membership;
use interutils_core::moderation::{Case, CaseCounts, CaseKind};
use twilight_model::channel::message::component::Component;
use twilight_model::guild::Member;
use twilight_model::user::User;

use crate::custom_id::ComponentAction;
use crate::ui::clan_cards::{relative_time, user};
use crate::ui::{Card, Tone, disabled, secondary, truncate, with_emoji};

pub const MODLOGS_PER_PAGE: i64 = 8;
const BAN_GIF: &str = "https://c.tenor.com/uJt7keIIOPkAAAAd/tenor.gif";
const ROLES_SHOWN: usize = 20;
const DISCORD_EPOCH_MS: u64 = 1_420_070_400_000;

fn tone_for(kind: CaseKind) -> Tone {
    match kind {
        CaseKind::Ban => Tone::Danger,
        CaseKind::Mute | CaseKind::Warn => Tone::Warning,
        CaseKind::Unmute | CaseKind::Unban => Tone::Success,
    }
}

fn past_tense(kind: CaseKind) -> &'static str {
    match kind {
        CaseKind::Warn => "warned",
        CaseKind::Mute => "muted",
        CaseKind::Unmute => "unmuted",
        CaseKind::Ban => "banned",
        CaseKind::Unban => "unbanned",
    }
}

fn reason_or_default(reason: &str) -> &str {
    if reason.trim().is_empty() { "No reason given" } else { reason }
}

fn until_line(case: &Case) -> Option<String> {
    case.expires_at.map(|until| format!("⏳ Until <t:{}:f> ({})", until.timestamp(), relative_time(until)))
}

pub fn case_done(case: &Case, delivered: Option<bool>) -> Vec<Component> {
    let mut body = format!("### ✅ Case #{} logged\n{} {} {}.", case.number, case.kind.emoji(), user(case.user_id), past_tense(case.kind));
    match delivered {
        Some(true) => body.push_str("\n-# 📬 They were told by DM."),
        Some(false) => body.push_str("\n-# 📭 Their DMs are closed, so they weren't told."),
        None => {}
    }
    Card::new(Tone::Success).text(body).build()
}

pub fn case_announcement(case: &Case) -> Vec<Component> {
    let mut lines = vec![
        format!("## {} {} {}", case.kind.emoji(), user(case.user_id), past_tense(case.kind)),
        format!("**Reason:** {}", truncate(reason_or_default(&case.reason), 400)),
    ];
    lines.extend(until_line(case));
    let mut card = Card::new(tone_for(case.kind)).text(lines.join("\n"));
    if case.kind == CaseKind::Ban {
        card = card.gif(BAN_GIF, "Banned");
    }
    card.footnote(format!("Case #{} · by {}", case.number, user(case.moderator_id))).build()
}

pub fn case_dm(kind: CaseKind, guild_name: &str, reason: &str, case: Option<&Case>) -> Vec<Component> {
    let mut lines = vec![
        format!("### {} You were {} in **{}**", kind.emoji(), past_tense(kind), truncate(guild_name, 100)),
        format!("**Reason:** {}", truncate(reason_or_default(reason), 400)),
    ];
    lines.extend(case.and_then(until_line));
    Card::new(tone_for(kind)).text(lines.join("\n")).footnote("If you think this was a mistake, reach out to the server's staff.").build()
}

pub fn case_log_entry(case: &Case) -> Vec<Component> {
    let mut lines = vec![
        format!("### {} {} · Case #{}", case.kind.emoji(), case.kind.title(), case.number),
        format!("**User:** {} · `{}`", user(case.user_id), case.user_id),
        format!("**Moderator:** {}", user(case.moderator_id)),
        format!("**Reason:** {}", truncate(reason_or_default(&case.reason), 600)),
    ];
    lines.extend(until_line(case));
    Card::new(tone_for(case.kind)).text(lines.join("\n")).footnote(relative_time(case.created_at)).build()
}

fn counts_line(counts: CaseCounts) -> String {
    format!("⚠️ **{}** warns  ·  🔇 **{}** mutes  ·  🔨 **{}** bans", counts.warns, counts.mutes, counts.bans)
}

fn case_line(case: &Case) -> String {
    format!(
        "{} **#{}** {} · {}\n-# {} · by {}",
        case.kind.emoji(),
        case.number,
        case.kind.title(),
        truncate(reason_or_default(&case.reason), 120),
        relative_time(case.created_at),
        user(case.moderator_id)
    )
}

pub fn modlogs(user_id: u64, cases: &[Case], counts: CaseCounts, page: i64, total: i64) -> Vec<Component> {
    let pages = ((total + MODLOGS_PER_PAGE - 1) / MODLOGS_PER_PAGE).max(1);
    let mut card = Card::new(if counts.total() == 0 { Tone::Success } else { Tone::Info })
        .text(format!("## 📒 Mod logs\n{} · `{user_id}`\n{}", user(user_id), counts_line(counts)))
        .wide_divider();
    if cases.is_empty() {
        card = card.text("✨ A clean record. Nothing logged.");
    } else {
        for case in cases {
            card = card.text(case_line(case));
        }
    }
    if pages > 1 {
        let previous = secondary("Previous", ComponentAction::ModLogs { user: user_id, page: page - 1 }.encode());
        let next = secondary("Next", ComponentAction::ModLogs { user: user_id, page: page + 1 }.encode());
        card = card.space().buttons([
            with_emoji(if page <= 0 { disabled(previous) } else { previous }, "◀️"),
            with_emoji(if page + 1 >= pages { disabled(next) } else { next }, "▶️"),
        ]);
    }
    card.footnote(format!("Page {} of {pages} · {total} cases", page + 1)).build()
}

fn avatar_url(user: &User) -> String {
    match user.avatar {
        Some(hash) => format!("https://cdn.discordapp.com/avatars/{}/{hash}.png?size=256", user.id),
        None => format!("https://cdn.discordapp.com/embed/avatars/{}.png", (user.id.get() >> 22) % 6),
    }
}

pub struct WhoisView<'a> {
    pub user: &'a User,
    pub member: Option<&'a Member>,
    pub roles: &'a [u64],
    pub clan: Option<&'a Membership>,
    pub records: Option<(CaseCounts, Vec<Case>)>,
}

pub fn whois(view: WhoisView<'_>) -> Vec<Component> {
    let user_ref = view.user;
    let display = view
        .member
        .and_then(|member| member.nick.clone())
        .or_else(|| user_ref.global_name.clone())
        .unwrap_or_else(|| user_ref.name.clone());
    let kind = if user_ref.bot { " 🤖" } else { "" };
    let created_secs = ((user_ref.id.get() >> 22) + DISCORD_EPOCH_MS) / 1000;

    let mut about = vec![format!("## {}{kind}\n@{} · `{}`", truncate(&display, 80), user_ref.name, user_ref.id)];
    about.push(format!("📅 **Account made** <t:{created_secs}:D> (<t:{created_secs}:R>)"));
    match view.member {
        Some(member) => {
            if let Some(joined) = member.joined_at {
                about.push(format!("📥 **Joined** <t:{0}:D> (<t:{0}:R>)", joined.as_secs()));
            }
            if let Some(until) = member.communication_disabled_until
                && until.as_secs() > chrono::Utc::now().timestamp()
            {
                about.push(format!("🔇 **Muted until** <t:{}:f>", until.as_secs()));
            }
        }
        None => about.push("-# Not in the server right now.".into()),
    }
    if let Some(membership) = view.clan {
        about.push(format!("🛡️ **Clan** {} · {}", membership.clan.name, membership.rank.title()));
    }

    let mut card = Card::new(Tone::Brand).with_thumbnail(about.join("\n"), &avatar_url(user_ref));

    if view.member.is_some() {
        let shown: Vec<String> = view.roles.iter().take(ROLES_SHOWN).map(|role| format!("<@&{role}>")).collect();
        let more = view.roles.len().saturating_sub(ROLES_SHOWN);
        let mut roles = if shown.is_empty() { "-# No roles".to_owned() } else { shown.join(" ") };
        if more > 0 {
            roles.push_str(&format!(" -# +{more} more"));
        }
        card = card.divider().text(format!("### 🎭 Roles · {}\n{roles}", view.roles.len()));
    }

    if let Some((counts, recent)) = view.records {
        card = card.wide_divider();
        let heading = format!("### 📒 Record\n{}", counts_line(counts));
        if recent.is_empty() {
            card = card.text(format!("{heading}\n-# ✨ Nothing logged."));
        } else {
            let lines: Vec<String> = recent.iter().map(case_line).collect();
            card = card.with_button(
                format!("{heading}\n-# Latest cases"),
                with_emoji(secondary("Full logs", ComponentAction::ModLogs { user: user_ref.id.get(), page: 0 }.encode()), "📒"),
            );
            card = card.text(lines.join("\n"));
        }
        card = card.footnote("Only moderators see the record.");
    }
    card.build()
}
