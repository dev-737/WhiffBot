use std::collections::BTreeSet;

use twilight_model::application::command::{Command, CommandOptionType};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Audience {
    Everyone,
    ClanMembers,
    Managers,
    Leaders,
    Staff,
    Moderators,
    BanPermission,
    Admins,
}

impl Audience {
    pub const fn label(self) -> &'static str {
        match self {
            Audience::Everyone => "Anyone",
            Audience::ClanMembers => "Clan members",
            Audience::Managers => "Clan managers and leaders",
            Audience::Leaders => "Clan leaders",
            Audience::Staff => "Server staff",
            Audience::Moderators => "Moderators (Timeout Members)",
            Audience::BanPermission => "Moderators (Ban Members)",
            Audience::Admins => "Server admins (Manage Server)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Module {
    General,
    Moderation,
    Clans,
}

impl Module {
    pub const ALL: [Module; 3] = [Module::General, Module::Moderation, Module::Clans];

    pub const fn key(self) -> &'static str {
        match self {
            Module::General => "general",
            Module::Moderation => "moderation",
            Module::Clans => "clans",
        }
    }

    pub fn from_key(key: &str) -> Option<Module> {
        Self::ALL.into_iter().find(|module| module.key() == key)
    }

    pub const fn title(self) -> &'static str {
        match self {
            Module::General => "General",
            Module::Moderation => "Moderation",
            Module::Clans => "Clans",
        }
    }

    pub const fn emoji(self) -> &'static str {
        match self {
            Module::General => "🧰",
            Module::Moderation => "🔨",
            Module::Clans => "🛡️",
        }
    }

    pub const fn tagline(self) -> &'static str {
        match self {
            Module::General => "Everyday commands, starting with this guide.",
            Module::Moderation => "Warn, mute and ban, with a case record for everyone.",
            Module::Clans => "Start a clan, recruit people and give it a role of its own.",
        }
    }

    pub fn categories(self) -> impl Iterator<Item = Category> {
        Category::ALL.into_iter().filter(move |category| category.module() == self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Basics,
    Lookup,
    Punishing,
    Records,
    FindingAClan,
    YourClan,
    Recruiting,
    Leading,
    Customizing,
    Staff,
    Setup,
}

impl Category {
    pub const ALL: [Category; 11] = [
        Category::Basics,
        Category::Lookup,
        Category::Punishing,
        Category::Records,
        Category::FindingAClan,
        Category::YourClan,
        Category::Recruiting,
        Category::Leading,
        Category::Customizing,
        Category::Staff,
        Category::Setup,
    ];

    pub const fn module(self) -> Module {
        match self {
            Category::Basics | Category::Lookup => Module::General,
            Category::Punishing | Category::Records => Module::Moderation,
            _ => Module::Clans,
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Category::Basics => "basics",
            Category::Lookup => "lookup",
            Category::Punishing => "punish",
            Category::Records => "records",
            Category::FindingAClan => "find",
            Category::YourClan => "clan",
            Category::Recruiting => "recruit",
            Category::Leading => "lead",
            Category::Customizing => "style",
            Category::Staff => "staff",
            Category::Setup => "setup",
        }
    }

    pub fn from_key(key: &str) -> Option<Category> {
        Self::ALL.into_iter().find(|category| category.key() == key)
    }

    pub const fn title(self) -> &'static str {
        match self {
            Category::Basics => "Basics",
            Category::Lookup => "Looking people up",
            Category::Punishing => "Warns, mutes and bans",
            Category::Records => "Records and setup",
            Category::FindingAClan => "Finding a clan",
            Category::YourClan => "Your clan",
            Category::Recruiting => "Recruiting",
            Category::Leading => "Leading",
            Category::Customizing => "Customizing",
            Category::Staff => "Staff tools",
            Category::Setup => "Server setup",
        }
    }

    pub const fn emoji(self) -> &'static str {
        match self {
            Category::Basics => "🧭",
            Category::Lookup => "🪪",
            Category::Punishing => "🔨",
            Category::Records => "📒",
            Category::FindingAClan => "🔎",
            Category::YourClan => "🏠",
            Category::Recruiting => "📨",
            Category::Leading => "👑",
            Category::Customizing => "🎨",
            Category::Staff => "🛠️",
            Category::Setup => "⚙️",
        }
    }

    pub const fn blurb(self) -> &'static str {
        match self {
            Category::Basics => "Find your way around the bot.",
            Category::Lookup => "See who someone is at a glance.",
            Category::Punishing => "Act on rule breaks. Every action becomes a case.",
            Category::Records => "Read someone's history and pick a log channel.",
            Category::FindingAClan => "Browse clans, ask to join one, or start your own.",
            Category::YourClan => "Check on your clan or leave it.",
            Category::Recruiting => "Invite people and review join requests.",
            Category::Leading => "Manage ranks, hand over leadership, or disband.",
            Category::Customizing => "Name, color, gradient, icon and profile.",
            Category::Staff => "Moderate any clan and read the audit log.",
            Category::Setup => "Roles, limits, cooldowns and name filters.",
        }
    }

    pub fn guide_count(self) -> usize {
        guides_in(self).count()
    }
}

pub struct Guide {
    pub path: &'static str,
    pub category: Category,
    pub audience: Audience,
    pub summary: &'static str,
    pub usage: &'static str,
    pub explanation: &'static str,
    pub related: &'static [&'static str],
}

pub static GUIDES: &[Guide] = &[
    Guide {
        path: "help",
        category: Category::Basics,
        audience: Audience::Everyone,
        summary: "Open this guide, or explain one command.",
        usage: "/help command:clan invite",
        explanation: "Start typing a command name and pick it from the list to jump straight to its \
                      guide. You can also mention the bot with a command name, like `@bot clan invite`.",
        related: &["clan list", "clan create"],
    },
    Guide {
        path: "clan list",
        category: Category::FindingAClan,
        audience: Audience::Everyone,
        summary: "Browse every clan in the server.",
        usage: "/clan list page:2",
        explanation: "Clans are sorted by size. Press a clan to see its profile, then ask to join from there.",
        related: &["clan info", "clan join"],
    },
    Guide {
        path: "clan info",
        category: Category::FindingAClan,
        audience: Audience::Everyone,
        summary: "See a clan's profile, leader and members.",
        usage: "/clan info clan:Night Owls",
        explanation: "Without options it shows your own clan. Pick `member` to see which clan someone is in.",
        related: &["clan join", "clan list"],
    },
    Guide {
        path: "clan join",
        category: Category::FindingAClan,
        audience: Audience::Everyone,
        summary: "Ask a clan to let you in.",
        usage: "/clan join clan:Night Owls",
        explanation: "Your request goes to the clan's leader and managers. You join only when one of them \
                      approves it. You can have up to three requests open at once.",
        related: &["clan invites", "clan info"],
    },
    Guide {
        path: "clan invites",
        category: Category::FindingAClan,
        audience: Audience::Everyone,
        summary: "See your pending invites, or stop clans from inviting you.",
        usage: "/clan invites allow:False",
        explanation: "Nobody can put you in a clan without your say-so: you join only when you press Accept \
                      yourself. Invites expire on their own, and you can turn them off completely.",
        related: &["clan join", "clan leave"],
    },
    Guide {
        path: "clan create",
        category: Category::FindingAClan,
        audience: Audience::Everyone,
        summary: "Start a new clan and become its leader.",
        usage: "/clan create name:Night Owls",
        explanation: "You need the server's creator role and can't already be in a clan. The bot makes a \
                      role for your clan and gives it to every member.",
        related: &["clan invite", "clan color", "clan profile"],
    },
    Guide {
        path: "clan leave",
        category: Category::YourClan,
        audience: Audience::ClanMembers,
        summary: "Leave your current clan.",
        usage: "/clan leave",
        explanation: "After leaving there is a short cooldown before you can join another clan. Leaders \
                      must transfer leadership or disband first.",
        related: &["clan transfer", "clan disband"],
    },
    Guide {
        path: "clan invite",
        category: Category::Recruiting,
        audience: Audience::Managers,
        summary: "Invite someone to your clan.",
        usage: "/clan invite member:@Someone",
        explanation: "The invite shows up in the channel with Accept and Decline buttons that only the \
                      invited person can press. Clans have a daily invite limit.",
        related: &["clan requests", "clan kick"],
    },
    Guide {
        path: "clan requests",
        category: Category::Recruiting,
        audience: Audience::Managers,
        summary: "Approve or deny people asking to join.",
        usage: "/clan requests",
        explanation: "Shows every open request with Approve and Deny buttons. Turn requests off with \
                      `/clan profile recruiting:False`.",
        related: &["clan invite", "clan profile"],
    },
    Guide {
        path: "clan kick",
        category: Category::Recruiting,
        audience: Audience::Managers,
        summary: "Remove a member from your clan.",
        usage: "/clan kick member:@Someone",
        explanation: "Managers can remove members. Leaders can remove anyone. The removed member gets the \
                      rejoin cooldown.",
        related: &["clan invite", "clan demote"],
    },
    Guide {
        path: "clan promote",
        category: Category::Leading,
        audience: Audience::Leaders,
        summary: "Make a member a manager.",
        usage: "/clan promote member:@Someone",
        explanation: "Managers can invite people, review requests and remove members. The server sets how \
                      many managers a clan may have.",
        related: &["clan demote", "clan transfer"],
    },
    Guide {
        path: "clan demote",
        category: Category::Leading,
        audience: Audience::Leaders,
        summary: "Turn a manager back into a member.",
        usage: "/clan demote member:@Someone",
        explanation: "They stay in the clan but lose their manager powers.",
        related: &["clan promote", "clan kick"],
    },
    Guide {
        path: "clan transfer",
        category: Category::Leading,
        audience: Audience::Leaders,
        summary: "Hand leadership to another member.",
        usage: "/clan transfer member:@Someone",
        explanation: "The new leader takes over straight away and you become a manager, or a member if the \
                      manager slots are full. If a leader leaves the server, leadership passes to the \
                      longest-serving manager automatically.",
        related: &["clan leave", "clan promote"],
    },
    Guide {
        path: "clan disband",
        category: Category::Leading,
        audience: Audience::Leaders,
        summary: "Delete your clan for good.",
        usage: "/clan disband",
        explanation: "You'll be asked to confirm. The clan role is deleted and every member is released \
                      without a cooldown.",
        related: &["clan transfer", "clan create"],
    },
    Guide {
        path: "clan rename",
        category: Category::Customizing,
        audience: Audience::Leaders,
        summary: "Change your clan's name and role name.",
        usage: "/clan rename name:Midnight Owls",
        explanation: "Names are checked against the server's word filter and existing roles. There is a \
                      cooldown between renames.",
        related: &["clan color", "clan icon"],
    },
    Guide {
        path: "clan color",
        category: Category::Customizing,
        audience: Audience::Leaders,
        summary: "Change your clan role's color, or make it a gradient.",
        usage: "/clan color color:#7C5CFF gradient:#3BA55D",
        explanation: "Use hex codes. Gradients need a server that supports enhanced role colors. Use \
                      `none` to reset to the default color.",
        related: &["clan icon", "clan rename"],
    },
    Guide {
        path: "clan icon",
        category: Category::Customizing,
        audience: Audience::Leaders,
        summary: "Give your clan role an icon.",
        usage: "/clan icon emoji:🐺",
        explanation: "Upload a square PNG or JPEG under 256 KB, or pick a standard emoji. Role icons need \
                      server boost level 2.",
        related: &["clan color", "clan profile"],
    },
    Guide {
        path: "clan profile",
        category: Category::Customizing,
        audience: Audience::Leaders,
        summary: "Edit your description and whether you take join requests.",
        usage: "/clan profile description:Chill late-night squad recruiting:True",
        explanation: "The description appears on your clan's profile in `/clan info` and `/clan list`.",
        related: &["clan info", "clan requests"],
    },
    Guide {
        path: "clanstaff disband",
        category: Category::Staff,
        audience: Audience::Staff,
        summary: "Delete any clan.",
        usage: "/clanstaff disband clan:Night Owls reason:Broke the rules",
        explanation: "The reason is stored in the audit log and posted to the log channel.",
        related: &["clanstaff history", "clanstaff rename"],
    },
    Guide {
        path: "clanstaff transfer",
        category: Category::Staff,
        audience: Audience::Staff,
        summary: "Give a clan to a different leader.",
        usage: "/clanstaff transfer clan:Night Owls member:@Someone",
        explanation: "The new leader must already be in the clan.",
        related: &["clanstaff remove", "clanstaff history"],
    },
    Guide {
        path: "clanstaff rename",
        category: Category::Staff,
        audience: Audience::Staff,
        summary: "Rename any clan, ignoring its rename cooldown.",
        usage: "/clanstaff rename clan:Night Owls name:Owls",
        explanation: "The new name still has to pass the word filter.",
        related: &["clanconfig words", "clanstaff history"],
    },
    Guide {
        path: "clanstaff remove",
        category: Category::Staff,
        audience: Audience::Staff,
        summary: "Take a member out of their clan.",
        usage: "/clanstaff remove member:@Someone",
        explanation: "Use this instead of removing clan roles by hand. The bot treats its database as the \
                      truth and puts hand-edited clan roles back the way they were.",
        related: &["clanstaff transfer", "clanstaff history"],
    },
    Guide {
        path: "clanstaff history",
        category: Category::Staff,
        audience: Audience::Staff,
        summary: "See recent clan activity.",
        usage: "/clanstaff history clan:Night Owls",
        explanation: "Shows the latest entries from the audit log, newest first.",
        related: &["clanconfig logs", "clanstaff disband"],
    },
    Guide {
        path: "clanconfig view",
        category: Category::Setup,
        audience: Audience::Admins,
        summary: "Show the current clan settings.",
        usage: "/clanconfig view",
        explanation: "Lists the roles, log channel, limits, cooldowns and blocked words.",
        related: &["clanconfig role", "clanconfig limits"],
    },
    Guide {
        path: "clanconfig role",
        category: Category::Setup,
        audience: Audience::Admins,
        summary: "Choose the creator, staff or anchor role.",
        usage: "/clanconfig role setting:Creator role:@Level 10",
        explanation: "Creator: who may create clans (required before anyone can). Staff: who may use \
                      `/clanstaff`. Anchor: new clan roles are placed just below it. The bot's own role \
                      must be above the anchor.",
        related: &["clanconfig view", "clanconfig logs"],
    },
    Guide {
        path: "clanconfig logs",
        category: Category::Setup,
        audience: Audience::Admins,
        summary: "Choose where clan activity is logged.",
        usage: "/clanconfig logs channel:#clan-logs",
        explanation: "Every clan action is posted there and also kept in the database for `/clanstaff history`.",
        related: &["clanstaff history", "clanconfig view"],
    },
    Guide {
        path: "clanconfig limits",
        category: Category::Setup,
        audience: Audience::Admins,
        summary: "Change sizes, cooldowns and invite limits.",
        usage: "/clanconfig limits max_members:30 rejoin_hours:48",
        explanation: "Only the options you fill in change. Discord allows 250 roles per server, so keep \
                      the clan limit comfortably below that.",
        related: &["clanconfig view", "clanconfig words"],
    },
    Guide {
        path: "clanconfig words",
        category: Category::Setup,
        audience: Audience::Admins,
        summary: "Block words in clan names.",
        usage: "/clanconfig words action:Block a word word:example",
        explanation: "The filter also catches common disguises like spacing, symbols and number swaps. \
                      Staff and system words such as \"admin\" are always blocked.",
        related: &["clanstaff rename", "clanconfig view"],
    },
    Guide {
        path: "whois",
        category: Category::Lookup,
        audience: Audience::Everyone,
        summary: "See someone's profile, roles and clan.",
        usage: "/whois user:@someone",
        explanation: "Shows when their account was made, when they joined, their roles and their clan. \
                      Moderators also see a short summary of their record.",
        related: &["modlogs", "help"],
    },
    Guide {
        path: "warn",
        category: Category::Punishing,
        audience: Audience::Moderators,
        summary: "Give someone a formal warning.",
        usage: "/warn member:@someone reason:Spamming in #general",
        explanation: "The warning is logged as a case and sent to them by DM when their DMs are open.",
        related: &["mute", "modlogs"],
    },
    Guide {
        path: "mute",
        category: Category::Punishing,
        audience: Audience::Moderators,
        summary: "Time someone out for a while.",
        usage: "/mute member:@someone duration:1h30m reason:Cooling off",
        explanation: "Durations use `s`, `m`, `h`, `d` and `w`, and can be combined like `1d12h`. \
                      Discord allows up to 28 days.",
        related: &["unmute", "warn"],
    },
    Guide {
        path: "unmute",
        category: Category::Punishing,
        audience: Audience::Moderators,
        summary: "End someone's timeout early.",
        usage: "/unmute member:@someone reason:Served enough",
        explanation: "Only works while they're still muted. It's logged as a case too.",
        related: &["mute", "modlogs"],
    },
    Guide {
        path: "ban",
        category: Category::Punishing,
        audience: Audience::BanPermission,
        summary: "Remove someone from the server for good.",
        usage: "/ban user:@someone reason:Raiding delete_messages:Last day",
        explanation: "Works on people who already left, too. They're told by DM first when possible, \
                      and you can wipe their recent messages at the same time.",
        related: &["unban", "modlogs"],
    },
    Guide {
        path: "unban",
        category: Category::Punishing,
        audience: Audience::BanPermission,
        summary: "Lift a ban.",
        usage: "/unban user:123456789012345678 reason:Appeal accepted",
        explanation: "Paste their user ID if they don't show up in the picker.",
        related: &["ban", "modlogs"],
    },
    Guide {
        path: "modlogs",
        category: Category::Records,
        audience: Audience::Moderators,
        summary: "Read someone's full moderation history.",
        usage: "/modlogs user:@someone",
        explanation: "Every warn, mute and ban, newest first, with who did it and why.",
        related: &["whois", "modconfig logs"],
    },
    Guide {
        path: "modconfig logs",
        category: Category::Records,
        audience: Audience::Admins,
        summary: "Pick the channel where cases are posted.",
        usage: "/modconfig logs channel:#mod-log",
        explanation: "Leave the channel empty to stop posting. Cases are still kept for /modlogs.",
        related: &["modlogs"],
    },
];

pub fn guide(path: &str) -> Option<&'static Guide> {
    let wanted = tidy_query(path);
    GUIDES.iter().find(|guide| guide.path == wanted)
}

pub fn guides_in(category: Category) -> impl Iterator<Item = &'static Guide> {
    GUIDES.iter().filter(move |guide| guide.category == category)
}

pub fn tidy_query(raw: &str) -> String {
    raw.trim()
        .trim_start_matches(['/', '!', '?', '.'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn closest(raw: &str, how_many: usize) -> Vec<&'static Guide> {
    let query = tidy_query(raw);
    if query.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(f64, &'static Guide)> = GUIDES
        .iter()
        .map(|guide| (likeness(&query, guide), guide))
        .filter(|(score, _)| *score >= 0.72)
        .collect();
    scored.sort_by(|left, right| right.0.total_cmp(&left.0));
    scored.into_iter().take(how_many).map(|(_, guide)| guide).collect()
}

fn likeness(query: &str, guide: &Guide) -> f64 {
    let path = guide.path;
    let action = path.rsplit(' ').next().unwrap_or(path);
    let query_action = query.rsplit(' ').next().unwrap_or(query);
    let whole = strsim::jaro_winkler(query, path);
    let by_action = strsim::jaro_winkler(query_action, action) * 0.95;
    let containment = if path.contains(query) || query.contains(path) { 0.9 } else { 0.0 };
    whole.max(by_action).max(containment)
}

pub fn mismatches_with(commands: &[Command]) -> Vec<String> {
    let mut registered = BTreeSet::new();
    for command in commands {
        let subcommands: Vec<_> = command
            .options
            .iter()
            .filter(|option| option.kind == CommandOptionType::SubCommand)
            .collect();
        if subcommands.is_empty() {
            registered.insert(command.name.clone());
        }
        for subcommand in subcommands {
            registered.insert(format!("{} {}", command.name, subcommand.name));
        }
    }
    let documented: BTreeSet<String> = GUIDES.iter().map(|guide| guide.path.to_owned()).collect();

    let mut problems: Vec<String> = registered
        .difference(&documented)
        .map(|path| format!("/{path} has no help guide"))
        .collect();
    problems.extend(documented.difference(&registered).map(|path| format!("help guide for /{path} has no command")));
    for guide in GUIDES {
        for related in guide.related {
            if !documented.contains(*related) {
                problems.push(format!("help guide for /{} links to unknown /{related}", guide.path));
            }
        }
    }
    problems
}
