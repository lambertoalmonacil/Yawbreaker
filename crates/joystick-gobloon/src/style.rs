//! Look and feel of Joystick Gobloon: gob-ui's widget kit with the app's palette (goblin green,
//! from the icon), fonts with the system's Chinese and Korean glyphs, the system's light/dark
//! setting, and the few widgets only this app has (output marks, the device eye).

use eframe::egui::{self, Color32, RichText, Vec2};
pub use gob_ui::*;
// Yawbreaker's own look stands in for gob-ui's widgets of the same name.
pub use crate::cockpit::{
    ToolbarItem, column, plate, section, steady_scroll, switch, toolbar_menu,
};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::settings::Theme;

/// Joystick Gobloon's green, the accent of the dark theme (the light one is darker).
pub const DEFAULT_ACCENT: [u8; 3] = [0x8c, 0xc8, 0x2c];

/// The app's colors, light and dark.
const PALETTES: Palettes = Palettes {
    dark: Palette {
        accent: Color32::from_rgb(0x8c, 0xc8, 0x2c),
        panel: Color32::from_rgb(0x1b, 0x1d, 0x22),
        window: Color32::from_rgb(0x23, 0x26, 0x2c),
        faint: Color32::from_rgb(0x2a, 0x2d, 0x34),
    },
    light: Palette {
        accent: Color32::from_rgb(0x6f, 0x9e, 0x1e),
        panel: Color32::from_rgb(0xf4, 0xf5, 0xf7),
        window: Color32::from_rgb(0xff, 0xff, 0xff),
        faint: Color32::from_rgb(0xe8, 0xea, 0xee),
    },
};

/// Fonts at start: the Chinese and Korean ones only when `cjk` (they are tens of megabytes);
/// otherwise they load the first time such text is about to show ([`want_cjk`]).
pub fn install_fonts(ctx: &egui::Context, cjk: bool) {
    CJK_LOADED.store(cjk, Ordering::Relaxed);
    set_fonts(ctx, cjk);
}

fn set_fonts(ctx: &egui::Context, cjk: bool) {
    let mut fonts = egui::FontDefinitions::default();
    crate::cockpit::add_fonts(&mut fonts);
    add_icon_font(&mut fonts);
    if cjk {
        add_cjk_fallbacks(&mut fonts);
    }
    crate::cockpit::add_bold_family(&mut fonts);
    ctx.set_fonts(fonts);
}

static CJK_LOADED: AtomicBool = AtomicBool::new(false);
static CJK_WANTED: AtomicBool = AtomicBool::new(false);

/// Whether `text` has characters egui's own fonts lack and the system's have: Chinese, Japanese,
/// Korean, emojis.
pub fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF
            | 0x2600..=0x27BF | 0x1F300..=0x1FAFF)
    })
}

/// Chinese or Korean text is about to show (the language list, a profile or device with such
/// names): the fonts load before the next frame.
pub fn want_cjk() {
    CJK_WANTED.store(true, Ordering::Relaxed);
}

/// A button's name out of its tooltip: the whole of a short one, else its first phrase or word.
/// `None` when nothing short is in it (a long text in a language without spaces).
pub fn short_name(tooltip: &str) -> Option<&str> {
    const LONGEST: usize = 24;
    let fits = |s: &&str| !s.is_empty() && s.chars().count() <= LONGEST;
    let phrase = tooltip
        .split(['(', ':', ';', ',', '.', '…', '\n', '（', '：', '，', '。'])
        .next()
        .map(str::trim);
    phrase
        .filter(fits)
        .or_else(|| tooltip.split_whitespace().next().filter(fits))
}

/// gob-ui's icon button, with its short name beside the icon while names are shown (Settings).
/// Arrows and carets say what they do by themselves.
pub fn icon_button(ui: &mut egui::Ui, enabled: bool, glyph: &str, tooltip: &str) -> egui::Response {
    let arrow = [icon::CARET_UP, icon::CARET_DOWN, icon::CARET_RIGHT].contains(&glyph);
    let name = short_name(tooltip).filter(|_| !arrow && toolbar_labels(ui.ctx()));
    let tooltip = &crate::glossary::explain(ui.ctx(), tooltip);
    let Some(name) = name else {
        return gob_ui::icon_button(ui, enabled, glyph, tooltip);
    };
    let text = RichText::new(format!("{glyph} {name}"));
    ui.add_enabled(enabled, egui::Button::new(text).frame(false))
        .on_hover_text(tooltip)
        .on_disabled_hover_text(tooltip)
}

/// gob-ui's icon toggle, with its short name like [`icon_button`]. Directions stay arrows.
pub fn icon_toggle(
    ui: &mut egui::Ui,
    selected: bool,
    glyph: &str,
    tooltip: &str,
) -> egui::Response {
    let arrow = (0..8).any(|i| crate::devices_view::hat_glyph(Some(i * 4500)) == glyph);
    let name = short_name(tooltip).filter(|_| !arrow && toolbar_labels(ui.ctx()));
    let tooltip = &crate::glossary::explain(ui.ctx(), tooltip);
    let Some(name) = name else {
        return gob_ui::icon_toggle(ui, selected, glyph, tooltip);
    };
    let mut text = RichText::new(format!("{glyph} {name}"));
    if selected {
        text = text.color(accent(ui));
    }
    ui.add(
        egui::Button::new(text)
            .selected(selected)
            .corner_radius(RADIUS)
            .frame(selected),
    )
    .on_hover_text(tooltip)
}

/// Notes text that may need the Chinese and Korean fonts.
pub fn note_text(text: &str) {
    if !CJK_LOADED.load(Ordering::Relaxed) && has_cjk(text) {
        want_cjk();
    }
}

/// Loads the Chinese and Korean fonts once something asked for them, or such text is typed,
/// pasted or composed (IME) into a field; cheap every frame.
pub fn load_cjk_if_wanted(ctx: &egui::Context) {
    if !CJK_LOADED.load(Ordering::Relaxed) {
        let typed = ctx.input(|i| {
            i.events.iter().any(|e| match e {
                egui::Event::Text(t) | egui::Event::Paste(t) => has_cjk(t),
                egui::Event::Ime(egui::ImeEvent::Commit(t))
                | egui::Event::Ime(egui::ImeEvent::Preedit { text: t, .. }) => has_cjk(t),
                _ => false,
            })
        });
        if typed {
            want_cjk();
        }
    }
    if CJK_WANTED.load(Ordering::Relaxed) && !CJK_LOADED.swap(true, Ordering::Relaxed) {
        set_fonts(ctx, true);
    }
}

/// Lets go of the Chinese and Korean fonts (tens of megabytes) unless `keep` (the program's
/// language needs them); text that needs them loads them again ([`note_text`]). Call it when
/// what asked for them is gone (the language list), not every frame.
pub fn release_cjk(ctx: &egui::Context, keep: bool) {
    if !keep && CJK_LOADED.swap(false, Ordering::Relaxed) {
        CJK_WANTED.store(false, Ordering::Relaxed);
        set_fonts(ctx, false);
    }
}

/// Chinese and Korean glyphs from the system's fonts (`platform::cjk_fonts`), after egui's own
/// fonts.
fn add_cjk_fallbacks(fonts: &mut egui::FontDefinitions) {
    for (name, file) in crate::platform::cjk_fonts() {
        let Ok(bytes) = std::fs::read(&file) else {
            log::warn!(
                "font {} not found: {name} text will show as boxes",
                file.display()
            );
            continue;
        };
        fonts.font_data.insert(
            name.into(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push(name.into());
        }
    }
}

/// The app's palette with the user's accent (`None` = the green) and the theme from the
/// settings; [`Theme::System`] follows the system's light/dark setting, also when it changes
/// while the app runs (see [`follow_system_theme`]).
pub fn apply(ctx: &egui::Context, theme: Theme, accent: Option<[u8; 3]>) {
    let preference = match theme {
        Theme::Light => egui::ThemePreference::Light,
        Theme::Dark => egui::ThemePreference::Dark,
        Theme::System => egui::ThemePreference::System,
    };
    gob_ui::apply(ctx, &palettes(accent), preference);
    crate::cockpit::restyle(ctx);
}

/// The palettes with `accent` as the dark theme's accent and a darker shade of it as the light
/// one's (on white it needs more contrast), as the green has.
fn palettes(accent: Option<[u8; 3]>) -> Palettes {
    let mut palettes = PALETTES;
    if let Some([r, g, b]) = accent {
        palettes.dark.accent = Color32::from_rgb(r, g, b);
        let darker = |c: u8| (f32::from(c) * LIGHT_SHADE).round() as u8;
        palettes.light.accent = Color32::from_rgb(darker(r), darker(g), darker(b));
    }
    palettes
}

/// How much darker the light theme's accent is than the dark theme's.
const LIGHT_SHADE: f32 = 0.8;

/// Where the window library cannot tell the system's light/dark setting (X11, for one), egui
/// uses its fallback theme: set it from the platform's own reading, light when there is none,
/// and keep it up to date.
pub fn follow_system_theme(ctx: &egui::Context) {
    set_system_fallback(ctx, crate::platform::dark_mode());
    let ctx = ctx.clone();
    crate::platform::watch_dark_mode(move |dark| {
        set_system_fallback(&ctx, dark);
        ctx.request_repaint();
    });
}

/// How the loaded profile uses a virtual output (see `output_marks`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputMark {
    Free,
    Used,
    /// Written by several inputs that run together.
    Conflict,
}

/// Fill and ink (text and outline) of a used output: blue once, amber in a conflict. Green
/// stays for "pressed", and blue keeps apart from it with red-green color blindness too.
pub fn mark_colors(ui: &egui::Ui, mark: OutputMark) -> Option<(Color32, Color32)> {
    let dark = ui.visuals().dark_mode;
    let rgb = Color32::from_rgb;
    match (mark, dark) {
        (OutputMark::Free, _) => None,
        (OutputMark::Used, true) => Some((rgb(0x1f, 0x3a, 0x5c), rgb(0x5a, 0xa9, 0xff))),
        (OutputMark::Used, false) => Some((rgb(0xdb, 0xe9, 0xfb), rgb(0x2f, 0x6f, 0xd0))),
        (OutputMark::Conflict, true) => Some((rgb(0x4a, 0x35, 0x10), rgb(0xf0, 0xa5, 0x30))),
        (OutputMark::Conflict, false) => Some((rgb(0xfd, 0xf0, 0xd5), rgb(0xa0, 0x62, 0x10))),
    }
}

/// Output button of a virtual device, colored by `mark`; `count` above 1 is drawn in its
/// top right corner, so the mark does not rely on color alone. Selected (pressed) buttons
/// keep the accent fill and only the outline of the mark.
pub fn output_button(
    ui: &mut egui::Ui,
    label: impl Into<String>,
    size: Vec2,
    selected: bool,
    mark: OutputMark,
    count: usize,
) -> egui::Response {
    let colors = mark_colors(ui, mark);
    let mut text = RichText::new(label);
    if let (Some((_, ink)), false) = (colors, selected) {
        text = text.color(ink);
    }
    let mut button = egui::Button::new(text)
        .selected(selected)
        .corner_radius(RADIUS);
    if let Some((fill, ink)) = colors {
        button = button.stroke(egui::Stroke::new(1.0_f32, ink));
        if !selected {
            button = button.fill(fill);
        }
    }
    // The size is given: three digits must fit in it, or a grid's columns drift apart.
    let padding = std::mem::replace(&mut ui.spacing_mut().button_padding.x, 2.0);
    let r = ui.add_sized(size, button);
    ui.spacing_mut().button_padding.x = padding;
    if let (Some((_, ink)), true) = (colors, count > 1) {
        ui.painter().text(
            r.rect.right_top() + Vec2::new(-3.0, 1.0),
            egui::Align2::RIGHT_TOP,
            count.to_string(),
            egui::FontId::proportional(9.0),
            ink,
        );
    }
    r
}

/// Device eye: closed and red when hidden by HidHide, open and green when visible; gray
/// while device hiding is off as a whole (`active` false).
pub fn eye(ui: &egui::Ui, hidden: bool, active: bool) -> (&'static str, Color32) {
    let glyph = if hidden { icon::EYE_CLOSED } else { icon::EYE };
    let color = match (active, hidden) {
        (false, _) => ui.visuals().weak_text_color(),
        (true, true) => RED,
        (true, false) => accent(ui),
    };
    (glyph, color)
}

/// The Game bindings icon, `size` wide and high around `center`: a gamepad wired to three
/// contacts, drawn here because the icon font has nothing like it.
pub fn game_icon(painter: &egui::Painter, center: egui::Pos2, size: f32, color: Color32) {
    use egui::{Pos2, Rect, Stroke};
    // Drawn on a 24 x 24 grid.
    let unit = size / 24.0;
    let at = |x: f32, y: f32| center + Vec2::new(x - 12.0, y - 12.0) * unit;
    let stroke = Stroke::new((1.6 * unit).max(1.2), color);
    // The gamepad, with its d-pad and two buttons.
    painter.rect_stroke(
        Rect::from_min_max(at(2.0, 12.5), at(22.0, 21.5)),
        4.0 * unit,
        stroke,
        egui::StrokeKind::Middle,
    );
    painter.line_segment([at(5.6, 17.0), at(9.4, 17.0)], stroke);
    painter.line_segment([at(7.5, 15.1), at(7.5, 18.9)], stroke);
    painter.circle_filled(at(15.4, 18.0), 1.1 * unit, color);
    painter.circle_filled(at(18.2, 16.0), 1.1 * unit, color);
    // The wires up to their contacts.
    let wire = |points: &[Pos2], contact: Pos2| {
        painter.add(egui::Shape::line(points.to_vec(), stroke));
        painter.circle_stroke(contact, 1.6 * unit, stroke);
    };
    wire(&[at(12.0, 12.5), at(12.0, 6.6)], at(12.0, 5.0));
    wire(
        &[at(8.0, 12.5), at(8.0, 9.8), at(5.0, 9.8), at(5.0, 5.6)],
        at(5.0, 4.0),
    );
    wire(
        &[at(16.0, 12.5), at(16.0, 9.8), at(19.0, 9.8), at(19.0, 5.6)],
        at(19.0, 4.0),
    );
}

/// Parts of a page one under the other; those that do not fit the height go to the next column.
/// The page still belongs in a scroll area: a small window may not have room for all of them.
pub struct Columns {
    area: egui::Rect,
    id: egui::Id,
    width: f32,
    /// Which column each part goes to, from the heights they had in the last frame.
    places: Vec<usize>,
    /// How far down each column is filled.
    filled: Vec<f32>,
    heights: Vec<f32>,
    before: Vec<f32>,
}

impl Columns {
    const MIN_WIDTH: f32 = 480.0;
    const GAP: f32 = 28.0;
    const BETWEEN: f32 = 18.0;

    /// `room`: the height that is in sight.
    pub fn new(ui: &egui::Ui, salt: &str, room: f32) -> Self {
        let area = ui.available_rect_before_wrap();
        let id = ui.scope_id().with(("columns", salt));
        let count = (((area.width() + Self::GAP) / (Self::MIN_WIDTH + Self::GAP)) as usize).max(1);
        let before: Vec<f32> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        Self {
            area,
            id,
            width: (area.width() + Self::GAP) / count as f32 - Self::GAP,
            places: place(&before, room, count, Self::BETWEEN),
            filled: vec![0.0; count],
            heights: Vec::new(),
            before,
        }
    }

    pub fn add<R>(&mut self, ui: &mut egui::Ui, part: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let n = self.heights.len();
        let column = self.places.get(n).copied().unwrap_or(0);
        let top = match self.filled[column] {
            0.0 => 0.0,
            filled => filled + Self::BETWEEN,
        };
        let at = self.area.min + Vec2::new(column as f32 * (self.width + Self::GAP), top);
        let rect = egui::Rect::from_min_size(at, Vec2::new(self.width, f32::INFINITY));
        let inner = ui.scope_builder(
            egui::UiBuilder::new()
                .id_salt((self.id, n))
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
            part,
        );
        let height = inner.response.rect.height().min(10_000.0);
        if height > 0.0 {
            self.filled[column] = top + height;
        }
        self.heights.push(height);
        inner.inner
    }

    /// Call after the last part.
    pub fn end(self, ui: &mut egui::Ui) {
        if self.heights != self.before {
            ui.data_mut(|d| d.insert_temp(self.id, self.heights));
            ui.ctx().request_discard("columns: heights changed");
        }
    }
}

/// The column of each part: in order, the next one once a column is `room` high. When they are
/// too many for the columns, all columns get longer, by as little as possible.
fn place(heights: &[f32], room: f32, columns: usize, between: f32) -> Vec<usize> {
    let mut limit = room.max(1.0);
    loop {
        let (mut column, mut filled) = (0, 0.0);
        let places: Vec<usize> = heights
            .iter()
            .map(|h| {
                if filled > 0.0 && filled + between + h > limit {
                    column += 1;
                    filled = 0.0;
                }
                filled += if filled > 0.0 { between + h } else { *h };
                column
            })
            .collect();
        if column < columns {
            return places;
        }
        limit += 8.0;
    }
}

#[cfg(test)]
mod accent_tests {
    use super::*;

    #[test]
    fn a_buttons_name_is_the_start_of_its_tooltip() {
        assert_eq!(short_name("Subir"), Some("Subir"));
        assert_eq!(short_name("Copiar (pégalo con el botón)"), Some("Copiar"));
        assert_eq!(
            short_name("Quitar todas las acciones de esta entrada"),
            Some("Quitar")
        );
        assert_eq!(short_name(&"删".repeat(30)), None);
        assert_eq!(short_name(""), None);
    }

    #[test]
    fn default_accent_keeps_the_green() {
        assert_eq!(palettes(None), PALETTES);
        let [r, g, b] = DEFAULT_ACCENT;
        assert_eq!(PALETTES.dark.accent, Color32::from_rgb(r, g, b));
    }

    #[test]
    fn picked_accent_is_darker_in_the_light_theme() {
        let p = palettes(Some([200, 100, 50]));
        assert_eq!(p.dark.accent, Color32::from_rgb(200, 100, 50));
        assert_eq!(p.light.accent, Color32::from_rgb(160, 80, 40));
        assert_eq!(p.dark.panel, PALETTES.dark.panel);
    }
}

#[cfg(test)]
mod columns_tests {
    use super::place;

    #[test]
    fn parts_go_to_the_next_column_only_when_they_do_not_fit() {
        assert_eq!(place(&[100.0, 100.0], 300.0, 3, 10.0), [0, 0]);
        assert_eq!(place(&[100.0, 100.0, 50.0], 205.0, 3, 10.0), [0, 1, 1]);
        // Too much for the window: longer columns, none left out.
        assert_eq!(place(&[100.0; 4], 50.0, 2, 10.0), [0, 0, 1, 1]);
        assert_eq!(place(&[900.0], 50.0, 1, 10.0), [0]);
    }
}
