//! Correcting a controller's picture and sending the correction: the user works a control that is
//! in the wrong place and clicks its right place on the picture. The result is the text of a
//! GitHub issue, opened filled in in the browser: the user reads it and sends it, or not.

use eframe::egui::Pos2;
use gob_devices::{Control, Detector, Input};

use super::picture::Pictured;
use super::*;

/// The issue form for pictures (`.github/ISSUE_TEMPLATE/3-device-picture.yml`) and its fields.
const FORM: &str = "3-device-picture.yml";
const FORM_KIND: &str = "Fix a picture (wrong button, control in the wrong place)";
/// GitHub refuses longer addresses.
const URL_MAX: usize = 7000;
const NOTE_MAX: usize = 500;
/// How near a click counts as on a control, in screen points.
const NEAR: f32 = 14.0;

/// A place on a picture: its view and where there, in picture units.
type Spot = (String, [f32; 2]);

/// What is in the wrong place.
#[derive(Debug, Clone, PartialEq)]
struct Target {
    /// The inputs worked ("button:12").
    inputs: String,
    label: String,
    /// The control of the picture that has them, and where it is now.
    now: Option<(String, Spot)>,
}

pub(super) struct Correction {
    plugin: String,
    detector: Option<Detector>,
    target: Option<Target>,
    fixes: Vec<(Target, Spot)>,
    note: String,
}

impl Correction {
    fn new(plugin: &str) -> Self {
        Self {
            plugin: plugin.to_string(),
            detector: None,
            target: None,
            fixes: Vec::new(),
            note: String::new(),
        }
    }

    pub(super) fn is_for(&self, plugin: &str) -> bool {
        self.plugin == plugin
    }

    /// `input` was worked on the controller: the next to place.
    fn worked(&mut self, i18n: &I18n, shown: &Pictured, input: Input) {
        // An axis moves by itself when a hand lets go: it never replaces what was chosen.
        if matches!(input, Input::Axis(_)) && self.target.is_some() {
            return;
        }
        let hat = |i: Input| match i {
            Input::Hat(n) | Input::HatDirection(n, _) => Some(n),
            _ => None,
        };
        let same = |i: Input| i == input || hat(i).is_some() && hat(i) == hat(input);
        let control = shown.controls.iter().find(|c| {
            c.parts()
                .iter()
                .any(|p| shown.inputs.get(&c.id, p).is_some_and(same))
        });
        self.target = Some(Target {
            inputs: input.to_string(),
            label: crate::mapping::input_label(i18n, input),
            now: control.map(place_of),
        });
    }

    /// `control` was clicked on the picture.
    fn chosen(&mut self, i18n: &I18n, shown: &Pictured, control: &Control) {
        let inputs: Vec<String> = control
            .parts()
            .iter()
            .filter_map(|p| Some(shown.inputs.get(&control.id, p)?.to_string()))
            .collect();
        self.target = Some(Target {
            inputs: inputs.join(" "),
            label: picture::control_name(i18n, control),
            now: Some(place_of(control)),
        });
    }

    /// The right place of what was chosen.
    fn placed(&mut self, view: &str, at: [f32; 2]) {
        let Some(target) = self.target.take() else {
            return;
        };
        self.fixes.retain(|(t, _)| t.inputs != target.inputs);
        self.fixes
            .push((target, (view.to_string(), at.map(f32::round))));
    }

    /// What the issue says: only the picture, its controls and the program's version.
    fn report(&self) -> String {
        let spot = |(view, [x, y]): &Spot| format!("{x}, {y} (view `{view}`)");
        let mut text = format!("Picture `{}`\n", self.plugin);
        for (target, to) in &self.fixes {
            let now = match &target.now {
                Some((id, now)) => format!("control `{id}` at {}", spot(now)),
                None => "not on the picture".into(),
            };
            text += &format!("- `{}`: {now}. Right place: {}\n", target.inputs, spot(to));
        }
        let note = self.note.trim();
        if !note.is_empty() {
            text += &format!("\n{note}\n");
        }
        text + &format!("\nYawbreaker {}\n", crate::VERSION)
    }

    fn url(&self, name: &str) -> Option<String> {
        issue_url(FORM_KIND, name, self.report())
    }
}

/// The issue form filled in; `None` when it is too long for an address.
pub(super) fn issue_url(kind: &str, name: &str, report: String) -> Option<String> {
    let fields = [
        ("template", FORM.to_string()),
        ("title", format!("[Picture] {name}")),
        ("kind", kind.to_string()),
        ("name", name.to_string()),
        ("files", report),
    ];
    let query: Vec<String> = fields
        .iter()
        .map(|(key, value)| format!("{key}={}", encoded(value)))
        .collect();
    let url = format!(
        "{}/issues/new?{}",
        crate::settings_view::REPO_URL,
        query.join("&")
    );
    (url.len() <= URL_MAX).then_some(url)
}

fn place_of(c: &Control) -> (String, Spot) {
    (c.id.clone(), (c.view.clone(), c.at.map(f32::round)))
}

/// `text` for an address's query.
fn encoded(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

impl DevicesView {
    /// The button that starts correcting picture `id`, or stops it.
    pub(super) fn correction_button(&mut self, ui: &mut egui::Ui, i18n: &I18n, id: &str) {
        let on = self.correction.as_ref().is_some_and(|c| c.is_for(id));
        let text = format!("{}  {}", icon::CROSSHAIR, i18n.tr("correct-start"));
        if ui
            .selectable_label(on, text)
            .on_hover_text(i18n.tr("correct-start-tip"))
            .clicked()
        {
            self.button_test = None;
            self.correction = (!on).then(|| Correction::new(id));
        }
    }

    /// The picture to click on, with what was corrected so far. `connected`: the controller's
    /// readings, when it is plugged in.
    pub(super) fn correct(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        name: &str,
        shown: &Pictured,
        connected: Option<&DeviceState>,
    ) {
        let Some(mut c) = self.correction.take() else {
            return;
        };
        if let Some(state) = connected {
            let detector = c.detector.get_or_insert_with(|| Detector::new(state));
            for input in detector.poll(state) {
                c.worked(i18n, shown, input);
            }
        }
        let mut close = false;
        egui::Panel::right("correction")
            .resizable(true)
            .default_size(360.0)
            .min_size(280.0)
            .frame(style::column(ui))
            .show(ui, |ui| close = correction_panel(ui, i18n, name, &mut c));
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                self.view_tabs(ui, i18n, shown);
                self.correction_picture(ui, i18n, shown, &mut c);
            });
        self.correction = (!close).then_some(c);
    }

    /// The bare picture `view` filling the room left: where it is, its scale and the area.
    pub(super) fn photo(
        &mut self,
        ui: &mut egui::Ui,
        shown: &Pictured,
        view: &str,
        sense: Sense,
    ) -> Option<(Rect, f32, egui::Response)> {
        let pictures = self.pictures.get_or_insert_with(Default::default);
        let (texture, size) = pictures.picture(ui.ctx(), &shown.id, view)?;
        let room = ui.available_size();
        let scale = (room.x / size.x).min(room.y / size.y).max(0.05);
        let (area, response) = ui.allocate_exact_size(room, sense);
        let photo = Rect::from_center_size(area.center(), size * scale);
        egui::Image::new(&texture).paint_at(ui, photo);
        Some((photo, scale, response))
    }

    fn correction_picture(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        shown: &Pictured,
        c: &mut Correction,
    ) {
        let view = shown.view(&self.picture_side).to_string();
        let Some((photo, scale, response)) = self.photo(ui, shown, &view, Sense::click()) else {
            return;
        };
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, i18n.tr("correct-picture"))
        });
        let on_screen = |at: [f32; 2]| photo.min + Vec2::from(at) * scale;
        let pointer = response.interact_pointer_pos().or(response.hover_pos());
        let near = pointer.and_then(|p| {
            shown
                .controls
                .iter()
                .filter(|o| o.view == view)
                .map(|o| (on_screen(o.at).distance(p), o))
                .filter(|(d, _)| *d < NEAR)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, o)| o)
        });

        let accent = style::accent(ui);
        let painter = ui.painter_at(response.rect);
        let (ink, back) = (
            ui.visuals().strong_text_color(),
            ui.visuals().extreme_bg_color.gamma_multiply(0.6),
        );
        let now = c.target.as_ref().and_then(|t| t.now.as_ref());
        for o in shown.controls.iter().filter(|o| o.view == view) {
            let hot = now.is_some_and(|(id, _)| *id == o.id)
                || c.target.is_none() && near.is_some_and(|n| n.id == o.id);
            let stroke = Stroke::new(2.0_f32, if hot { accent } else { ink });
            painter.circle(on_screen(o.at), 7.0, back, stroke);
        }
        for (target, (to_view, to)) in c.fixes.iter().filter(|(_, to)| to.0 == view) {
            let to = on_screen(*to);
            if let Some((_, (from_view, from))) = &target.now
                && from_view == to_view
            {
                painter.line_segment([on_screen(*from), to], Stroke::new(2.0_f32, accent));
            }
            painter.circle_filled(to, 6.0, accent);
            painter.text(
                to + Vec2::new(10.0, 0.0),
                Align2::LEFT_CENTER,
                &target.label,
                egui::TextStyle::Body.resolve(ui.style()),
                accent,
            );
        }
        let response = match near {
            Some(o) if c.target.is_none() => response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(picture::control_name(i18n, o)),
            _ if c.target.is_some() => response.on_hover_cursor(egui::CursorIcon::Crosshair),
            _ => response,
        };
        if response.clicked()
            && let Some(p) = response
                .interact_pointer_pos()
                .filter(|p| photo.contains(*p))
        {
            if c.target.is_some() {
                let at: Pos2 = ((p - photo.min) / scale).to_pos2();
                c.placed(&view, [at.x, at.y]);
            } else if let Some(o) = near {
                c.chosen(i18n, shown, o);
            }
        }
    }
}

/// What to do next, what was corrected and sending it. `true` when the user is done.
fn correction_panel(ui: &mut egui::Ui, i18n: &I18n, name: &str, c: &mut Correction) -> bool {
    let mut done = false;
    ui.add_space(style::SPACE_S);
    ui.heading(i18n.tr("correct-title"));
    let step = match &c.target {
        None => i18n.tr("correct-step-press"),
        Some(t) => i18n.trf("correct-step-place", &[("name", t.label.clone().into())]),
    };
    ui.label(RichText::new(step).strong());
    if c.target.is_some() && ui.button(i18n.tr("correct-other")).clicked() {
        c.target = None;
    }
    ui.add_space(style::SPACE_M);
    let mut removed = None;
    for (n, (target, _)) in c.fixes.iter().enumerate() {
        ui.horizontal(|ui| {
            if style::icon_button(ui, true, icon::TRASH, &i18n.tr("correct-remove")).clicked() {
                removed = Some(n);
            }
            ui.label(format!("{}  {}", icon::MAP_PIN, target.label));
        });
    }
    if let Some(n) = removed {
        c.fixes.remove(n);
    }
    let label = ui.label(i18n.tr("correct-note"));
    ui.add(
        egui::TextEdit::multiline(&mut c.note)
            .char_limit(NOTE_MAX)
            .desired_rows(3)
            .desired_width(f32::INFINITY),
    )
    .labelled_by(label.id);
    ui.add_space(style::SPACE_M);
    ui.label(RichText::new(i18n.tr("correct-private")).weak());
    let url = c.url(name);
    if !c.fixes.is_empty() && url.is_none() {
        ui.colored_label(ui.visuals().warn_fg_color, i18n.tr("correct-too-long"));
    }
    ui.horizontal_wrapped(|ui| {
        let send = format!("{}  {}", icon::GITHUB_LOGO, i18n.tr("correct-send"));
        let ready = !c.fixes.is_empty() && url.is_some();
        if ui.add_enabled(ready, egui::Button::new(send)).clicked()
            && let Some(url) = url
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
        done = ui.button(i18n.tr("correct-close")).clicked();
    });
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pressed_button_and_a_click_make_the_issue() {
        let mut view = DevicesView::default();
        let pictures = view.pictures.get_or_insert_with(Default::default);
        let plugin = pictures
            .store
            .catalog
            .plugins
            .iter()
            .find(|p| {
                let input = |c: &Control| p.inputs.get(&c.id, "");
                p.manifest
                    .controls
                    .iter()
                    .any(|c| input(c) == Some(Input::Button(1)))
            })
            .expect("a plugin with button 1");
        let shown = Pictured::of(plugin);
        let i18n = I18n::new(crate::LANGUAGES, None);
        let mut c = Correction::new(&shown.id);
        c.worked(&i18n, &shown, Input::Button(1));
        // Letting go moves an axis: still button 1.
        c.worked(&i18n, &shown, Input::Axis(1));
        c.placed("main", [10.4, 20.6]);
        // The same one again replaces the first try; one not on the picture is told so.
        c.worked(&i18n, &shown, Input::Button(1));
        c.placed("main", [11.4, 20.6]);
        c.worked(&i18n, &shown, Input::Button(999));
        c.placed("main", [1.0, 2.0]);
        c.note = "a & b\n#1".into();
        let report = c.report();
        assert_eq!(c.fixes.len(), 2);
        assert!(report.contains("- `button:1`: control `"), "{report}");
        assert!(report.contains("Right place: 11, 21 (view `main`)"));
        assert!(report.contains("`button:999`: not on the picture"));
        let url = c.url("Maker Model").expect("fits");
        assert!(url.starts_with("https://github.com/lambertoalmonacil/Yawbreaker/issues/new?"));
        assert!(url.contains("&name=Maker%20Model&") && url.contains("a%20%26%20b%0A%231"));
        // The form the address fills in has these fields.
        let form = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.github/ISSUE_TEMPLATE/3-device-picture.yml"
        );
        let form = std::fs::read_to_string(form).expect("form");
        for field in ["id: kind", "id: name", "id: files", FORM_KIND] {
            assert!(form.contains(field), "{field}");
        }
        c.note = "x".repeat(URL_MAX);
        assert_eq!(c.url("Maker Model"), None);
    }
}
