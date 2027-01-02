//! MaterialCraft's frame for the updater's two hosted dialogs.

use craft_host::target::Os;
use craft_theme::variant::{Emphasis, Tone, Variant};
use craft_ui::buttons::Link;
use craft_ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft_ui::dialog::{Dialog, DialogHost, StackDialog as _};
use craft_ui::display::{AppIcon, AppIconSize, Badge, Shade, Spinner, Text};
use craft_ui::layout_components::Row;
use craft_ui::list::ThumbSize;
use craft_ui::notices::Notice;
use craft_ui::runtime::env::{Env, Label};
use craft_ui::runtime::focus::Initial;
use craft_ui::runtime::words::CommonWords;
use craft_ui::sections::{DialogRole, FooterButton};
use craft_ui::style::TypeRole;
use craft_update::release::{Release, safe_web_link};
use craft_update::stack_dialogs::{CheckChoice, UpdateCheckDialog, UpdatePromptDialog, UpdateWords};
use craft_update::updater::{Action, Status, Updater, download_action};
use egui::Ui;
use materialcraft_engine::VERSION;

use crate::{UPDATE_APP, appearance::dialog};

pub(super) fn show(ui: &mut Ui, rt: &mut super::Runtime, host: &mut DialogHost, clean: bool) {
    let Some(updater) = &mut rt.updater else { return };
    if updater.prompt_open() {
        let Some(prompt) = host.get::<UpdatePromptDialog>() else { return };
        let release = prompt.release();
        let installable = rt.installable == Some(true);
        match present(ui, updater, Some(release), true, installable, rt.restart) {
            Some(CheckChoice::Update) if installable && !updater.is_installing() => {
                updater.request_install(clean);
            }
            Some(CheckChoice::Download) if !updater.is_installing() => {
                if let Action::OpenUrl(url) = download_action(&UPDATE_APP, release) {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                }
                host.cancel::<UpdatePromptDialog>(ui.ctx());
            }
            Some(CheckChoice::Close) => {
                host.cancel::<UpdatePromptDialog>(ui.ctx());
            }
            _ => {}
        }
    } else if let Some(check) = host.get_mut::<UpdateCheckDialog>() {
        let release = updater.available().filter(|_| !matches!(updater.status(), Status::Off));
        let installable = release.is_some() && check.confirm(ui.ctx()) == Some(CheckChoice::Update);
        if let Some(choice) = present(ui, updater, release, false, installable, false) {
            if choice == CheckChoice::Close {
                host.cancel::<UpdateCheckDialog>(ui.ctx());
                updater.dismiss_status();
            } else {
                check.set_choice(choice);
                host.confirm::<UpdateCheckDialog>(ui.ctx());
            }
        }
    }
}

fn present(ui: &mut Ui, updater: &Updater, release: Option<&Release>, prompt: bool, installable: bool, restart: bool) -> Option<CheckChoice> {
    use CheckChoice::{CheckAgain, Close, Download, RestartToUpdate, Update};
    let env = Env::of(ui);
    let words = env.words::<UpdateWords>();
    let title = if prompt { words.available_title.clone() } else { words.check_title.clone() };
    let (accept, primary) = if release.is_none() {
        (Close, env.words::<CommonWords>().ok.clone())
    } else if !installable {
        (Download, words.download.clone())
    } else if restart {
        (Update, words.restart_to_update.clone())
    } else {
        (Update, words.update_and_restart.clone())
    };
    let other = match updater.status() {
        _ if prompt => installable.then_some((Download, words.download.clone())),
        _ if release.is_some() => Some((CheckAgain, words.check_again.clone())),
        Status::Ready => Some((RestartToUpdate, words.restart_to_update.clone())),
        Status::UpToDate | Status::Managed | Status::Failed(_) | Status::RateLimited | Status::InstallFailed(_) => {
            Some((CheckAgain, words.check_again.clone()))
        }
        _ => None,
    };
    let enabled = release.is_none() || !updater.is_installing();
    let mut buttons = Vec::new();
    if let Some((_, label)) = &other {
        buttons.push(FooterButton::new(label.clone(), DialogRole::Other).enabled(enabled));
    }
    if prompt {
        buttons.push(FooterButton::new(words.later.clone(), DialogRole::Cancel));
    }
    buttons.push(FooterButton::new(primary, DialogRole::Accept).enabled(enabled));
    if env.os == Os::Windows {
        buttons.reverse();
    }

    let mut open = true;
    let mut choice = None;
    let window = Dialog::prompt(title)
        .id_salt(("updates", prompt))
        .resizable(true)
        .initial_focus(if enabled { Initial::Default } else { Initial::Keep })
        .opened(Bind::bound(&mut open))
        .footer(|ui, cx| {
            dialog::actions::prompt(ui, cx.dialog().rect, |ui| {
                if let Some(button) = dialog::actions::trailing(ui, &buttons, enabled) {
                    choice = match button.role() {
                        DialogRole::Accept => Some(accept),
                        DialogRole::Other => other.as_ref().map(|(choice, _)| *choice),
                        _ => Some(Close),
                    };
                }
            });
            if choice.is_some() && !(prompt && choice == Some(Update)) {
                cx.request_close();
            }
        });
    let window = if !prompt && matches!(updater.status(), Status::Updated(_)) { window.modeless() } else { window };
    let shown = dialog::Window::Update.show(ui, window, |ui, _| {
        dialog::form(ui, |ui| {
            let version = release.map(Release::version_label);
            let line =
                version.as_ref().map_or_else(|| format!("v{VERSION}"), |version| words.version_line_to.fill(&[("running", VERSION), ("version", version)]));
            Row::new().show(ui, |ui, _| {
                AppIcon::app("").extent(AppIconSize::Thumb(ThumbSize::Medium)).show(ui);
                dialog::fields().show(ui, |ui, _| {
                    Row::new().wrap(true).show(ui, |ui, _| {
                        Text::new(UPDATE_APP.name).role(TypeRole::BodyStrong).show(ui);
                        Text::new(words.by_developer.fill(&[("developer", UPDATE_APP.developer)])).shade(Shade::Muted).show(ui);
                        if release.is_some() {
                            Badge::new(words.update_badge.clone()).variant(Variant::look(Emphasis::Solid, Tone::Accent)).show(ui);
                        }
                    });
                    Text::new(line.clone()).role(TypeRole::Mono).shade(Shade::Muted).show(ui);
                });
            });
            if let (Some(release), Some(version)) = (release, version) {
                if !prompt && !installable {
                    Notice::new(Tone::Warn, words.cannot_auto_update.clone()).show(ui);
                }
                if let Some(message) = updater.status_message() {
                    Notice::new(Tone::Warn, message).show(ui);
                }
                if updater.is_installing() {
                    busy(ui, &words.installing);
                } else {
                    Text::new(words.available_message.fill(&[("app", UPDATE_APP.name), ("version", &version)])).show(ui);
                }
                if safe_web_link(&release.html_url) {
                    let label = if prompt { words.whats_new.clone() } else { words.release_notes.clone() };
                    Link::new(label).url(release.html_url.clone()).show(ui);
                }
            } else {
                status(ui, &words, updater.status());
            }
        });
    });
    choice.or_else(|| (!open || shown.output.closed.is_some()).then_some(Close))
}

fn busy(ui: &mut Ui, label: &Label) {
    Row::new().show(ui, |ui, _| {
        Spinner::new().show(ui);
        Text::new(label.clone()).show(ui);
    });
}

fn status(ui: &mut Ui, words: &UpdateWords, status: &Status) {
    let app = UPDATE_APP.name;
    let running = [("app", app), ("running", VERSION)];
    let message = match status {
        Status::Checking => return busy(ui, &words.checking),
        Status::Installing => return busy(ui, &words.installing),
        Status::UpToDate => words.up_to_date.fill(&running),
        Status::Managed => words.managed.fill(&running),
        Status::Off => words.off.fill(&[("app", app)]),
        Status::Updated(version) => words.updated.fill(&[("app", app), ("version", version)]),
        Status::Ready => {
            let ready = if cfg!(windows) { &words.ready_after_exit } else { &words.ready_installed };
            ready.fill(&[("app", app)])
        }
        Status::Failed(_) | Status::RateLimited => {
            let reason = if let Status::Failed(error) = status { Label::from(error.clone()) } else { words.rate_limited.clone() };
            Notice::new(Tone::Bad, reason).title(words.failed.clone()).show(ui);
            Row::new().wrap(true).show(ui, |ui, _| {
                Text::new(words.releases_listed.clone()).shade(Shade::Muted).show(ui);
                Link::new(UPDATE_APP.releases_url()).url(UPDATE_APP.releases_url()).show(ui);
            });
            return;
        }
        Status::InstallFailed(reason) => {
            Notice::new(Tone::Bad, words.install_failed.fill(&[("reason", reason)])).show(ui);
            return;
        }
        _ => return,
    };
    Text::new(message).show(ui);
}
