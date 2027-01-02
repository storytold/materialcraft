//! The cleanup report stays on the window's dialog stack so it restores focus
//! and answers automation like the standard hosted alert.

mod report;
use report::Report;

use craft_ui::runtime::env::WindowKey;
use craft_ui::shell::WindowDialogs;
use egui::Ui;

use crate::i18n::tr;

const KEY: &str = "alert";

pub(super) fn report(ui: &Ui, count: u64) {
    let title = tr("Clean Graph(s)");
    let message = format!("{count} {}", tr("node(s) removed from this graph. See Console for details."));
    WindowDialogs::of(ui.ctx(), &WindowKey::main()).with(|host| {
        host.open(Report { title, message });
    });
}
