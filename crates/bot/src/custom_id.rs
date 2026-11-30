use interutils_core::model::ClanId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComponentAction {
    HelpHome,
    HelpModule(String),
    HelpCategory(String),
    HelpCommand(String),
    AcceptInvite(i64),
    DeclineInvite(i64),
    TurnInvitesOff(bool),
    ApproveRequest(i64),
    DenyRequest(i64),
    WithdrawRequest(i64),
    ReviewRequests,
    RequestToJoin(ClanId),
    ShowClan(ClanId),
    ClanListPage(i64),
    ConfirmDisband(ClanId),
    KeepClan,
    ModLogs { user: u64, page: i64 },
}

impl ComponentAction {
    pub fn encode(&self) -> String {
        match self {
            ComponentAction::HelpHome => "help:home".into(),
            ComponentAction::HelpModule(key) => format!("help:module:{key}"),
            ComponentAction::HelpCategory(key) if key.is_empty() => "help:category".into(),
            ComponentAction::HelpCategory(key) => format!("help:category:{key}"),
            ComponentAction::HelpCommand(path) => format!("help:command:{}", path.replace(' ', ".")),
            ComponentAction::AcceptInvite(id) => format!("invite:accept:{id}"),
            ComponentAction::DeclineInvite(id) => format!("invite:decline:{id}"),
            ComponentAction::TurnInvitesOff(off) => format!("invite:mute:{}", u8::from(*off)),
            ComponentAction::ApproveRequest(id) => format!("request:approve:{id}"),
            ComponentAction::DenyRequest(id) => format!("request:deny:{id}"),
            ComponentAction::WithdrawRequest(id) => format!("request:withdraw:{id}"),
            ComponentAction::ReviewRequests => "request:review".into(),
            ComponentAction::RequestToJoin(clan_id) => format!("clan:join:{clan_id}"),
            ComponentAction::ShowClan(clan_id) => format!("clan:show:{clan_id}"),
            ComponentAction::ClanListPage(page) => format!("clan:page:{page}"),
            ComponentAction::ConfirmDisband(clan_id) => format!("clan:disband:{clan_id}"),
            ComponentAction::KeepClan => "clan:keep".into(),
            ComponentAction::ModLogs { user, page } => format!("mod:logs:{user}.{page}"),
        }
    }

    pub fn parse(custom_id: &str) -> Option<ComponentAction> {
        let mut parts = custom_id.splitn(3, ':');
        let area = parts.next()?;
        let verb = parts.next()?;
        let argument = parts.next();
        let number = || argument.and_then(|value| value.parse::<i64>().ok());

        Some(match (area, verb) {
            ("help", "home") => ComponentAction::HelpHome,
            ("help", "module") => ComponentAction::HelpModule(argument?.into()),
            ("help", "category") => ComponentAction::HelpCategory(argument.unwrap_or_default().into()),
            ("help", "command") => ComponentAction::HelpCommand(argument?.replace('.', " ")),
            ("invite", "accept") => ComponentAction::AcceptInvite(number()?),
            ("invite", "decline") => ComponentAction::DeclineInvite(number()?),
            ("invite", "mute") => ComponentAction::TurnInvitesOff(number()? == 1),
            ("request", "approve") => ComponentAction::ApproveRequest(number()?),
            ("request", "deny") => ComponentAction::DenyRequest(number()?),
            ("request", "withdraw") => ComponentAction::WithdrawRequest(number()?),
            ("request", "review") => ComponentAction::ReviewRequests,
            ("clan", "join") => ComponentAction::RequestToJoin(number()?),
            ("clan", "show") => ComponentAction::ShowClan(number()?),
            ("clan", "page") => ComponentAction::ClanListPage(number()?),
            ("clan", "disband") => ComponentAction::ConfirmDisband(number()?),
            ("clan", "keep") => ComponentAction::KeepClan,
            ("mod", "logs") => {
                let (user, page) = argument?.split_once('.')?;
                ComponentAction::ModLogs { user: user.parse().ok()?, page: page.parse::<i64>().ok()?.max(0) }
            }
            _ => return None,
        })
    }
}
