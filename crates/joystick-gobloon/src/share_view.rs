//! The Share window: the profile as a code to copy or a file, and a code or file received, shown
//! with everything it can do before it opens (`share`).

use std::io::Read;

use eframe::egui::{self, RichText};
use gob_core::Profile;
use gob_i18n::I18n;

use crate::profile_view::LoadedProfile;
use crate::share::{self, Refused, Review};
use crate::style::{self, icon};

/// The files shared profiles go in.
const EXTENSION: &str = "yawbreaker";
const LIST_HEIGHT: f32 = 300.0;

pub struct ShareView {
    /// The open profile's name and code, or why it has none; `None` without a profile.
    mine: Option<(String, Result<String, Refused>)>,
    pasted: String,
    received: Option<Received>,
    message: Option<String>,
}

struct Received {
    profile: Box<Profile>,
    name: String,
    review: Review,
}

/// What the window asks the app for.
pub enum Outcome {
    Close,
    /// Open this as a new profile with this name.
    Open(Box<Profile>, String),
}

impl ShareView {
    pub fn new(loaded: Option<&LoadedProfile>) -> Self {
        let mine = loaded.filter(|p| !p.profile.inputs.is_empty()).map(|p| {
            let name = p.file_name();
            let name = name.strip_suffix(".xml").unwrap_or(&name).to_string();
            let folder = p.path.as_ref().and_then(|p| p.parent());
            let code = share::encode(&p.profile, &name, folder);
            (name, code)
        });
        Self {
            mine,
            pasted: String::new(),
            received: None,
            message: None,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, i18n: &I18n) -> Option<Outcome> {
        let mut outcome = None;
        style::modal(ctx, "share").show(ctx, |ui| {
            ui.set_width(640.0);
            let title = match &self.received {
                Some(r) => i18n.trf("share-review-title", &[("name", r.name.clone().into())]),
                None => i18n.tr("share-title"),
            };
            style::dialog_title(ui, Some((icon::SHARE_NETWORK, None)), &title);
            if let Some(received) = self.received.take() {
                show_review(ui, i18n, &received.review);
                match style::dialog_buttons(
                    ui,
                    &[
                        style::DialogButton::primary(i18n.tr("share-accept")),
                        style::DialogButton::secondary(i18n.tr("cancel")),
                    ],
                ) {
                    Some(0) => outcome = Some(Outcome::Open(received.profile, received.name)),
                    Some(_) => {}
                    None => self.received = Some(received),
                }
                return;
            }
            self.send(ui, i18n);
            ui.add_space(style::SPACE_L);
            self.receive(ui, i18n);
            if let Some(message) = &self.message {
                ui.add_space(style::SPACE_S);
                ui.label(message);
            }
            let close = [style::DialogButton::secondary(i18n.tr("share-close"))];
            if style::dialog_buttons(ui, &close).is_some() {
                outcome = Some(Outcome::Close);
            }
        });
        outcome
    }

    fn send(&mut self, ui: &mut egui::Ui, i18n: &I18n) {
        style::section(ui, &i18n.tr("share-send"));
        let (name, code) = match &self.mine {
            None => {
                ui.label(RichText::new(i18n.tr("share-nothing")).weak());
                return;
            }
            Some((_, Err(e))) => {
                ui.colored_label(ui.visuals().warn_fg_color, why(i18n, e));
                return;
            }
            Some((name, Ok(code))) => (name, code),
        };
        ui.label(i18n.trf("share-send-what", &[("name", name.clone().into())]));
        ui.label(RichText::new(i18n.tr("share-send-private")).weak());
        let fits = code.len() <= share::CODE_MAX;
        let key = if fits {
            "share-send-long"
        } else {
            "share-send-file-only"
        };
        ui.label(RichText::new(i18n.trf(key, &[("n", code.len().into())])).weak());
        ui.add_space(style::SPACE_XS);
        ui.horizontal(|ui| {
            let copy = format!("{}  {}", icon::COPY, i18n.tr("share-copy"));
            if ui.add_enabled(fits, egui::Button::new(copy)).clicked() {
                ui.ctx().copy_text(code.clone());
                self.message = Some(i18n.tr("share-copied"));
            }
            let save = format!("{}  {}", icon::FLOPPY_DISK, i18n.tr("share-save"));
            if ui.button(save).clicked()
                && let Some(to) = rfd::FileDialog::new()
                    .set_file_name(format!("{name}.{EXTENSION}"))
                    .add_filter("Yawbreaker", &[EXTENSION])
                    .save_file()
            {
                self.message = Some(match gob_core::file::write_whole(&to, code.as_bytes()) {
                    Ok(()) => {
                        i18n.trf("status-saved", &[("file", to.display().to_string().into())])
                    }
                    Err(e) => i18n.trf("save-error", &[("error", e.to_string().into())]),
                });
            }
        });
    }

    fn receive(&mut self, ui: &mut egui::Ui, i18n: &I18n) {
        style::section(ui, &i18n.tr("share-receive"));
        let label = ui.label(i18n.tr("share-receive-hint"));
        egui::ScrollArea::vertical()
            .id_salt("share-pasted")
            .max_height(70.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.pasted)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label.id);
            });
        ui.add_space(style::SPACE_XS);
        let mut code = None;
        ui.horizontal(|ui| {
            let ready = !self.pasted.trim().is_empty();
            let look = format!("{}  {}", icon::MAGNIFYING_GLASS, i18n.tr("share-look"));
            if ui.add_enabled(ready, egui::Button::new(look)).clicked() {
                code = Some(Ok(self.pasted.clone()));
            }
            let open = format!("{}  {}", icon::FOLDER_OPEN, i18n.tr("share-open-file"));
            if ui.button(open).clicked()
                && let Some(file) = rfd::FileDialog::new()
                    .add_filter("Yawbreaker", &[EXTENSION, "txt"])
                    .pick_file()
            {
                code = Some(read(&file));
            }
        });
        match code {
            None => {}
            Some(Ok(code)) => self.look(i18n, &code),
            Some(Err(e)) => self.message = Some(why(i18n, &e)),
        }
    }

    /// Reads a code; what it does shows next.
    pub fn look(&mut self, i18n: &I18n, code: &str) {
        match share::decode(code) {
            Ok((profile, name)) => {
                self.message = None;
                self.received = Some(Received {
                    review: share::review(&profile, i18n),
                    profile: Box::new(profile),
                    name,
                });
            }
            Err(e) => {
                log::warn!("shared profile refused: {} {}", e.0, e.1);
                self.message = Some(why(i18n, &e));
            }
        }
    }
}

/// A shared file's text; never more than a code may have.
fn read(file: &std::path::Path) -> Result<String, Refused> {
    let mut text = String::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(share::TEXT_MAX as u64 + 1).read_to_string(&mut text))
        .map_err(|e| Refused("share-error-code", e.to_string()))?;
    Ok(text)
}

fn why(i18n: &I18n, e: &Refused) -> String {
    i18n.trf(e.0, &[("about", e.1.clone().into())])
}

fn show_review(ui: &mut egui::Ui, i18n: &I18n, review: &Review) {
    egui::ScrollArea::vertical()
        .id_salt("share-review")
        .max_height(LIST_HEIGHT)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (name, inputs) in &review.devices {
                let inputs = i18n.trf("share-inputs", &[("n", (*inputs).into())]);
                ui.label(format!("{}  {name}: {inputs}", icon::JOYSTICK));
            }
            if review.modes > 1 {
                ui.label(i18n.trf("share-modes", &[("n", review.modes.into())]));
            }
            ui.add_space(style::SPACE_S);
            if review.risks.is_empty() && review.scripts.is_empty() {
                let text = format!("{}  {}", icon::CHECK_CIRCLE, i18n.tr("share-safe"));
                ui.colored_label(style::accent(ui), text);
                return;
            }
            let warn = ui.visuals().warn_fg_color;
            let heading = |ui: &mut egui::Ui, key: &str| {
                let text = format!("{}  {}", icon::WARNING, i18n.tr(key));
                ui.label(RichText::new(text).color(warn).strong());
            };
            for (key, lines) in &review.risks {
                heading(ui, key);
                for line in lines {
                    ui.label(RichText::new(line).monospace());
                }
                ui.add_space(style::SPACE_S);
            }
            if !review.scripts.is_empty() {
                heading(ui, "share-risk-scripts");
                for (n, (name, code)) in review.scripts.iter().enumerate() {
                    egui::CollapsingHeader::new(name)
                        .id_salt(("share-script", n))
                        .default_open(true)
                        .show(ui, |ui| {
                            for line in code.lines() {
                                ui.label(RichText::new(share::plain_code(line)).monospace());
                            }
                        });
                }
            }
        });
    ui.add_space(style::SPACE_S);
    ui.label(RichText::new(i18n.tr("share-review-hint")).weak());
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::*;

    #[test]
    fn a_code_is_read_before_it_opens() {
        let xml = include_str!("../../../tests/fixtures/sample_x56.xml");
        let profile = gob_gremlin::from_str(xml).expect("profile");
        let inputs = profile.inputs.len();
        let mut view = ShareView::new(Some(&LoadedProfile::new(profile, None)));
        let Some((_, Ok(code))) = &view.mine else {
            panic!("no code");
        };
        view.pasted = code.clone();
        let i18n = I18n::new(crate::LANGUAGES, None);
        let mut h = Harness::builder()
            .with_size(egui::vec2(960.0, 640.0))
            .with_accessibility_check(false)
            .with_context_setup(|ctx| crate::style::install_fonts(ctx, false))
            .build_ui_state(
                move |ui, (view, got): &mut (ShareView, Option<Outcome>)| {
                    if let Some(outcome) = view.show(ui.ctx(), &i18n) {
                        *got = Some(outcome);
                    }
                },
                (view, None),
            );
        h.run_steps(3);
        h.get_by_label_contains("Copy the code");
        h.get_by_label_contains("See what it does")
            .click_accesskit();
        h.run_steps(3);
        assert!(h.state().1.is_none(), "not before the user says so");
        h.get_by_label_contains("Scripts:");
        h.get_by_label("Sample script");
        h.get_by_label("Open as a new profile").click_accesskit();
        h.run_steps(3);
        let Some(Outcome::Open(got, _)) = &h.state().1 else {
            panic!("not opened");
        };
        assert_eq!(got.inputs.len(), inputs);
    }
}
