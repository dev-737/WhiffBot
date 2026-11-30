use anyhow::{Context, Result};

pub struct Config {
    pub discord_token: String,
    pub database_url: String,
    pub development_guild_id: Option<u64>,
}

impl Config {
    pub fn from_environment() -> Result<Self> {
        let _ = dotenvy::dotenv();
        let development_guild_id = match std::env::var("GUILD_ID") {
            Ok(value) if !value.trim().is_empty() => {
                Some(value.trim().parse().context("GUILD_ID must be a numeric server ID")?)
            }
            _ => None,
        };
        Ok(Config {
            discord_token: std::env::var("DISCORD_TOKEN").context("DISCORD_TOKEN is missing (see .env.example)")?,
            database_url: std::env::var("DATABASE_URL").context("DATABASE_URL is missing (see .env.example)")?,
            development_guild_id,
        })
    }
}
