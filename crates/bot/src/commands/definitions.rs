use twilight_interactions::command::{CommandModel, CommandOption, CreateCommand, CreateOption, ResolvedUser};
use twilight_model::application::command::Command;
use twilight_model::channel::Attachment;
use twilight_model::guild::{Permissions, Role};
use twilight_model::application::interaction::InteractionChannel;

#[derive(CommandModel, CreateCommand)]
#[command(name = "help", desc = "Find your way around every module and command", contexts = "guild")]
pub struct HelpCommand {
    #[command(desc = "A command to explain, like \"clan invite\"", autocomplete = true, max_length = 40)]
    pub command: Option<String>,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "clan", desc = "Create, join and run clans", contexts = "guild")]
pub enum ClanCommand {
    #[command(name = "create")]
    Create(ClanCreate),
    #[command(name = "info")]
    Info(ClanInfo),
    #[command(name = "list")]
    List(ClanList),
    #[command(name = "join")]
    Join(ClanJoin),
    #[command(name = "invites")]
    Invites(ClanInvites),
    #[command(name = "leave")]
    Leave(ClanLeave),
    #[command(name = "invite")]
    Invite(ClanInvite),
    #[command(name = "requests")]
    Requests(ClanRequests),
    #[command(name = "kick")]
    Kick(ClanKick),
    #[command(name = "promote")]
    Promote(ClanPromote),
    #[command(name = "demote")]
    Demote(ClanDemote),
    #[command(name = "transfer")]
    Transfer(ClanTransfer),
    #[command(name = "disband")]
    Disband(ClanDisband),
    #[command(name = "rename")]
    Rename(ClanRename),
    #[command(name = "color")]
    Color(ClanColor),
    #[command(name = "icon")]
    Icon(ClanIcon),
    #[command(name = "profile")]
    Profile(ClanProfile),
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "create", desc = "Start a new clan and become its leader")]
pub struct ClanCreate {
    #[command(desc = "Your clan's name (3-32 characters)", min_length = 3, max_length = 32)]
    pub name: String,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "info", desc = "See a clan's profile and members")]
pub struct ClanInfo {
    #[command(desc = "The clan to look at (defaults to yours)", autocomplete = true, max_length = 32)]
    pub clan: Option<String>,
    #[command(desc = "Show the clan this member belongs to")]
    pub member: Option<ResolvedUser>,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "list", desc = "Browse every clan in the server")]
pub struct ClanList {
    #[command(desc = "Page number", min_value = 1, max_value = 100)]
    pub page: Option<i64>,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "join", desc = "Ask a clan to let you in")]
pub struct ClanJoin {
    #[command(desc = "The clan you want to join", autocomplete = true, max_length = 32)]
    pub clan: String,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "invites", desc = "See your pending clan invites, or turn invites off")]
pub struct ClanInvites {
    #[command(desc = "Allow clans to invite you?")]
    pub allow: Option<bool>,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "leave", desc = "Leave your current clan")]
pub struct ClanLeave;

#[derive(CommandModel, CreateCommand)]
#[command(name = "invite", desc = "Invite someone to your clan (leaders and managers)")]
pub struct ClanInvite {
    #[command(desc = "Who to invite")]
    pub member: ResolvedUser,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "requests", desc = "Review people asking to join your clan (leaders and managers)")]
pub struct ClanRequests;

#[derive(CommandModel, CreateCommand)]
#[command(name = "kick", desc = "Remove a member from your clan (leaders and managers)")]
pub struct ClanKick {
    #[command(desc = "Who to remove")]
    pub member: ResolvedUser,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "promote", desc = "Make a member a manager (leader only)")]
pub struct ClanPromote {
    #[command(desc = "Who to promote")]
    pub member: ResolvedUser,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "demote", desc = "Turn a manager back into a member (leader only)")]
pub struct ClanDemote {
    #[command(desc = "Who to demote")]
    pub member: ResolvedUser,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "transfer", desc = "Hand leadership to another member (leader only)")]
pub struct ClanTransfer {
    #[command(desc = "The new leader")]
    pub member: ResolvedUser,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "disband", desc = "Delete your clan for good (leader only)")]
pub struct ClanDisband;

#[derive(CommandModel, CreateCommand)]
#[command(name = "rename", desc = "Change your clan's name and role name (leader only)")]
pub struct ClanRename {
    #[command(desc = "The new name (3-32 characters)", min_length = 3, max_length = 32)]
    pub name: String,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "color", desc = "Change your clan role's color, or make it a gradient (leader only)")]
pub struct ClanColor {
    #[command(desc = "Main color as hex, like #7C5CFF, or \"none\" to reset", max_length = 7)]
    pub color: String,
    #[command(desc = "Second color for a gradient (needs the server to support it)", max_length = 7)]
    pub gradient: Option<String>,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "icon", desc = "Set your clan role's icon (leader only, needs server boost level 2)")]
pub struct ClanIcon {
    #[command(desc = "A square PNG or JPEG under 256 KB")]
    pub image: Option<Attachment>,
    #[command(desc = "Or a standard emoji, like 🐺", max_length = 16)]
    pub emoji: Option<String>,
    #[command(desc = "Remove the current icon")]
    pub remove: Option<bool>,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "profile", desc = "Edit your clan's description and recruiting status (leader only)")]
pub struct ClanProfile {
    #[command(desc = "A short description (200 characters, \"none\" to clear)", max_length = 200)]
    pub description: Option<String>,
    #[command(desc = "Accept join requests?")]
    pub recruiting: Option<bool>,
}

fn config_permissions() -> Permissions {
    Permissions::MANAGE_GUILD
}

#[derive(CommandModel, CreateCommand)]
#[command(
    name = "clanstaff",
    desc = "Staff tools for moderating clans",
    contexts = "guild"
)]
pub enum ClanStaffCommand {
    #[command(name = "disband")]
    Disband(StaffDisband),
    #[command(name = "transfer")]
    Transfer(StaffTransfer),
    #[command(name = "rename")]
    Rename(StaffRename),
    #[command(name = "remove")]
    Remove(StaffRemove),
    #[command(name = "history")]
    History(StaffHistory),
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "disband", desc = "Delete any clan")]
pub struct StaffDisband {
    #[command(desc = "The clan to delete", autocomplete = true, max_length = 32)]
    pub clan: String,
    #[command(desc = "Why (kept in the audit log)", max_length = 200)]
    pub reason: String,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "transfer", desc = "Give a clan to a different leader")]
pub struct StaffTransfer {
    #[command(desc = "The clan", autocomplete = true, max_length = 32)]
    pub clan: String,
    #[command(desc = "The new leader (must already be in the clan)")]
    pub member: ResolvedUser,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "rename", desc = "Rename any clan, ignoring its rename cooldown")]
pub struct StaffRename {
    #[command(desc = "The clan", autocomplete = true, max_length = 32)]
    pub clan: String,
    #[command(desc = "The new name", min_length = 3, max_length = 32)]
    pub name: String,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "remove", desc = "Take a member out of their clan")]
pub struct StaffRemove {
    #[command(desc = "Who to remove")]
    pub member: ResolvedUser,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "history", desc = "See recent clan activity from the audit log")]
pub struct StaffHistory {
    #[command(desc = "Only show this clan", autocomplete = true, max_length = 32)]
    pub clan: Option<String>,
}

#[derive(CommandModel, CreateCommand)]
#[command(
    name = "clanconfig",
    desc = "Set up how clans work in this server",
    contexts = "guild",
    default_permissions = "config_permissions"
)]
pub enum ClanConfigCommand {
    #[command(name = "view")]
    View(ConfigView),
    #[command(name = "role")]
    Role(ConfigRole),
    #[command(name = "logs")]
    Logs(ConfigLogs),
    #[command(name = "limits")]
    Limits(ConfigLimits),
    #[command(name = "words")]
    Words(ConfigWords),
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "view", desc = "Show the current clan settings")]
pub struct ConfigView;

#[derive(CommandOption, CreateOption, Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleChoice {
    #[option(name = "Creator role: who may create clans", value = "creator")]
    Creator,
    #[option(name = "Staff role: who may use /clanstaff", value = "staff")]
    Staff,
    #[option(name = "Anchor role: new clan roles are placed below it", value = "anchor")]
    Anchor,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "role", desc = "Choose the creator, staff or anchor role")]
pub struct ConfigRole {
    #[command(desc = "Which setting to change")]
    pub setting: RoleChoice,
    #[command(desc = "The role to use (leave empty to clear the setting)")]
    pub role: Option<Role>,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "logs", desc = "Choose where clan activity is logged")]
pub struct ConfigLogs {
    #[command(desc = "The log channel (leave empty to stop logging)", channel_types = "guild_text")]
    pub channel: Option<InteractionChannel>,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "limits", desc = "Change clan sizes, cooldowns and invite limits")]
pub struct ConfigLimits {
    #[command(desc = "Most members a clan can have", min_value = 2, max_value = 500)]
    pub max_members: Option<i64>,
    #[command(desc = "Most managers a clan can have", min_value = 0, max_value = 25)]
    pub max_managers: Option<i64>,
    #[command(desc = "Most clans the server can have", min_value = 1, max_value = 200)]
    pub max_clans: Option<i64>,
    #[command(desc = "Hours before an invite expires", min_value = 1, max_value = 336)]
    pub invite_hours: Option<i64>,
    #[command(desc = "Hours someone must wait after leaving before joining again", min_value = 0, max_value = 720)]
    pub rejoin_hours: Option<i64>,
    #[command(desc = "Hours between clan renames", min_value = 0, max_value = 720)]
    pub rename_hours: Option<i64>,
    #[command(desc = "Invites a clan may send per day", min_value = 1, max_value = 200)]
    pub daily_invites: Option<i64>,
}

#[derive(CommandOption, CreateOption, Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordAction {
    #[option(name = "Block a word", value = "add")]
    Add,
    #[option(name = "Allow a word again", value = "remove")]
    Remove,
    #[option(name = "List blocked words", value = "list")]
    List,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "words", desc = "Manage words that clan names may not contain")]
pub struct ConfigWords {
    #[command(desc = "What to do")]
    pub action: WordAction,
    #[command(desc = "The word", max_length = 32)]
    pub word: Option<String>,
}

fn ban_permissions() -> Permissions {
    Permissions::BAN_MEMBERS
}

fn moderate_permissions() -> Permissions {
    Permissions::MODERATE_MEMBERS
}

#[derive(CommandOption, CreateOption, Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteMessages {
    #[option(name = "Don't delete any", value = "none")]
    None,
    #[option(name = "Last hour", value = "hour")]
    LastHour,
    #[option(name = "Last 24 hours", value = "day")]
    LastDay,
    #[option(name = "Last 7 days", value = "week")]
    LastWeek,
}

impl DeleteMessages {
    pub const fn seconds(self) -> u32 {
        match self {
            DeleteMessages::None => 0,
            DeleteMessages::LastHour => 3600,
            DeleteMessages::LastDay => 86_400,
            DeleteMessages::LastWeek => 604_800,
        }
    }
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "ban", desc = "Ban someone from the server", contexts = "guild", default_permissions = "ban_permissions")]
pub struct BanCommand {
    #[command(desc = "Who to ban (works for people who already left too)")]
    pub user: ResolvedUser,
    #[command(desc = "Why (they'll see this in a DM)", max_length = 400)]
    pub reason: String,
    #[command(desc = "Also delete their recent messages")]
    pub delete_messages: Option<DeleteMessages>,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "unban", desc = "Lift someone's ban", contexts = "guild", default_permissions = "ban_permissions")]
pub struct UnbanCommand {
    #[command(desc = "Who to unban (paste their user ID)")]
    pub user: ResolvedUser,
    #[command(desc = "Why", max_length = 400)]
    pub reason: String,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "mute", desc = "Time someone out so they can't chat", contexts = "guild", default_permissions = "moderate_permissions")]
pub struct MuteCommand {
    #[command(desc = "Who to mute")]
    pub member: ResolvedUser,
    #[command(desc = "How long, like 10m, 2h, 1d or 1w (up to 28 days)", max_length = 16)]
    pub duration: String,
    #[command(desc = "Why (they'll see this in a DM)", max_length = 400)]
    pub reason: String,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "unmute", desc = "End someone's timeout early", contexts = "guild", default_permissions = "moderate_permissions")]
pub struct UnmuteCommand {
    #[command(desc = "Who to unmute")]
    pub member: ResolvedUser,
    #[command(desc = "Why", max_length = 400)]
    pub reason: String,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "warn", desc = "Give someone a formal warning", contexts = "guild", default_permissions = "moderate_permissions")]
pub struct WarnCommand {
    #[command(desc = "Who to warn")]
    pub member: ResolvedUser,
    #[command(desc = "Why (they'll see this in a DM)", max_length = 400)]
    pub reason: String,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "modlogs", desc = "See someone's moderation history", contexts = "guild", default_permissions = "moderate_permissions")]
pub struct ModlogsCommand {
    #[command(desc = "Whose history to show")]
    pub user: ResolvedUser,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "whois", desc = "See details about a member", contexts = "guild")]
pub struct WhoisCommand {
    #[command(desc = "Who to look up (defaults to you)")]
    pub user: Option<ResolvedUser>,
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "modconfig", desc = "Set up moderation for this server", contexts = "guild", default_permissions = "config_permissions")]
pub enum ModConfigCommand {
    #[command(name = "logs")]
    Logs(ModConfigLogs),
}

#[derive(CommandModel, CreateCommand)]
#[command(name = "logs", desc = "Choose where moderation cases are posted")]
pub struct ModConfigLogs {
    #[command(desc = "The mod log channel (leave empty to stop posting)", channel_types = "guild_text")]
    pub channel: Option<InteractionChannel>,
}

pub fn all() -> Vec<Command> {
    vec![
        BanCommand::create_command().into(),
        UnbanCommand::create_command().into(),
        MuteCommand::create_command().into(),
        UnmuteCommand::create_command().into(),
        WarnCommand::create_command().into(),
        ModlogsCommand::create_command().into(),
        WhoisCommand::create_command().into(),
        ModConfigCommand::create_command().into(),
        HelpCommand::create_command().into(),
        ClanCommand::create_command().into(),
        ClanStaffCommand::create_command().into(),
        ClanConfigCommand::create_command().into(),
    ]
}
