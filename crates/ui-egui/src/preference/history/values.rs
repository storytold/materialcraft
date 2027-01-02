use std::sync::Arc;

use super::super::PrefsDraft;
use super::super::preferences_state::{merge_shortcuts, merge_values};
use crate::state::Prefs;

#[derive(Clone, PartialEq)]
pub(super) struct Values {
    prefs: Prefs,
    overrides: Arc<craft_keymap::Overrides>,
    #[cfg(not(target_arch = "wasm32"))]
    agents: Option<materialcraft_automation::agents::AgentPrefs>,
}

impl Values {
    pub(super) fn read(model: &PrefsDraft<'_>, previous: Option<&Self>) -> Self {
        let ui = &model.app.ui;
        let overrides = ui.preferences.draft.as_ref().map_or(&ui.shortcut_overrides, |draft| &draft.overrides);

        // Most settings edits leave the entire shortcut map unchanged
        let overrides = match previous {
            Some(snapshot) if snapshot.overrides.as_ref() == overrides => Arc::clone(&snapshot.overrides),
            _ => Arc::new(overrides.clone()),
        };

        Self {
            prefs: model.prefs().clone(),
            overrides,
            #[cfg(not(target_arch = "wasm32"))]
            agents: model.app.agents.as_ref().map(|agents| agents.edited().unwrap_or_else(|| agents.settings().clone())),
        }
    }

    pub(super) fn restore(&self, from: &Self, model: &mut PrefsDraft<'_>) {
        let draft = model.draft_mut();
        if from.prefs != self.prefs {
            draft.prefs = merge_values(&from.prefs, &self.prefs, &draft.prefs);
        }
        if from.overrides != self.overrides {
            draft.overrides = merge_shortcuts(&from.overrides, &self.overrides, &draft.overrides);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(agents), Some(before), Some(after)) = (&mut model.app.agents, &from.agents, &self.agents)
            && before != after
        {
            let current = agents.edited();
            let shown = merge_values(before, after, current.as_ref().unwrap_or_else(|| agents.settings()));
            if &shown == agents.settings() {
                agents.discard_draft();
            } else {
                agents.stage_page(&shown);
            }
        }
    }
}
