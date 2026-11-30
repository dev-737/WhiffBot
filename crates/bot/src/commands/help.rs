use anyhow::Result;
use interutils_core::Rank;
use twilight_model::application::command::CommandOptionChoice;
use twilight_model::channel::message::component::Component;

use crate::commands::catalog::{self, Audience, Category, Guide};
use crate::commands::definitions::HelpCommand;
use crate::commands::{Context, choice};
use crate::custom_id::ComponentAction;
use crate::reply::Visibility;
use crate::state::App;
use crate::ui::{Card, Tone, menu_option, secondary, select_menu, with_emoji};

pub async fn run(context: &Context<'_>, command: HelpCommand) -> Result<()> {
    context.reply.think(Visibility::Private).await?;
    let page = match command.command.as_deref().map(str::trim).filter(|wanted| !wanted.is_empty()) {
        Some(wanted) => match catalog::guide(wanted) {
            Some(guide) => command_page(context.app, guide),
            None => unknown_command(context.app, wanted),
        },
        None => home(context).await,
    };
    context.reply.show(page).await
}

struct Standing {
    rank: Option<Rank>,
    clan_name: Option<String>,
    is_staff: bool,
    is_admin: bool,
}

async fn standing(context: &Context<'_>) -> Standing {
    let actor = &context.actor;
    let membership = context.app.clans.membership_of(actor.guild_id, actor.user_id).await.ok().flatten();
    let is_staff = match context.app.clans.settings().for_guild(actor.guild_id).await {
        Ok(settings) => settings.treats_as_staff(actor),
        Err(_) => actor.can_manage_server,
    };
    Standing {
        rank: membership.as_ref().map(|membership| membership.rank),
        clan_name: membership.map(|membership| membership.clan.name),
        is_staff,
        is_admin: actor.can_manage_server,
    }
}

fn suggested_for(standing: &Standing) -> (String, &'static [&'static str]) {
    match (standing.rank, &standing.clan_name) {
        (Some(Rank::Leader), Some(name)) => (
            format!("You lead **{name}**. Grow it, give it a look, and share the work with managers."),
            &["clan invite", "clan requests", "clan color", "clan promote"],
        ),
        (Some(Rank::Manager), Some(name)) => (
            format!("You're a manager of **{name}**. You can bring new people in and keep the roster tidy."),
            &["clan invite", "clan requests", "clan kick", "clan info"],
        ),
        (Some(_), Some(name)) => (
            format!("You're a member of **{name}**."),
            &["clan info", "clan list", "clan leave"],
        ),
        _ => (
            "You're not in a clan yet. Look around, ask to join one, or start your own.".into(),
            &["clan list", "clan join", "clan invites", "clan create"],
        ),
    }
}

fn visible_categories(standing: &Standing) -> impl Iterator<Item = Category> + '_ {
    Category::ALL.into_iter().filter(|category| match category {
        Category::Staff => standing.is_staff,
        Category::Setup => standing.is_admin,
        _ => true,
    })
}

fn category_menu(categories: impl Iterator<Item = Category>, current: Option<Category>) -> twilight_model::channel::message::component::SelectMenu {
    let options = categories
        .map(|category| {
            menu_option(category.title(), category.key(), category.blurb(), category.emoji(), Some(category) == current)
        })
        .collect();
    select_menu(ComponentAction::HelpCategory(String::new()).encode(), "Browse a topic…", options)
}

pub async fn home(context: &Context<'_>) -> Vec<Component> {
    let standing = standing(context).await;
    let (situation, suggestions) = suggested_for(&standing);
    let app = context.app;

    let mut card = Card::new(Tone::Brand)
        .title("🧭 Clan guide")
        .text(
            "Clans are groups with their own role. A **leader** runs each clan, **managers** help recruit, \
             and everyone else is a **member**. Nobody can be added to a clan without saying yes.",
        )
        .divider()
        .heading("For you")
        .text(situation);
    for path in suggestions {
        if let Some(guide) = catalog::guide(path) {
            card = card.with_button(
                format!("{} · {}", app.mention(guide.path), guide.summary),
                secondary("Explain", ComponentAction::HelpCommand(guide.path.into()).encode()),
            );
        }
    }
    card.divider()
        .heading("Topics")
        .text(
            visible_categories(&standing)
                .map(|category| format!("{} **{}** · {}", category.emoji(), category.title(), category.blurb()))
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .menu(category_menu(visible_categories(&standing), None))
        .footnote("Tip: /help command:<name> jumps straight to a command.")
        .build()
}

pub fn category_page(app: &App, category: Category) -> Vec<Component> {
    let mut card = Card::new(Tone::Brand)
        .title(format!("{} {}", category.emoji(), category.title()))
        .text(category.blurb())
        .divider();
    for guide in catalog::guides_in(category) {
        card = card.with_button(
            format!("{}\n-# {} · {}", app.mention(guide.path), guide.summary, guide.audience.label()),
            secondary("Explain", ComponentAction::HelpCommand(guide.path.into()).encode()),
        );
    }
    card.menu(category_menu(Category::ALL.into_iter(), Some(category)))
        .buttons([with_emoji(secondary("Guide home", ComponentAction::HelpHome.encode()), "🧭")])
        .build()
}

pub fn command_page(app: &App, guide: &Guide) -> Vec<Component> {
    let who = match guide.audience {
        Audience::Everyone => "Anyone in the server can use this.".to_owned(),
        audience => format!("Only for **{}**.", audience.label().to_lowercase()),
    };
    let mut card = Card::new(Tone::Info)
        .title(format!("/{}", guide.path))
        .text(format!("**{}**\n{}", guide.summary, guide.explanation))
        .divider()
        .text(format!("👤 {who}\n⌨️ `{}`\n▶️ Run it: {}", guide.usage, app.mention(guide.path)));

    let related: Vec<&Guide> = guide.related.iter().filter_map(|path| catalog::guide(path)).collect();
    if !related.is_empty() {
        card = card.divider().heading("Next steps").text(
            related.iter().map(|next| format!("{} · {}", app.mention(next.path), next.summary)).collect::<Vec<_>>().join("\n"),
        );
    }

    let mut buttons: Vec<_> = related
        .iter()
        .take(3)
        .map(|next| secondary(format!("/{}", next.path), ComponentAction::HelpCommand(next.path.into()).encode()))
        .collect();
    buttons.push(with_emoji(
        secondary(guide.category.title(), ComponentAction::HelpCategory(guide.category.key().into()).encode()),
        guide.category.emoji(),
    ));
    buttons.push(with_emoji(secondary("Guide home", ComponentAction::HelpHome.encode()), "🧭"));
    card.buttons(buttons).build()
}

pub fn unknown_command(app: &App, typed: &str) -> Vec<Component> {
    let typed = catalog::tidy_query(typed);
    let guesses = catalog::closest(&typed, 3);
    let mut card = Card::new(Tone::Warning).title("🤔 I don't know that one");
    card = if typed.is_empty() {
        card.text("That command didn't come through. Here's where to start.")
    } else {
        card.text(format!("There's no `/{typed}` command."))
    };
    if !guesses.is_empty() {
        card = card.heading("Did you mean").text(
            guesses.iter().map(|guess| format!("{} · {}", app.mention(guess.path), guess.summary)).collect::<Vec<_>>().join("\n"),
        );
    }
    let mut buttons: Vec<_> = guesses
        .iter()
        .map(|guess| secondary(format!("/{}", guess.path), ComponentAction::HelpCommand(guess.path.into()).encode()))
        .collect();
    buttons.push(with_emoji(secondary("Open the guide", ComponentAction::HelpHome.encode()), "🧭"));
    card.buttons(buttons).build()
}

pub fn suggestions(typed: &str) -> Vec<CommandOptionChoice> {
    let query = catalog::tidy_query(typed);
    let mut picks: Vec<&Guide> = catalog::GUIDES.iter().filter(|guide| guide.path.contains(&query)).collect();
    if picks.is_empty() {
        picks = catalog::closest(&query, 25);
    }
    picks.into_iter().take(25).map(|guide| choice(&format!("/{} · {}", guide.path, guide.summary), guide.path)).collect()
}
