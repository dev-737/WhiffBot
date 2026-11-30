use anyhow::Result;
use twilight_model::application::command::CommandOptionChoice;
use twilight_model::application::interaction::Interaction;
use twilight_model::channel::message::component::Component;
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::http::interaction::{InteractionResponse, InteractionResponseData, InteractionResponseType};
use twilight_model::id::Id;
use twilight_model::id::marker::UserMarker;

use crate::state::App;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Private,
    Public,
}

impl Visibility {
    fn flags(self) -> MessageFlags {
        match self {
            Visibility::Private => MessageFlags::IS_COMPONENTS_V2 | MessageFlags::EPHEMERAL,
            Visibility::Public => MessageFlags::IS_COMPONENTS_V2,
        }
    }
}

pub struct Reply<'a> {
    app: &'a App,
    interaction: &'a Interaction,
}

impl<'a> Reply<'a> {
    pub fn to(app: &'a App, interaction: &'a Interaction) -> Self {
        Reply { app, interaction }
    }

    async fn respond(&self, kind: InteractionResponseType, data: Option<InteractionResponseData>) -> Result<()> {
        self.app
            .http
            .interaction(self.app.application_id)
            .create_response(self.interaction.id, &self.interaction.token, &InteractionResponse { kind, data })
            .await?;
        Ok(())
    }

    pub async fn think(&self, visibility: Visibility) -> Result<()> {
        let flags = match visibility {
            Visibility::Private => MessageFlags::EPHEMERAL,
            Visibility::Public => MessageFlags::empty(),
        };
        self.respond(
            InteractionResponseType::DeferredChannelMessageWithSource,
            Some(InteractionResponseData { flags: Some(flags), ..Default::default() }),
        )
        .await
    }

    pub async fn think_about_update(&self) -> Result<()> {
        self.respond(InteractionResponseType::DeferredUpdateMessage, None).await
    }

    pub async fn show(&self, components: Vec<Component>) -> Result<()> {
        self.app
            .http
            .interaction(self.app.application_id)
            .update_response(&self.interaction.token)
            .flags(MessageFlags::IS_COMPONENTS_V2)
            .allowed_mentions(Some(&AllowedMentions::default()))
            .components(Some(&components))
            .await?;
        Ok(())
    }

    pub async fn follow_up(
        &self,
        components: Vec<Component>,
        visibility: Visibility,
        ping: Option<Id<UserMarker>>,
    ) -> Result<()> {
        let allowed_mentions = AllowedMentions { users: ping.into_iter().collect(), ..Default::default() };
        self.app
            .http
            .interaction(self.app.application_id)
            .create_followup(&self.interaction.token)
            .flags(visibility.flags())
            .allowed_mentions(Some(&allowed_mentions))
            .components(&components)
            .await?;
        Ok(())
    }

    pub async fn send_now(&self, components: Vec<Component>, visibility: Visibility) -> Result<()> {
        self.respond(
            InteractionResponseType::ChannelMessageWithSource,
            Some(InteractionResponseData {
                components: Some(components),
                flags: Some(visibility.flags()),
                allowed_mentions: Some(AllowedMentions::default()),
                ..Default::default()
            }),
        )
        .await
    }

    pub async fn suggest(&self, choices: Vec<CommandOptionChoice>) -> Result<()> {
        self.respond(
            InteractionResponseType::ApplicationCommandAutocompleteResult,
            Some(InteractionResponseData { choices: Some(choices.into_iter().take(25).collect()), ..Default::default() }),
        )
        .await
    }
}
