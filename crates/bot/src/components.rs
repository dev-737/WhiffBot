use anyhow::Result;
use interutils_core::ClanError;
use twilight_model::application::interaction::Interaction;
use twilight_model::application::interaction::message_component::MessageComponentInteractionData;
use twilight_model::channel::message::MessageFlags;
use twilight_model::channel::message::component::Component;
use twilight_model::id::Id;

use crate::commands::catalog::{self, Category, Module};
use crate::commands::moderation;
use crate::commands::clan::{invites_card, list_card, profile_card, requests_card};
use crate::commands::{ASKING_TO_JOIN, CLICKING, Context, EDITING, help};
use crate::custom_id::ComponentAction;
use crate::reply::Visibility;
use crate::state::App;
use crate::ui::Tone;
use crate::ui::clan_cards::{invite_closed, join_request_sent, notice, notice_with_next, user};
use crate::ui::errors::{clan_error_card, problem_card};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Surface {
    SameMessage,
    NewPrivateMessage,
}

struct Click<'a> {
    context: Context<'a>,
    surface: Surface,
}

impl Click<'_> {
    async fn begin(&self) -> Result<()> {
        match self.surface {
            Surface::SameMessage => self.context.reply.think_about_update().await,
            Surface::NewPrivateMessage => self.context.reply.think(Visibility::Private).await,
        }
    }

    async fn show(&self, components: Vec<Component>) -> Result<()> {
        self.context.reply.show(components).await
    }

    async fn explain(&self, components: Vec<Component>) -> Result<()> {
        match self.surface {
            Surface::SameMessage => self.context.reply.follow_up(components, Visibility::Private, None).await,
            Surface::NewPrivateMessage => self.context.reply.show(components).await,
        }
    }

    async fn fail(&self, error: ClanError) -> Result<()> {
        self.explain(clan_error_card(self.context.app, &error)).await
    }
}

macro_rules! or_explain {
    ($click:expr, $outcome:expr) => {
        match $outcome {
            Ok(value) => value,
            Err(error) => return $click.fail(error).await,
        }
    };
}

fn lives_on_private_message(interaction: &Interaction) -> bool {
    interaction
        .message
        .as_ref()
        .and_then(|message| message.flags)
        .is_some_and(|flags| flags.contains(MessageFlags::EPHEMERAL))
}

pub async fn run(app: &App, interaction: &Interaction, data: &MessageComponentInteractionData) -> Result<()> {
    let Some(context) = Context::new(app, interaction) else {
        return Ok(());
    };
    if !context.within_limit("click", CLICKING).await? {
        return Ok(());
    }
    let Some(action) = ComponentAction::parse(&data.custom_id) else {
        tracing::debug!(custom_id = data.custom_id, "unknown component");
        return context
            .reply
            .send_now(
                problem_card("This button is out of date", "Run the command again to get a fresh message.", None),
                Visibility::Private,
            )
            .await;
    };

    let navigation = if lives_on_private_message(interaction) { Surface::SameMessage } else { Surface::NewPrivateMessage };
    let in_place = Surface::SameMessage;

    match action {
        ComponentAction::HelpHome => {
            let click = Click { context, surface: navigation };
            click.begin().await?;
            let page = help::home(app, Some(help::standing(&click.context).await));
            click.show(page).await
        }
        ComponentAction::HelpModule(key) => {
            let click = Click { context, surface: navigation };
            click.begin().await?;
            let page = match Module::from_key(&key) {
                Some(module) => help::module_page(module),
                None => help::unknown_command(app, &key),
            };
            click.show(page).await
        }
        ComponentAction::HelpCategory(key) => {
            let click = Click { context, surface: navigation };
            click.begin().await?;
            let chosen = if key.is_empty() { data.values.first().cloned().unwrap_or_default() } else { key };
            let page = match Category::from_key(&chosen) {
                Some(category) => help::category_page(app, category),
                None => help::unknown_command(app, &chosen),
            };
            click.show(page).await
        }
        ComponentAction::HelpCommand(path) => {
            let click = Click { context, surface: navigation };
            click.begin().await?;
            let page = match catalog::guide(&path) {
                Some(guide) => help::command_page(app, guide),
                None => help::unknown_command(app, &path),
            };
            click.show(page).await
        }
        ComponentAction::ShowClan(clan_id) => {
            let click = Click { context, surface: navigation };
            click.begin().await?;
            let clan = or_explain!(click, app.clans.clan(clan_id).await);
            let card = or_explain!(click, profile_card(&click.context, &clan).await);
            click.show(card).await
        }
        ComponentAction::ClanListPage(page) => {
            let click = Click { context, surface: navigation };
            click.begin().await?;
            let card = or_explain!(click, list_card(&click.context, page).await);
            click.show(card).await
        }
        ComponentAction::ReviewRequests => {
            let click = Click { context, surface: navigation };
            click.begin().await?;
            let card = or_explain!(click, requests_card(&click.context).await);
            click.show(card).await
        }
        ComponentAction::TurnInvitesOff(turned_off) => {
            let click = Click { context, surface: navigation };
            click.begin().await?;
            let actor = &click.context.actor;
            or_explain!(click, app.clans.set_invites_turned_off(actor.guild_id, actor.user_id, turned_off).await);
            let card = or_explain!(click, invites_card(&click.context).await);
            click.show(card).await
        }
        ComponentAction::AcceptInvite(invite_id) => {
            let click = Click { context, surface: in_place };
            click.begin().await?;
            let membership = or_explain!(click, app.clans.accept_invite(&click.context.actor, invite_id).await);
            let welcome = notice_with_next(
                app,
                Tone::Success,
                "🎉 Welcome aboard",
                format!("{} joined **{}**.", user(click.context.actor.user_id), membership.clan.name),
                &["clan info", "help"],
            );
            if lives_on_private_message(click.context.interaction) {
                let card = or_explain!(click, invites_card(&click.context).await);
                click.show(card).await?;
                click.context.reply.follow_up(welcome, Visibility::Private, None).await
            } else {
                click.show(welcome).await
            }
        }
        ComponentAction::DeclineInvite(invite_id) => {
            let click = Click { context, surface: in_place };
            click.begin().await?;
            let invite = or_explain!(click, app.clans.decline_invite(&click.context.actor, invite_id).await);
            if lives_on_private_message(click.context.interaction) {
                let card = or_explain!(click, invites_card(&click.context).await);
                click.show(card).await
            } else {
                click.show(invite_closed(&invite, "said no thanks.", Tone::Neutral)).await
            }
        }
        ComponentAction::ApproveRequest(request_id) => {
            let click = Click { context, surface: in_place };
            if !click.context.within_limit("edit", EDITING).await? {
                return Ok(());
            }
            click.begin().await?;
            let request = or_explain!(click, app.clans.approve_request(&click.context.actor, request_id).await);
            let card = or_explain!(click, requests_card(&click.context).await);
            click.show(card).await?;
            let welcome = notice(
                Tone::Success,
                "🎉 New member",
                format!("{} was let into **{}**.", user(request.user_id), request.clan_name),
            );
            click.context.reply.follow_up(welcome, Visibility::Public, Some(Id::new(request.user_id))).await
        }
        ComponentAction::DenyRequest(request_id) => {
            let click = Click { context, surface: in_place };
            click.begin().await?;
            or_explain!(click, app.clans.deny_request(&click.context.actor, request_id).await);
            let card = or_explain!(click, requests_card(&click.context).await);
            click.show(card).await
        }
        ComponentAction::WithdrawRequest(request_id) => {
            let click = Click { context, surface: in_place };
            click.begin().await?;
            let request = or_explain!(click, app.clans.withdraw_request(&click.context.actor, request_id).await);
            click
                .show(notice(Tone::Neutral, "Request withdrawn", format!("You no longer ask to join **{}**.", request.clan_name)))
                .await
        }
        ComponentAction::RequestToJoin(clan_id) => {
            let click = Click { context, surface: Surface::NewPrivateMessage };
            if !click.context.within_limit("ask", ASKING_TO_JOIN).await? {
                return Ok(());
            }
            click.begin().await?;
            let request = or_explain!(click, app.clans.request_to_join(&click.context.actor, clan_id).await);
            click.show(join_request_sent(&request)).await
        }
        ComponentAction::ConfirmDisband(clan_id) => {
            let click = Click { context, surface: in_place };
            click.begin().await?;
            let actor = &click.context.actor;
            let still_theirs = or_explain!(click, app.clans.membership_of(actor.guild_id, actor.user_id).await)
                .is_some_and(|membership| membership.clan.id == clan_id);
            if !still_theirs {
                return click.fail(ClanError::ClanNotFound).await;
            }
            let clan = or_explain!(click, app.clans.disband(actor).await);
            click
                .show(notice_with_next(
                    app,
                    Tone::Neutral,
                    "🗑️ Clan disbanded",
                    format!("**{}** and its role are gone.", clan.name),
                    &["clan create", "clan list"],
                ))
                .await
        }
        ComponentAction::KeepClan => {
            let click = Click { context, surface: in_place };
            click.begin().await?;
            click.show(notice(Tone::Success, "Nothing changed", "Your clan is safe.")).await
        }
        ComponentAction::ModLogs { user, page } => {
            let click = Click { context, surface: navigation };
            click.begin().await?;
            if !moderation::is_moderator(click.context.permissions) {
                return click
                    .explain(problem_card("Moderators only", "Mod logs are only visible to people who can moderate members.", None))
                    .await;
            }
            let card = moderation::modlogs_card(&click.context, user, page).await?;
            click.show(card).await
        }
    }
}
