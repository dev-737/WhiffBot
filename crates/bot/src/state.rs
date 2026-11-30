use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use interutils_core::ClanService;
use interutils_core::rate_limit::RateLimiter;
use twilight_http::Client;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, CommandMarker, UserMarker};

use crate::discord_roles::DiscordRoles;

pub type App = Arc<AppState>;

pub struct AppState {
    pub http: Arc<Client>,
    pub application_id: Id<ApplicationMarker>,
    pub bot_user_id: Id<UserMarker>,
    pub clans: ClanService<DiscordRoles>,
    pub limiter: RateLimiter,
    pub web: reqwest::Client,
    command_ids: RwLock<HashMap<String, Id<CommandMarker>>>,
}

impl AppState {
    pub fn new(
        http: Arc<Client>,
        application_id: Id<ApplicationMarker>,
        bot_user_id: Id<UserMarker>,
        clans: ClanService<DiscordRoles>,
    ) -> Self {
        AppState {
            http,
            application_id,
            bot_user_id,
            clans,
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
