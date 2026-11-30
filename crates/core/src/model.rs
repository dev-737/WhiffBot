use chrono::{DateTime, Utc};
use sqlx::FromRow;

pub type GuildId = u64;
pub type UserId = u64;
pub type RoleId = u64;
pub type ChannelId = u64;
pub type ClanId = i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rank {
    Member,
    Manager,
    Leader,
}

impl Rank {
    pub const fn as_str(self) -> &'static str {
        match self {
            Rank::Member => "member",
            Rank::Manager => "manager",
            Rank::Leader => "leader",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Rank::Member => "Member",
            Rank::Manager => "Manager",
            Rank::Leader => "Leader",
        }
    }

    pub fn parse(value: &str) -> Option<Rank> {
        match value {
            "member" => Some(Rank::Member),
            "manager" => Some(Rank::Manager),
            "leader" => Some(Rank::Leader),
            _ => None,
        }
    }

    pub fn outranks(self, other: Rank) -> bool {
        self > other
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clan {
    pub id: ClanId,
    pub guild_id: GuildId,
    pub name: String,
    pub role_id: RoleId,
    pub description: Option<String>,
    pub primary_color: Option<u32>,
    pub secondary_color: Option<u32>,
    pub recruiting: bool,
    pub created_at: DateTime<Utc>,
    pub renamed_at: Option<DateTime<Utc>>,
}

#[derive(FromRow)]
pub(crate) struct ClanRow {
    id: i64,
    guild_id: i64,
    name: String,
    role_id: i64,
    description: Option<String>,
    primary_color: Option<i32>,
    secondary_color: Option<i32>,
    recruiting: bool,
    created_at: DateTime<Utc>,
    renamed_at: Option<DateTime<Utc>>,
}

impl From<ClanRow> for Clan {
    fn from(row: ClanRow) -> Self {
        Clan {
            id: row.id,
            guild_id: row.guild_id as u64,
            name: row.name,
            role_id: row.role_id as u64,
            description: row.description,
            primary_color: row.primary_color.map(|color| color as u32),
            secondary_color: row.secondary_color.map(|color| color as u32),
            recruiting: row.recruiting,
            created_at: row.created_at,
            renamed_at: row.renamed_at,
        }
    }
}

pub(crate) const CLAN_COLUMNS: &str = "id, guild_id, name, role_id, description, primary_color, \
     secondary_color, recruiting, created_at, renamed_at";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanMember {
    pub user_id: UserId,
    pub rank: Rank,
    pub joined_at: DateTime<Utc>,
}

#[derive(FromRow)]
pub(crate) struct ClanMemberRow {
    pub user_id: i64,
    pub rank: String,
    pub joined_at: DateTime<Utc>,
}

impl From<ClanMemberRow> for ClanMember {
    fn from(row: ClanMemberRow) -> Self {
        ClanMember {
            user_id: row.user_id as u64,
            rank: Rank::parse(&row.rank).unwrap_or(Rank::Member),
            joined_at: row.joined_at,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Membership {
    pub clan: Clan,
    pub rank: Rank,
    pub joined_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanSummary {
    pub clan: Clan,
    pub leader_id: Option<UserId>,
    pub member_count: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invite {
    pub id: i64,
    pub clan_id: ClanId,
    pub clan_name: String,
    pub user_id: UserId,
    pub invited_by: UserId,
    pub expires_at: DateTime<Utc>,
}

#[derive(FromRow)]
pub(crate) struct InviteRow {
    pub id: i64,
    pub clan_id: i64,
    pub clan_name: String,
    pub user_id: i64,
    pub invited_by: i64,
    pub status: String,
    pub expires_at: DateTime<Utc>,
}

impl From<&InviteRow> for Invite {
    fn from(row: &InviteRow) -> Self {
        Invite {
            id: row.id,
            clan_id: row.clan_id,
            clan_name: row.clan_name.clone(),
            user_id: row.user_id as u64,
            invited_by: row.invited_by as u64,
            expires_at: row.expires_at,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinRequest {
    pub id: i64,
    pub clan_id: ClanId,
    pub clan_name: String,
    pub user_id: UserId,
    pub created_at: DateTime<Utc>,
}

#[derive(FromRow)]
pub(crate) struct JoinRequestRow {
    pub id: i64,
    pub clan_id: i64,
    pub clan_name: String,
    pub user_id: i64,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

impl From<&JoinRequestRow> for JoinRequest {
    fn from(row: &JoinRequestRow) -> Self {
        JoinRequest {
            id: row.id,
            clan_id: row.clan_id,
            clan_name: row.clan_name.clone(),
            user_id: row.user_id as u64,
            created_at: row.created_at,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Actor {
    pub guild_id: GuildId,
    pub user_id: UserId,
    pub role_ids: Vec<RoleId>,
    pub can_manage_server: bool,
}

impl Actor {
    pub fn has_role(&self, role_id: Option<RoleId>) -> bool {
        role_id.is_some_and(|role_id| self.role_ids.contains(&role_id))
    }
}
