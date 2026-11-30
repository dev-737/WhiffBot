use chrono::{DateTime, Utc};

use crate::model::Rank;
use crate::naming::NameProblem;

#[derive(Debug, thiserror::Error)]
pub enum ClanError {
    #[error("Something went wrong on our side. Please try again in a moment.")]
    Database(#[from] sqlx::Error),
    #[error("Discord refused the change: {0}")]
    Discord(String),

    #[error("Clan creation isn't set up yet. Staff need to choose a creator role first.")]
    CreationNotConfigured,
    #[error("You need the <@&{role_id}> role to create a clan.")]
    MissingCreatorRole { role_id: u64 },
    #[error("This server already has the maximum of {limit} clans.")]
    ServerClanLimit { limit: i32 },

    #[error("You're already in **{clan_name}**.")]
    AlreadyInClan { clan_name: String },
    #[error("You're not in a clan.")]
    NotInClan,
    #[error("That member is already in a clan.")]
    TargetAlreadyInClan,
    #[error("That member isn't in that clan.")]
    TargetNotInClan,
    #[error("That clan doesn't exist anymore.")]
    ClanNotFound,
    #[error("A clan or role with that name already exists.")]
    NameTaken,
    #[error("That name {0}.")]
    InvalidName(NameProblem),

    #[error("Only a clan {} or higher can do that.", .required.title())]
    NeedsRank { required: Rank },
    #[error("You can only manage members ranked below you.")]
    TargetOutranksYou,
    #[error("You can't do that to yourself.")]
    CannotTargetSelf,
    #[error("Bots can't join clans.")]
    BotsCannotJoin,
    #[error("Leaders can't leave. Transfer leadership or disband the clan first.")]
    LeaderMustTransferFirst,
    #[error("That member is already a {}.", .rank.title())]
    AlreadyHasRank { rank: Rank },
    #[error("This is a staff-only action.")]
    StaffOnly,
    #[error("Descriptions can be at most {limit} characters.")]
    DescriptionTooLong { limit: usize },

    #[error("The clan is full ({limit} members).")]
    ClanFull { limit: i32 },
    #[error("The clan already has the maximum of {limit} managers.")]
    ManagerLimit { limit: i32 },

    #[error("That invite no longer exists.")]
    InviteNotFound,
    #[error("That invite has expired.")]
    InviteExpired,
    #[error("That invite was meant for someone else.")]
    InviteNotForYou,
    #[error("That member already has a pending invite from your clan.")]
    InviteAlreadyPending,
    #[error("That member has turned off clan invites.")]
    InvitesTurnedOff,
    #[error("Your clan has used all {limit} invites for today.")]
    DailyInviteLimit { limit: i32 },

    #[error("That join request no longer exists.")]
    RequestNotFound,
    #[error("You already asked to join this clan.")]
    RequestAlreadyPending,
    #[error("You can have at most {limit} pending join requests at once.")]
    TooManyRequests { limit: i64 },
    #[error("This clan isn't accepting join requests right now.")]
    NotRecruiting,

    #[error("You recently left a clan. You can join another <t:{}:R>.", .until.timestamp())]
    RejoinCooldown { until: DateTime<Utc> },
    #[error("This clan was renamed recently. You can rename it again <t:{}:R>.", .until.timestamp())]
    RenameCooldown { until: DateTime<Utc> },
}

pub(crate) fn is_unique_violation(error: &sqlx::Error, constraint: &str) -> bool {
    match error {
        sqlx::Error::Database(database_error) => {
            database_error.is_unique_violation()
                && database_error.constraint().is_some_and(|name| name == constraint)
        }
        _ => false,
    }
}
