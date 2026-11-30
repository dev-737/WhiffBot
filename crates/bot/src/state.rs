use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use interutils_core::ClanService;
use interutils_core::moderation::Moderation;
use interutils_core::rate_limit::RateLimiter;
use twilight_http::Client;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, CommandMarker, UserMarker};

use twilight_model::user::CurrentUser;

use crate::discord_roles::DiscordRoles;

pub type App = Arc<AppState>;

pub struct AppState {
    pub http: Arc<Client>,
    pub application_id: Id<ApplicationMarker>,
    pub bot_user_id: Id<UserMarker>,
    pub bot_name: String,
    pub bot_avatar_url: String,
    pub clans: ClanService<DiscordRoles>,
    pub moderation: Moderation,
    pub limiter: RateLimiter,
    pub web: reqwest::Client,
    command_ids: RwLock<HashMap<String, Id<CommandMarker>>>,
}

impl AppState {
    pub fn new(
        http: Arc<Client>,
        application_id: Id<ApplicationMarker>,
        bot_user: &CurrentUser,
        clans: ClanService<DiscordRoles>,
        moderation: Moderation,
    ) -> Self {
        AppState {
            http,
            application_id,
            bot_user_id: bot_user.id,
            bot_name: bot_user.global_name.clone().unwrap_or_else(|| bot_user.name.clone()),
            bot_avatar_url: avatar_url(bot_user),
            clans,
            moderation,
            limiter: RateLimiter::new(),
            web: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .unwrap_or_default(),
            command_ids: RwLock::new(HashMap::new()),
        }
    }

    pub fn remember_command_ids(&self, ids: impl IntoIterator<Item = (String, Id<CommandMarker>)>) {
        let mut known = self.command_ids.write().unwrap_or_else(|poisoned| poisoned.into_inner());
        known.extend(ids);
    }

    pub fn mention(&self, command_path: &str) -> String {
        let top_level = command_path.split_whitespace().next().unwrap_or(command_path);
        let known = self.command_ids.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        match known.get(top_level) {
            Some(id) => format!("</{command_path}:{id}>"),
            None => format!("`/{command_path}`"),
        }
    }
}

fn avatar_url(user: &CurrentUser) -> String {
    match user.avatar {
        Some(hash) => {
            let extension = if hash.is_animated() { "gif" } else { "png" };
            format!("https://cdn.discordapp.com/avatars/{}/{hash}.{extension}?size=256", user.id)
        }
        None => format!("https://cdn.discordapp.com/embed/avatars/{}.png", (user.id.get() >> 22) % 6),
    }
}
