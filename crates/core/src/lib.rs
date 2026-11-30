macro_rules! trusted_sql {
    ($($format:tt)*) => {
        sqlx::AssertSqlSafe(format!($($format)*))
    };
}

pub mod audit;
pub mod clans;
pub mod error;
pub mod moderation;
pub mod model;
pub mod naming;
pub mod rate_limit;
pub mod roles;
pub mod schema_version;
pub mod settings;

pub use clans::{ClanResult, ClanService, Departure, ProfileChanges, RoleRepair};
pub use error::ClanError;
pub use model::{Actor, Clan, ClanMember, ClanSummary, Invite, JoinRequest, Membership, Rank};

pub async fn connect(database_url: &str) -> sqlx::Result<sqlx::PgPool> {
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(&without_atlas_parameters(database_url))
        .await
}

fn without_atlas_parameters(database_url: &str) -> String {
    let Some((base, query)) = database_url.split_once('?') else {
        return database_url.to_owned();
    };
    let kept: Vec<&str> = query.split('&').filter(|pair| !pair.starts_with("search_path=")).collect();
    if kept.is_empty() { base.to_owned() } else { format!("{base}?{}", kept.join("&")) }
}
