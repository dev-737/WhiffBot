use anyhow::Result;
use interutils_core::Rank;
use twilight_model::application::command::CommandOptionChoice;
use twilight_model::channel::message::component::{Component, SelectMenu};

use crate::commands::catalog::{self, Audience, Category, Guide, Module};
use crate::commands::definitions::HelpCommand;
use crate::commands::{Context, choice};
use crate::custom_id::ComponentAction;
use crate::reply::Visibility;
use crate::state::App;
use crate::ui::{Card, Tone, menu_option, secondary, select_menu, with_emoji};

const PICKS_SHOWN: usize = 3;

pub async fn run(context: &Context<'_>, command: HelpCommand) -> Result<()> {
    context.reply.think(Visibility::Private).await?;
    let page = match command.command.as_deref().map(str::trim).filter(|wanted| !wanted.is_empty()) {
        Some(wanted) => match catalog::guide(wanted) {
            Some(guide) => command_page(context.app, guide),
            None => unknown_command(context.app, wanted),
        },
        None => home(context.app, Some(standing(context).await)),
    };
    context.reply.show(page).await
}

pub struct Standing {
    rank: Option<Rank>,
    clan_name: Option<String>,
}

pub async fn standing(context: &Context<'_>) -> Standing {
    let actor = &context.actor;
    let membership = context.app.clans.membership_of(actor.guild_id, actor.user_id).await.ok().flatten();
    Standing {
        rank: membership.as_ref().map(|membership| membership.rank),
        clan_name: membership.map(|membership| membership.clan.name),
    }
}

impl Standing {
    fn describe(&self) -> String {
        match (self.rank, &self.clan_name) {
            (Some(Rank::Leader), Some(name)) => format!("👑 You lead **{name}**."),
            (Some(Rank::Manager), Some(name)) => format!("🛠️ You're a manager in **{name}**."),
            (Some(_), Some(name)) => format!("🛡️ You're a member of **{name}**."),
            _ => "🔎 You're not in a clan yet.".into(),
        }
    }

    fn picks(&self) -> &'static [&'static str] {
        match self.rank {
            Some(Rank::Leader) => &["clan invite", "clan color", "clan promote"],
            Some(Rank::Manager) => &["clan invite", "clan requests", "clan info"],
            Some(Rank::Member) => &["clan info", "clan list", "clan leave"],
            None => &["clan list", "clan join", "clan create"],
        }
    }
}

fn audience_line(audience: Audience) -> String {
    match audience {
        Audience::Everyone => "🌐 Anyone".into(),
        audience => format!("🔑 {}", audience.label()),
    }
}

fn guide_button(guide: &Guide) -> twilight_model::channel::message::component::Button {
    with_emoji(secondary("Guide", ComponentAction::HelpCommand(guide.path.into()).encode()), "📖")
}

fn guide_row(app: &App, guide: &Guide) -> String {
    format!("**{}**\n-# {}", app.mention(guide.path), guide.summary)
}

fn topic_menu(current: Option<Category>) -> SelectMenu {
    let options = Category::ALL
        .into_iter()
        .map(|category| {
            let description = format!("{} · {}", category.module().title(), category.blurb());
            menu_option(category.title(), category.key(), &description, category.emoji(), Some(category) == current)
        })
        .collect();
    select_menu(ComponentAction::HelpCategory(String::new()).encode(), "Jump to a topic…", options)
}

fn breadcrumb(trail: &[(&str, &str)]) -> String {
    let mut parts = vec!["🧭 Help".to_owned()];
    parts.extend(trail.iter().map(|(emoji, title)| format!("{emoji} {title}")));
    format!("-# {}", parts.join("  ›  "))
}

pub fn home(app: &App, standing: Option<Standing>) -> Vec<Component> {
    let mut card = Card::new(Tone::Brand)
        .with_thumbnail(
            format!(
                "# {}\nYour server's in-house bot.\n-# Pick a module below, or jump straight to a command with {}.",
                app.bot_name,
                app.mention("help")
            ),
            &app.bot_avatar_url,
        )
        .wide_divider();

    if let Some(standing) = standing {
        card = card.text(format!("### ✨ Picked for you\n-# {}", standing.describe()));
        for guide in standing.picks().iter().filter_map(|path| catalog::guide(path)).take(PICKS_SHOWN) {
            card = card.with_button(guide_row(app, guide), guide_button(guide));
        }
        card = card.wide_divider();
    }

    card = card.text("### 🧩 Modules");
    for module in Module::ALL {
        let commands: usize = module.categories().map(Category::guide_count).sum();
        card = card.with_button(
            format!("{} **{}**  ·  {commands} commands\n-# {}", module.emoji(), module.title(), module.tagline()),
            with_emoji(secondary("Open", ComponentAction::HelpModule(module.key().into()).encode()), module.emoji()),
        );
    }

    card.space()
        .menu(topic_menu(None))
        .footnote(format!("Tip: mention me with a command name, like `@{} clan invite`.", app.bot_name))
        .build()
}

fn module_intro(module: Module) -> &'static str {
    match module {
        Module::General => "The basics that work everywhere in the server.",
        Module::Moderation => {
            "Every warn, mute and ban becomes a numbered case, so nothing gets lost.\n\n\
             ⚠️ **Warn** a formal heads-up\n\
             🔇 **Mute** a timeout of up to 28 days\n\
             🔨 **Ban** removal from the server\n\
             -# People are told by DM when their DMs are open."
        }
        Module::Clans => {
            "Clans are groups with a role of their own, kept in sync by the bot.\n\n\
             👑 **Leader** runs the clan, one per clan\n\
             🛠️ **Managers** invite people and review join requests\n\
             👤 **Members** everyone else\n\
             -# Nobody is added to a clan without saying yes, by accepting an invite or having a request approved."
        }
    }
}

pub fn module_page(module: Module) -> Vec<Component> {
    let mut card = Card::new(Tone::Brand)
        .text(format!("{}\n## {} {}\n{}", breadcrumb(&[]), module.emoji(), module.title(), module_intro(module)))
        .wide_divider()
        .text("### 📚 Topics");
    for category in module.categories() {
        card = card.with_button(
            format!("{} **{}**  ·  {} commands\n-# {}", category.emoji(), category.title(), category.guide_count(), category.blurb()),
            secondary("Open", ComponentAction::HelpCategory(category.key().into()).encode()),
        );
    }
    card.space()
        .menu(topic_menu(None))
        .buttons([with_emoji(secondary("Home", ComponentAction::HelpHome.encode()), "🧭")])
        .build()
}

pub fn category_page(app: &App, category: Category) -> Vec<Component> {
    let module = category.module();
    let mut card = Card::new(Tone::Brand)
        .text(format!(
            "{}\n## {} {}\n-# {}",
            breadcrumb(&[(module.emoji(), module.title())]),
            category.emoji(),
            category.title(),
            category.blurb()
        ))
        .wide_divider();
    for guide in catalog::guides_in(category) {
        card = card.with_button(
            format!("**{}**\n{}\n-# {}", app.mention(guide.path), guide.summary, audience_line(guide.audience)),
            guide_button(guide),
        );
    }
    card.space()
        .menu(topic_menu(Some(category)))
        .buttons([
            with_emoji(secondary(module.title(), ComponentAction::HelpModule(module.key().into()).encode()), module.emoji()),
            with_emoji(secondary("Home", ComponentAction::HelpHome.encode()), "🧭"),
        ])
        .build()
}

pub fn command_page(app: &App, guide: &Guide) -> Vec<Component> {
    let category = guide.category;
    let module = category.module();
    let mut card = Card::new(Tone::Info)
        .text(format!(
            "{}\n## {}\n{}",
            breadcrumb(&[(module.emoji(), module.title()), (category.emoji(), category.title())]),
            app.mention(guide.path),
            guide.summary
        ))
        .divider()
        .text(guide.explanation)
        .text(format!(
            "### ⌨️ Example\n```\n{}\n```\n### 🔑 Who can use it\n{}",
            guide.usage,
            guide.audience.label()
        ));

    let related: Vec<&Guide> = guide.related.iter().filter_map(|path| catalog::guide(path)).collect();
    if !related.is_empty() {
        card = card.wide_divider().text("### ➡️ Next steps");
        for next in related {
            card = card.with_button(guide_row(app, next), guide_button(next));
        }
    }

    card.space()
        .buttons([
            with_emoji(secondary(category.title(), ComponentAction::HelpCategory(category.key().into()).encode()), "◀️"),
            with_emoji(secondary(module.title(), ComponentAction::HelpModule(module.key().into()).encode()), module.emoji()),
            with_emoji(secondary("Home", ComponentAction::HelpHome.encode()), "🧭"),
        ])
        .build()
}

pub fn unknown_command(app: &App, typed: &str) -> Vec<Component> {
    let typed = catalog::tidy_query(typed);
    let guesses = catalog::closest(&typed, 3);
    let mut card = Card::new(Tone::Warning);
    card = if typed.is_empty() {
        card.text("## 👋 Need a hand?\n-# Open the guide to see everything I can do.")
    } else if guesses.is_empty() {
        card.text(format!("## 🤔 There's no `/{typed}`\n-# Open the guide to see everything I can do."))
    } else {
        card.text(format!("## 🤔 There's no `/{typed}`\n-# Did you mean one of these?"))
    };
    if !guesses.is_empty() {
        card = card.divider();
        for guess in guesses {
            card = card.with_button(guide_row(app, guess), guide_button(guess));
        }
    }
    card.space().buttons([with_emoji(secondary("Open the guide", ComponentAction::HelpHome.encode()), "🧭")]).build()
}

pub fn suggestions(typed: &str) -> Vec<CommandOptionChoice> {
    let query = catalog::tidy_query(typed);
    let mut picks: Vec<&Guide> = catalog::GUIDES.iter().filter(|guide| guide.path.contains(&query)).collect();
    if picks.is_empty() {
        picks = catalog::closest(&query, 25);
    }
    picks.into_iter().take(25).map(|guide| choice(&format!("/{} · {}", guide.path, guide.summary), guide.path)).collect()
}
