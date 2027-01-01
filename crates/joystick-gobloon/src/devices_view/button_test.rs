//! Checking a controller against its picture: the user presses each control in turn and what
//! arrives is compared with what the picture says. The result is the text of a GitHub issue, like
//! a correction's: the user reads it and sends it, or not.

use gob_devices::{Detector, Input};

use super::correction::issue_url;
use super::picture::Pictured;
use super::*;

const FORM_KIND: &str = "Report a button test (Yawbreaker fills it in)";
const NOTE_MAX: usize = 500;

/// One input of a control, as the picture has it.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    control: usize,
    part: String,
    expected: Input,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Found {
    Right,
    Other(Input),
    Nothing,
    Skipped,
}

pub(super) struct ButtonTest {
    plugin: String,
    detector: Option<Detector>,
    steps: Vec<Step>,
    /// One per step done.
    found: Vec<Found>,
    /// Something else than expected arrived: the user says whether that is it.
    arrived: Option<Input>,
    note: String,
}

fn is_axis(input: Input) -> bool {
    matches!(input, Input::Axis(_))
}

/// Whether `input` is what `expected` stands for: any way of a whole hat.
fn fits(expected: Input, input: Input) -> bool {
    match (expected, input) {
        (Input::Hat(a), Input::HatDirection(b, _)) => a == b,
        _ => expected == input,
    }
}

impl ButtonTest {
    fn new(shown: &Pictured) -> Self {
        let steps = shown.controls.iter().enumerate().flat_map(|(control, c)| {
            c.parts().into_iter().filter_map(move |part| {
                Some(Step {
                    control,
                    part: part.to_string(),
                    expected: shown.inputs.get(&c.id, part)?,
                })
            })
        });
        Self {
            plugin: shown.id.clone(),
            detector: None,
            steps: steps.collect(),
            found: Vec::new(),
            arrived: None,
            note: String::new(),
        }
    }

    pub(super) fn is_for(&self, plugin: &str) -> bool {
        self.plugin == plugin
    }

    fn step(&self) -> Option<&Step> {
        self.steps.get(self.found.len())
    }

    /// `inputs` were worked at once: the right one goes on to the next control by itself.
    fn worked(&mut self, inputs: &[Input]) {
        let Some(expected) = self.step().map(|s| s.expected) else {
            return;
        };
        if inputs.iter().any(|i| fits(expected, *i)) {
            self.done(Found::Right);
        } else if let Some(other) = (inputs.iter())
            // A hand on a button moves axes too, and a moved lever can press its detent.
            .find(|i| is_axis(**i) == is_axis(expected) && !self.returning(**i))
        {
            self.arrived = Some(*other);
        }
    }

    /// An axis already found right that goes back when the hand lets go.
    fn returning(&self, input: Input) -> bool {
        is_axis(input)
            && (self.steps.iter().zip(&self.found))
                .any(|(s, f)| *f == Found::Right && s.expected == input)
    }

    fn done(&mut self, found: Found) {
        self.arrived = None;
        if self.step().is_some() {
            self.found.push(found);
        }
    }

    fn back(&mut self) {
        if self.arrived.take().is_none() {
            self.found.pop();
        }
    }

    fn count(&self, found: Found) -> usize {
        self.found.iter().filter(|f| **f == found).count()
    }

    /// Only the picture, its controls, the inputs, the note and the program's version.
    fn report(&self, shown: &Pictured) -> String {
        let mut text = format!(
            "Picture `{}`: {} of {} inputs arrived as on the picture\n",
            self.plugin,
            self.count(Found::Right),
            self.steps.len()
        );
        let mut skipped = Vec::new();
        for (step, found) in self.steps.iter().zip(&self.found) {
            let id = &shown.controls[step.control].id;
            let name = if step.part.is_empty() {
                format!("`{id}`")
            } else {
                format!("`{id}` {}", step.part)
            };
            match found {
                Found::Right => {}
                Found::Other(input) => {
                    text += &format!("- {name}: `{input}` arrived, not `{}`\n", step.expected);
                }
                Found::Nothing => {
                    text += &format!("- {name}: nothing arrived, not `{}`\n", step.expected);
                }
                Found::Skipped => skipped.push(name),
            }
        }
        if !skipped.is_empty() {
            text += &format!("- Skipped: {}\n", skipped.join(", "));
        }
        let left = self.steps.len() - self.found.len();
        if left > 0 {
            text += &format!("- Not reached: {left}\n");
        }
        let note = self.note.trim();
        if !note.is_empty() {
            text += &format!("\n{note}\n");
        }
        text + &format!("\nYawbreaker {}\n", crate::VERSION)
    }
}

impl DevicesView {
    /// The button that starts the test of picture `id`'s controller, or stops it.
    pub(super) fn test_button(&mut self, ui: &mut egui::Ui, i18n: &I18n, id: &str, on: bool) {
        let going = self.button_test.as_ref().is_some_and(|t| t.is_for(id));
        let text = format!("{}  {}", icon::CHECK_SQUARE, i18n.tr("btest-start"));
        let button = egui::Button::selectable(going, text);
        if ui
            .add_enabled(on || going, button)
            .on_hover_text(i18n.tr("btest-start-tip"))
            .on_disabled_hover_text(i18n.tr("btest-connect"))
            .clicked()
        {
            self.correction = None;
            let pictures = self.pictures.get_or_insert_with(Default::default);
            let shown = pictures.store.get(id).map(Pictured::of);
            self.button_test = shown.filter(|_| !going).map(|s| ButtonTest::new(&s));
        }
    }

    pub(super) fn test_buttons(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        name: &str,
        shown: &Pictured,
        connected: Option<&DeviceState>,
    ) {
        let Some(mut t) = self.button_test.take() else {
            return;
        };
        match connected {
            Some(state) => {
                let inputs = t
                    .detector
                    .get_or_insert_with(|| Detector::new(state))
                    .poll(state);
                t.worked(&inputs);
            }
            // Plugged in again it starts from what it reads then.
            None => t.detector = None,
        }
        let mut close = false;
        egui::Panel::right("button-test")
            .resizable(true)
            .default_size(360.0)
            .min_size(280.0)
            .frame(style::column(ui))
            .show(ui, |ui| {
                style::steady_scroll(ui, egui::ScrollArea::vertical(), |ui| {
                    close = test_panel(ui, i18n, name, shown, connected.is_some(), &mut t);
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                let control = t.step().map(|s| &shown.controls[s.control]);
                if let Some(c) = control {
                    self.picture_side.clone_from(&c.view);
                }
                let view = shown.view(&self.picture_side).to_string();
                let Some((photo, scale, _)) = self.photo(ui, shown, &view, Sense::hover()) else {
                    return;
                };
                if let Some(c) = control {
                    let at = photo.min + Vec2::from(c.at) * scale;
                    let accent = style::accent(ui);
                    let painter = ui.painter();
                    painter.circle(
                        at,
                        16.0,
                        accent.gamma_multiply(0.25),
                        Stroke::new(3.0_f32, accent),
                    );
                }
            });
        self.button_test = (!close).then_some(t);
    }
}

/// What to press, what arrived and sending the result. `true` when the user is done.
fn test_panel(
    ui: &mut egui::Ui,
    i18n: &I18n,
    name: &str,
    shown: &Pictured,
    connected: bool,
    t: &mut ButtonTest,
) -> bool {
    let warn = ui.visuals().warn_fg_color;
    let label = |step: &Step| {
        let control = picture::control_name(i18n, &shown.controls[step.control]);
        let part = crate::game_view::part_label(i18n, &step.part);
        format!("{control}  {part}").trim_end().to_string()
    };
    ui.add_space(style::SPACE_S);
    ui.heading(i18n.tr("btest-title"));
    let step = t.step().cloned();
    if let Some(step) = &step {
        let of = [
            ("n", (t.found.len() + 1).into()),
            ("total", t.steps.len().into()),
        ];
        ui.label(RichText::new(i18n.trf("btest-progress", &of)).weak());
        ui.add_space(style::SPACE_S);
        ui.label(i18n.tr("btest-press"));
        ui.label(
            RichText::new(label(step))
                .heading()
                .color(style::accent(ui)),
        );
        ui.label(RichText::new(i18n.tr("btest-latched")).weak());
        if !connected {
            ui.colored_label(warn, i18n.tr("btest-connect"));
        }
        ui.add_space(style::SPACE_S);
        if let Some(other) = t.arrived {
            let inputs = [
                ("got", crate::mapping::input_label(i18n, other).into()),
                (
                    "expected",
                    crate::mapping::input_label(i18n, step.expected).into(),
                ),
            ];
            ui.colored_label(warn, i18n.trf("btest-other", &inputs));
            ui.horizontal_wrapped(|ui| {
                if ui.button(i18n.tr("btest-other-yes")).clicked() {
                    t.done(Found::Other(other));
                }
                if ui.button(i18n.tr("btest-other-no")).clicked() {
                    t.arrived = None;
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                if ui.button(i18n.tr("btest-nothing")).clicked() {
                    t.done(Found::Nothing);
                }
                if ui.button(i18n.tr("btest-skip")).clicked() {
                    t.done(Found::Skipped);
                }
            });
        }
    } else {
        ui.label(RichText::new(i18n.tr("btest-finished")).strong());
    }
    if ui
        .add_enabled(
            !t.found.is_empty(),
            egui::Button::new(format!("{}  {}", icon::ARROW_LEFT, i18n.tr("btest-back"))),
        )
        .clicked()
    {
        t.back();
    }
    ui.add_space(style::SPACE_M);
    let right = [("n", t.count(Found::Right).into())];
    ui.label(format!(
        "{}  {}",
        icon::CHECK_CIRCLE,
        i18n.trf("btest-right", &right)
    ));
    for (step, found) in t.steps.iter().zip(&t.found) {
        let what = match found {
            Found::Right | Found::Skipped => continue,
            Found::Other(input) => crate::mapping::input_label(i18n, *input),
            Found::Nothing => i18n.tr("btest-nothing"),
        };
        ui.colored_label(warn, format!("{}  {}: {what}", icon::WARNING, label(step)));
    }
    ui.add_space(style::SPACE_M);
    let note = ui.label(i18n.tr("correct-note"));
    ui.add(
        egui::TextEdit::multiline(&mut t.note)
            .char_limit(NOTE_MAX)
            .desired_rows(3)
            .desired_width(f32::INFINITY),
    )
    .labelled_by(note.id);
    ui.add_space(style::SPACE_M);
    ui.label(RichText::new(i18n.tr("btest-private")).weak());
    let url = issue_url(FORM_KIND, name, t.report(shown));
    let something = t.found.iter().any(|f| *f != Found::Skipped);
    if url.is_none() {
        ui.colored_label(warn, i18n.tr("correct-too-long"));
    }
    let mut close = false;
    ui.horizontal_wrapped(|ui| {
        let send = format!("{}  {}", icon::GITHUB_LOGO, i18n.tr("correct-send"));
        if ui
            .add_enabled(something && url.is_some(), egui::Button::new(send))
            .clicked()
            && let Some(url) = url
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
        close = ui.button(i18n.tr("correct-close")).clicked();
    });
    close
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::*;

    fn x56() -> Pictured {
        let mut view = DevicesView::default();
        let pictures = view.pictures.get_or_insert_with(Default::default);
        Pictured::of(pictures.store.get("logitech-x56-stick").expect("picture"))
    }

    #[test]
    fn what_arrives_is_compared_and_reported_without_the_users_data() {
        let shown = x56();
        let mut t = ButtonTest::new(&shown);
        let total = t.steps.len();
        // The first button: a moved axis is no answer, another button asks.
        t.steps.retain(|s| !is_axis(s.expected));
        let expected = t.steps[0].expected;
        t.worked(&[Input::Axis(1)]);
        assert_eq!((t.found.len(), t.arrived), (0, None));
        t.worked(&[Input::Button(99)]);
        assert_eq!((t.found.len(), t.arrived), (0, Some(Input::Button(99))));
        t.worked(&[expected]);
        assert_eq!(
            (t.found.len(), t.arrived),
            (1, None),
            "the right one after all"
        );
        t.done(Found::Other(Input::Button(99)));
        t.done(Found::Nothing);
        t.done(Found::Skipped);
        t.done(Found::Skipped);
        t.back();
        t.note = "mine".into();
        let report = t.report(&shown);
        assert!(report.contains("1 of"), "{report}");
        assert!(report.contains("`button:99` arrived, not `"), "{report}");
        assert!(report.contains("nothing arrived") && report.contains("- Skipped: `"));
        assert!(report.contains("Not reached: "), "{report}");
        assert!(report.contains("mine") && total > t.steps.len());
        // A stick let go after its step is no answer to the next axis.
        let mut axes = ButtonTest::new(&shown);
        axes.steps.retain(|s| is_axis(s.expected));
        let first = axes.steps[0].expected;
        axes.worked(&[first]);
        axes.worked(&[first]);
        assert_eq!((axes.found.len(), axes.arrived), (1, None));
        // A whole hat takes any of its directions.
        let up = Input::HatDirection(1, gob_devices::Direction::Up);
        assert!(fits(Input::Hat(1), up) && !fits(Input::Hat(2), up));
        // All wrong still fits an address, and the form has the kind.
        t.note.clear();
        t.found = vec![Found::Nothing; t.steps.len()];
        assert!(issue_url(FORM_KIND, "Logitech X56 Stick", t.report(&shown)).is_some());
        let form = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.github/ISSUE_TEMPLATE/3-device-picture.yml"
        );
        assert!(
            std::fs::read_to_string(form)
                .expect("form")
                .contains(FORM_KIND)
        );
    }

    #[test]
    fn pressing_the_right_button_goes_on_by_itself() {
        let shown = x56();
        let mut t = ButtonTest::new(&shown);
        let first = t.steps[0].clone();
        let Input::Button(n) = first.expected else {
            panic!("{first:?}");
        };
        let mut device = DeviceState::new(gob_input::DeviceInfo {
            guid: "x56".into(),
            axes: vec![1, 2, 4, 5, 6],
            buttons: 17,
            hats: 1,
            ..Default::default()
        });
        t.detector = Some(Detector::new(&device));
        device.buttons[usize::from(n) - 1] = true;
        let view = DevicesView {
            button_test: Some(t),
            ..Default::default()
        };
        let i18n = I18n::new(crate::LANGUAGES, None);
        let mut h = Harness::builder()
            .with_size(Vec2::new(1280.0, 900.0))
            .with_accessibility_check(false)
            .with_context_setup(|ctx| crate::style::install_fonts(ctx, false))
            .build_ui_state(
                move |ui, view: &mut DevicesView| {
                    view.test_buttons(ui, &i18n, "X56 Stick", &shown, Some(&device));
                },
                view,
            );
        h.run_steps(3);
        h.get_by_label_contains("2 of ");
        h.get_by_label("Skip").click_accesskit();
        h.run_steps(3);
        h.get_by_label_contains("3 of ");
        let test = h.state().button_test.as_ref().expect("still going");
        assert_eq!(test.found, [Found::Right, Found::Skipped]);
    }
}
