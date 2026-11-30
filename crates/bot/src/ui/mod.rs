pub mod clan_cards;
pub mod errors;
pub mod moderation_cards;

use twilight_model::channel::message::EmojiReactionType;
use twilight_model::channel::message::component::{
    ActionRow, Button, ButtonStyle, Component, Container, MediaGallery, MediaGalleryItem, Section, SelectMenu,
    SelectMenuOption, SelectMenuType, Separator, SeparatorSpacingSize, TextDisplay, Thumbnail, UnfurledMediaItem,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Brand,
    Success,
    Info,
    Warning,
    Danger,
    Neutral,
}

impl Tone {
    pub const fn accent(self) -> u32 {
        match self {
            Tone::Brand => 0x7C5CFF,
            Tone::Success => 0x3BA55D,
            Tone::Info => 0x4F8EF7,
            Tone::Warning => 0xF0B232,
            Tone::Danger => 0xED4245,
            Tone::Neutral => 0x4E5058,
        }
    }
}

const MESSAGE_TEXT_BUDGET: usize = 3600;

pub struct Card {
    accent: u32,
    parts: Vec<Component>,
    characters_left: usize,
}

impl Card {
    pub fn new(tone: Tone) -> Self {
        Card { accent: tone.accent(), parts: Vec::new(), characters_left: MESSAGE_TEXT_BUDGET }
    }

    pub fn accent(mut self, color: Option<u32>) -> Self {
        if let Some(color) = color {
            self.accent = color;
        }
        self
    }

    pub fn title(self, title: impl AsRef<str>) -> Self {
        self.text(format!("## {}", title.as_ref()))
    }

    pub fn text(mut self, content: impl Into<String>) -> Self {
        let content = content.into();
        if !content.trim().is_empty() {
            let content = self.spend(&content);
            if !content.is_empty() {
                self.parts.push(text(content));
            }
        }
        self
    }

    pub fn has_room_for(&self, content: &str) -> bool {
        content.chars().count() <= self.characters_left
    }

    fn spend(&mut self, content: &str) -> String {
        if self.characters_left == 0 {
            return String::new();
        }
        let fitted = truncate(content, self.characters_left);
        self.characters_left = self.characters_left.saturating_sub(fitted.chars().count());
        fitted
    }

    pub fn footnote(self, content: impl AsRef<str>) -> Self {
        self.text(format!("-# {}", content.as_ref()))
    }

    pub fn divider(mut self) -> Self {
        self.parts.push(separator(true, SeparatorSpacingSize::Small));
        self
    }

    pub fn wide_divider(mut self) -> Self {
        self.parts.push(separator(true, SeparatorSpacingSize::Large));
        self
    }

    pub fn space(mut self) -> Self {
        self.parts.push(separator(false, SeparatorSpacingSize::Small));
        self
    }

    pub fn with_thumbnail(mut self, content: impl Into<String>, image_url: &str) -> Self {
        let content = self.spend(&content.into());
        if content.is_empty() {
            return self;
        }
        self.parts.push(Component::Section(Section {
            accessory: Box::new(Component::Thumbnail(Thumbnail {
                description: None,
                id: None,
                media: media(image_url),
                spoiler: None,
            })),
            components: vec![text(content)],
            id: None,
        }));
        self
    }

    pub fn gif(mut self, url: &str, alt_text: &str) -> Self {
        self.parts.push(Component::MediaGallery(MediaGallery {
            id: None,
            items: vec![MediaGalleryItem { description: Some(alt_text.to_owned()), media: media(url), spoiler: None }],
        }));
        self
    }

    pub fn with_button(mut self, content: impl Into<String>, button: Button) -> Self {
        let content = self.spend(&content.into());
        if content.is_empty() {
            return self;
        }
        self.parts.push(Component::Section(Section {
            accessory: Box::new(Component::Button(button)),
            components: vec![text(content)],
            id: None,
        }));
        self
    }

    pub fn buttons(mut self, buttons: impl IntoIterator<Item = Button>) -> Self {
        let buttons: Vec<Component> = buttons.into_iter().map(Component::Button).collect();
        for row in buttons.chunks(5) {
            self.parts.push(Component::ActionRow(ActionRow { components: row.to_vec(), id: None }));
        }
        self
    }

    pub fn menu(mut self, menu: SelectMenu) -> Self {
        self.parts.push(Component::ActionRow(ActionRow { components: vec![Component::SelectMenu(menu)], id: None }));
        self
    }

    pub fn build(self) -> Vec<Component> {
        vec![Component::Container(Container {
            accent_color: Some(Some(self.accent)),
            components: self.parts,
            id: None,
            spoiler: None,
        })]
    }
}

fn text(content: String) -> Component {
    Component::TextDisplay(TextDisplay { content: truncate(&content, 3800), id: None })
}

fn separator(visible: bool, spacing: SeparatorSpacingSize) -> Component {
    Component::Separator(Separator { divider: Some(visible), id: None, spacing: Some(spacing) })
}

fn media(url: &str) -> UnfurledMediaItem {
    UnfurledMediaItem { content_type: None, height: None, proxy_url: None, url: url.to_owned(), width: None }
}

pub fn truncate(content: &str, limit: usize) -> String {
    if content.chars().count() <= limit {
        return content.to_owned();
    }
    let mut shortened: String = content.chars().take(limit.saturating_sub(1)).collect();
    shortened.push('…');
    shortened
}

pub fn button(style: ButtonStyle, label: impl Into<String>, custom_id: impl Into<String>) -> Button {
    Button {
        custom_id: Some(custom_id.into()),
        disabled: false,
        emoji: None,
        id: None,
        label: Some(truncate(&label.into(), 80)),
        sku_id: None,
        style,
        url: None,
    }
}

pub fn primary(label: impl Into<String>, custom_id: impl Into<String>) -> Button {
    button(ButtonStyle::Primary, label, custom_id)
}

pub fn secondary(label: impl Into<String>, custom_id: impl Into<String>) -> Button {
    button(ButtonStyle::Secondary, label, custom_id)
}

pub fn success(label: impl Into<String>, custom_id: impl Into<String>) -> Button {
    button(ButtonStyle::Success, label, custom_id)
}

pub fn danger(label: impl Into<String>, custom_id: impl Into<String>) -> Button {
    button(ButtonStyle::Danger, label, custom_id)
}

pub fn with_emoji(mut button: Button, emoji: &str) -> Button {
    button.emoji = Some(EmojiReactionType::Unicode { name: emoji.to_owned() });
    button
}

pub fn disabled(mut button: Button) -> Button {
    button.disabled = true;
    button
}

pub fn select_menu(custom_id: impl Into<String>, placeholder: &str, options: Vec<SelectMenuOption>) -> SelectMenu {
    SelectMenu {
        channel_types: None,
        custom_id: custom_id.into(),
        default_values: None,
        disabled: false,
        id: None,
        kind: SelectMenuType::Text,
        max_values: Some(1),
        min_values: Some(1),
        options: Some(options.into_iter().take(25).collect()),
        placeholder: Some(placeholder.to_owned()),
        required: None,
    }
}

pub fn menu_option(label: &str, value: impl Into<String>, description: &str, emoji: &str, chosen: bool) -> SelectMenuOption {
    SelectMenuOption {
        default: chosen,
        description: Some(truncate(description, 100)),
        emoji: Some(EmojiReactionType::Unicode { name: emoji.to_owned() }),
        label: truncate(label, 100),
        value: value.into(),
    }
}

pub fn hex(color: u32) -> String {
    format!("#{color:06X}")
}
