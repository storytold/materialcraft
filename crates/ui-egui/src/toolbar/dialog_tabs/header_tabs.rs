#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, craft_ui::runtime::env::EnvValue, craft_ui::contract::MemoProps)]
#[env(style)]
pub(crate) struct HeaderTabs(pub(crate) bool);
