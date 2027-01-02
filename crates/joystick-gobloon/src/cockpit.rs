//! The look that is Yawbreaker's own, an aircraft cockpit: cut corners, bars with screws, a radar
//! screen with the emblem behind the pages, the page menu, the toolbar's buttons and the switch. It
//! stands apart from gob-ui, whose other widgets take the cut corners from [`CutCorners`].

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Response, Sense, Shape,
    Stroke, StrokeKind, Vec2, pos2, vec2,
};

use crate::style::{SPACE_M, SPACE_S, accent, icon, toolbar_labels};

/// The bold text font's family.
const BOLD: &str = "bold";

/// Height of the bar with the program's name, of the page menu and of the page's tools.
pub const HEADER_HEIGHT: f32 = 44.0;
pub const MENU_HEIGHT: f32 = 34.0;
pub const TOOL_HEIGHT: f32 = 30.0;

/// B612, the font made for cockpit screens, in front of egui's own (which keep the letters it
/// lacks), and its bold cut as a family of its own. Our copy of its files has no characters in
/// the private use area: they stood in the place of the icon font's.
pub fn add_fonts(fonts: &mut egui::FontDefinitions) {
    let mut add = |name: &str, bytes: &'static [u8]| {
        let data = std::sync::Arc::new(egui::FontData::from_static(bytes));
        fonts.font_data.insert(name.into(), data);
    };
    add(
        "b612",
        include_bytes!("../../../assets/fonts/B612-Regular.ttf"),
    );
    add(
        "b612-bold",
        include_bytes!("../../../assets/fonts/B612-Bold.ttf"),
    );
    let text = fonts.families.entry(FontFamily::Proportional).or_default();
    text.insert(0, "b612".into());
}

/// The bold family: once every other font is in, as it falls back to the same ones.
pub fn add_bold_family(fonts: &mut egui::FontDefinitions) {
    let mut names = fonts.families[&FontFamily::Proportional].clone();
    names.insert(0, "b612-bold".into());
    fonts.families.insert(FontFamily::Name(BOLD.into()), names);
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

/// Thin lines around controls and between bars.
pub fn line_color(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x3a, 0x3f, 0x47)
    } else {
        Color32::from_rgb(0xc3, 0xc8, 0xd0)
    }
}

/// Text, and the quieter one of hints and notes.
fn text_colors(dark: bool) -> (Color32, Color32) {
    if dark {
        (
            Color32::from_rgb(0xe0, 0xe4, 0xea),
            Color32::from_rgb(0xae, 0xb6, 0xc2),
        )
    } else {
        (
            Color32::from_rgb(0x20, 0x24, 0x2b),
            Color32::from_rgb(0x4c, 0x54, 0x60),
        )
    }
}

/// What the theme gets on top of gob-ui's: outlined controls and tighter rows.
pub fn restyle(ctx: &egui::Context) {
    // Added once: egui skips a plugin it has.
    ctx.add_plugin(CutCorners);
    for (theme, dark) in [(egui::Theme::Dark, true), (egui::Theme::Light, false)] {
        ctx.style_mut_of(theme, |s| {
            let line = Stroke::new(1.0_f32, line_color(dark));
            let v = &mut s.visuals;
            v.widgets.noninteractive.bg_stroke = line;
            v.widgets.inactive.bg_stroke = line;
            v.window_stroke = line;
            // egui's own grays are hard to read on these backgrounds.
            let (text, weak) = text_colors(dark);
            v.widgets.noninteractive.fg_stroke.color = text;
            v.widgets.inactive.fg_stroke.color = text;
            v.widgets.open.fg_stroke.color = text;
            v.weak_text_color = Some(weak);
            v.disabled_alpha = 0.62;
            // Scroll bars stay in sight: without one, a page that goes on looks cut off.
            s.spacing.scroll.floating_width = 5.0;
            s.spacing.scroll.dormant_handle_opacity = 0.55;
            // Selected controls: green text on a green that stays behind it.
            v.selection.bg_fill = v.selection.stroke.color.gamma_multiply(0.2);
            v.widgets.inactive.weak_bg_fill = if dark {
                Color32::from_rgb(0x2a, 0x2d, 0x34)
            } else {
                Color32::from_rgb(0xe6, 0xe8, 0xec)
            };
            s.text_styles.insert(egui::TextStyle::Heading, bold(17.0));
            s.text_styles
                .insert(egui::TextStyle::Small, FontId::proportional(11.0));
            s.text_styles
                .insert(egui::TextStyle::Body, FontId::proportional(13.0));
            s.text_styles
                .insert(egui::TextStyle::Button, FontId::proportional(13.0));
        });
    }
}

/// Turns the rounded boxes of every widget into boxes with the top left and bottom right corners
/// cut, as they leave for the screen: egui itself only knows round corners.
pub struct CutCorners;

impl egui::Plugin for CutCorners {
    fn debug_name(&self) -> &'static str {
        "cut-corners"
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        for clipped in &mut output.shapes {
            cut(&mut clipped.shape, output.pixels_per_point);
        }
    }
}

fn cut(shape: &mut Shape, pixels_per_point: f32) {
    match shape {
        Shape::Vec(shapes) => shapes.iter_mut().for_each(|s| cut(s, pixels_per_point)),
        Shape::Rect(r) => {
            let CornerRadius { nw, se, .. } = r.corner_radius;
            let side = r.rect.width().min(r.rect.height());
            let radius = f32::from(nw.max(se));
            // Shadows, pictures, small marks and pills keep their shape.
            let plain = r.blur_width == 0.0 && r.brush.is_none() && r.angle == 0.0;
            if !plain || radius < 3.0 || side < 14.0 || radius * 2.0 >= side || !side.is_finite() {
                return;
            }
            use egui::emath::GuiRounding as _;
            let rect = r.rect.round_to_pixels(pixels_per_point);
            let size = |c: u8| f32::from(c).min(side * 0.4);
            let stroke = egui::epaint::PathStroke {
                kind: r.stroke_kind,
                ..r.stroke.into()
            };
            *shape = Shape::Path(egui::epaint::PathShape {
                points: cut_points(rect, size(nw), size(se)),
                closed: true,
                fill: r.fill,
                stroke,
            });
        }
        _ => {}
    }
}

/// `rect` without its top left and bottom right corners, clockwise.
fn cut_points(rect: Rect, top_left: f32, bottom_right: f32) -> Vec<Pos2> {
    let mut points = Vec::with_capacity(6);
    if top_left > 0.0 {
        points.push(rect.left_top() + vec2(0.0, top_left));
        points.push(rect.left_top() + vec2(top_left, 0.0));
    } else {
        points.push(rect.left_top());
    }
    points.push(rect.right_top());
    if bottom_right > 0.0 {
        points.push(rect.right_bottom() - vec2(0.0, bottom_right));
        points.push(rect.right_bottom() - vec2(bottom_right, 0.0));
    } else {
        points.push(rect.right_bottom());
    }
    points.push(rect.left_bottom());
    points
}

/// A soft shade from `top` to `bottom`.
fn shade(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
}

/// A slotted screw; `turn` in radians sets its slot, so that no two look alike.
fn screw(painter: &egui::Painter, center: Pos2, radius: f32, turn: f32, dark: bool) {
    let (body, rim, slot) = if dark {
        (
            Color32::from_rgb(0x3c, 0x41, 0x4a),
            Color32::from_rgb(0x10, 0x11, 0x14),
            Color32::from_rgb(0x14, 0x15, 0x19),
        )
    } else {
        (
            Color32::from_rgb(0xd2, 0xd6, 0xdc),
            Color32::from_rgb(0x98, 0x9e, 0xa8),
            Color32::from_rgb(0x84, 0x8a, 0x95),
        )
    };
    painter.circle(center, radius, body, Stroke::new(1.0_f32, rim));
    // Light from above on its edge.
    painter.circle_filled(
        center - vec2(0.0, radius * 0.35),
        radius * 0.45,
        Color32::from_white_alpha(if dark { 22 } else { 90 }),
    );
    let along = Vec2::angled(turn) * radius * 0.7;
    painter.line_segment([center - along, center + along], Stroke::new(1.4_f32, slot));
}

/// The metal of a bar across the window (behind its contents), with a line under it, or over it
/// for the one at the bottom.
pub fn bar(ui: &egui::Ui, rect: Rect, at_bottom: bool) {
    let painter = ui.ctx().layer_painter(ui.layer_id());
    let dark = ui.visuals().dark_mode;
    let light = Color32::from_white_alpha(if dark { 10 } else { 60 });
    let shadow = Color32::from_black_alpha(if dark { 50 } else { 14 });
    shade(&painter, rect, light, shadow);
    let line = Stroke::new(1.0_f32, line_color(dark));
    let edge = if at_bottom { rect.top() } else { rect.bottom() };
    painter.hline(rect.x_range(), edge, line);
    // A scale along it, like the edge of an instrument.
    let into = if at_bottom { 1.0 } else { -1.0 };
    let marks = (rect.width() / 12.0) as i32;
    for i in 1..marks {
        let x = rect.left() + i as f32 * 12.0;
        let long = if i % 5 == 0 { 5.0 } else { 2.5 };
        painter.line_segment([pos2(x, edge), pos2(x, edge + into * long)], line);
    }
}

/// Screws at both ends of a bar.
pub fn bar_screws(ui: &egui::Ui, rect: Rect) {
    let dark = ui.visuals().dark_mode;
    let y = rect.center().y;
    screw(ui.painter(), pos2(rect.left() + 13.0, y), 5.0, 0.6, dark);
    screw(ui.painter(), pos2(rect.right() - 13.0, y), 5.0, 2.2, dark);
}

/// The direction of a compass bearing in degrees: 0 is up, 90 right.
fn bearing(degrees: f32) -> Vec2 {
    let a = degrees.to_radians();
    vec2(a.sin(), -a.cos())
}

/// Where the sweep rests before a profile ever ran, and how fast it turns (degrees per second).
const SWEEP_REST: f32 = 304.0;
const SWEEP_SPEED: f32 = 45.0;

/// How long each animation takes, in seconds.
const BOOT: f64 = 0.9;
const TURN: f64 = 1.4;
const FLASH: f64 = 0.6;
const PING: f64 = 1.2;
const RIPPLE: f64 = 0.45;
const SLIDE: f64 = 0.18;
const MODE: f64 = 1.6;

/// A moment that never was: its animation is over.
const NEVER: f64 = f64::NEG_INFINITY;

/// What the program shows now; [`animate`] finds what changed.
pub struct Now<'a> {
    pub radar: bool,
    pub animations: bool,
    pub running: bool,
    pub page: usize,
    /// The running profile's mode.
    pub mode: Option<&'a str>,
    /// The id and name of each controller connected.
    pub controllers: Vec<(String, String)>,
}

/// A controller connected, on the radar.
#[derive(Clone, Debug, PartialEq)]
struct Contact {
    id: String,
    name: String,
    since: f64,
}

/// What the pages' background shows and when its animations began (egui's clock), kept in egui's
/// memory: detached windows draw it too.
#[derive(Clone)]
struct Scenery {
    radar: bool,
    sweep: f32,
    /// When `sweep` last moved.
    at: f64,
    running: bool,
    started: f64,
    page: Option<usize>,
    /// How far the page has slid in: 0 to 1.
    slid: f32,
    mode: Option<String>,
    mode_since: f64,
    /// The controller at each of [`CONTACTS`].
    contacts: [Option<Contact>; CONTACTS.len()],
}

impl Default for Scenery {
    fn default() -> Self {
        Self {
            radar: true,
            sweep: SWEEP_REST,
            at: 0.0,
            running: false,
            started: NEVER,
            page: None,
            slid: 1.0,
            mode: None,
            mode_since: NEVER,
            contacts: Default::default(),
        }
    }
}

fn scenery_id() -> egui::Id {
    egui::Id::unique("cockpit-scenery")
}

fn scenery(ctx: &egui::Context) -> Scenery {
    ctx.data(|d| d.get_temp(scenery_id())).unwrap_or_default()
}

/// How much of an animation of `length` seconds has passed: 0 to 1.
fn passed(now: f64, since: f64, length: f64) -> f32 {
    ((now - since) / length).clamp(0.0, 1.0) as f32
}

/// Fast at first, then settling.
pub fn settle(part: f32) -> f32 {
    1.0 - (1.0 - part).powi(3)
}

/// Once per frame: takes over the options of Settings > Appearance, starts the animations of what
/// changed and turns the sweep while a profile runs. Another program in front (a game) gets fewer
/// frames of this window.
pub fn animate(ctx: &egui::Context, show: &Now) {
    let time = if show.animations {
        egui::Style::default().animation_time
    } else {
        0.0
    };
    if ctx.global_style().animation_time != time {
        ctx.all_styles_mut(|s| s.animation_time = time);
    }
    let (now, focused) = ctx.input(|i| (i.time, i.focused));
    let began = if show.animations { now } else { NEVER };
    let turning = show.radar && show.animations && show.running;
    let mut s = scenery(ctx);
    s.radar = show.radar;
    if turning {
        // At most a short step after a pause (window hidden, profile stopped).
        let step = (now - s.at).min(0.15) as f32;
        s.sweep = (s.sweep + step * SWEEP_SPEED) % 360.0;
    }
    // Short steps here too: a page's first frame takes longer, and the slide must not end in it.
    s.slid += ((now - s.at).min(0.034) / SLIDE) as f32;
    s.at = now;
    if show.running && !s.running {
        s.started = began;
    }
    s.running = show.running;
    if s.page.is_some_and(|page| page != show.page) {
        s.slid = 0.0;
    }
    if s.slid > 1.0 || !show.animations {
        s.slid = 1.0;
    }
    s.page = Some(show.page);
    // The mode a profile starts in is no change.
    if s.mode.is_some() && show.mode.is_some() && s.mode.as_deref() != show.mode {
        s.mode_since = began;
    }
    s.mode = show.mode.map(str::to_owned);
    for place in &mut s.contacts {
        place.take_if(|c| !show.controllers.iter().any(|(id, _)| *id == c.id));
    }
    for (id, name) in &show.controllers {
        let mut known = s.contacts.iter_mut().flatten();
        if let Some(contact) = known.find(|c| c.id == *id) {
            // Its picture, fetched meanwhile, may name it better.
            contact.name.clone_from(name);
        } else if let Some(free) = s.contacts.iter_mut().find(|c| c.is_none()) {
            *free = Some(Contact {
                id: id.clone(),
                name: name.clone(),
                since: began,
            });
        }
    }

    let newest = s.contacts.iter().flatten().map(|c| c.since);
    let newest = newest.fold(NEVER, f64::max);
    let moving = show.animations
        && (now - s.started < TURN.max(BOOT)
            || s.slid < 1.0
            || now - s.mode_since < MODE
            || now - newest < PING);
    ctx.data_mut(|d| d.insert_temp(scenery_id(), s));
    if moving && focused {
        // At the screen's own pace.
        ctx.request_repaint();
    } else if moving || turning {
        let pause = if focused { 50 } else { 100 };
        ctx.request_repaint_after(std::time::Duration::from_millis(pause));
    }
}

/// The room for a page's content: right after a change of page it slides in.
pub fn entering(ui: &mut egui::Ui) -> egui::Ui {
    let part = settle(scenery(ui.ctx()).slid);
    let aside = vec2((28.0 * (1.0 - part)).round(), 0.0);
    let room = egui::UiBuilder::new().max_rect(ui.max_rect().translate(aside));
    let mut ui = ui.new_child(room);
    ui.multiply_opacity(0.3 + 0.7 * part);
    ui
}

/// The flash of the button that has just started the profile.
pub fn flash(ui: &egui::Ui, rect: Rect) {
    let now = ui.input(|i| i.time);
    let part = passed(now, scenery(ui.ctx()).started, FLASH);
    if part < 1.0 {
        let left = 1.0 - part;
        let green = accent(ui);
        ui.painter()
            .rect_filled(rect, 4.0, Color32::WHITE.gamma_multiply(0.45 * left * left));
        let edge = Stroke::new(2.0_f32, green.gamma_multiply(left));
        let grown = rect.expand(9.0 * settle(part));
        ui.painter()
            .rect_stroke(grown, 4.0, edge, StrokeKind::Outside);
    }
}

/// A wave from a control's spot as it gets pressed; `reach` = the radius it starts from.
pub fn ripple(
    ui: &egui::Ui,
    painter: &egui::Painter,
    id: egui::Id,
    spot: Pos2,
    reach: f32,
    pressed: bool,
) {
    let ctx = ui.ctx();
    let now = ctx.input(|i| i.time);
    let known: Option<(bool, f64)> = ctx.data(|d| d.get_temp(id));
    // Held since before it was first shown: no press.
    let (was, mut since) = known.unwrap_or((pressed, NEVER));
    if pressed && !was && ui.style().animation_time > 0.0 {
        since = now;
    }
    if known != Some((pressed, since)) {
        ctx.data_mut(|d| d.insert_temp(id, (pressed, since)));
    }
    let part = passed(now, since, RIPPLE);
    if part < 1.0 {
        let color = accent(ui).gamma_multiply(1.0 - part);
        let radius = reach + 26.0 * settle(part);
        painter.circle_stroke(spot, radius, Stroke::new(3.0 - 2.0 * part, color));
        ctx.request_repaint();
    }
}

/// The name of the mode just changed to, large over the page for a moment.
pub fn mode_banner(ui: &egui::Ui) {
    let ctx = ui.ctx();
    let now = ctx.input(|i| i.time);
    let s = scenery(ctx);
    let part = passed(now, s.mode_since, MODE);
    let Some(mode) = s.mode.filter(|_| part < 1.0) else {
        return;
    };
    let light = (part / 0.08).min((1.0 - part) / 0.3).min(1.0);
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("mode-banner"));
    let mut painter = ctx.layer_painter(layer);
    painter.set_opacity(light);
    let green = accent(ui);
    let text = format!("{}  {mode}", icon::STACK);
    let text = painter.layout_no_wrap(text, bold(30.0), green);
    let area = ui.max_rect();
    let rise = 14.0 * (1.0 - settle((part / 0.15).min(1.0)));
    let center = pos2(area.center().x, area.top() + 90.0 + rise);
    let plate = Rect::from_center_size(center, text.size() + vec2(64.0, 30.0));
    painter.rect(
        plate,
        6.0,
        ui.visuals().panel_fill,
        Stroke::new(1.5_f32, green),
        StrokeKind::Inside,
    );
    brackets(&painter, plate.shrink(6.0), green.gamma_multiply(0.6));
    painter.galley(plate.center() - text.size() / 2.0, text, green);
}

/// The background of a page: a radar screen around the emblem in its lower right corner.
pub fn page(ui: &egui::Ui, rect: Rect) {
    let now = ui.input(|i| i.time);
    let scenery = scenery(ui.ctx());
    if !scenery.radar {
        return;
    }
    let painter = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(rect);
    let dark = ui.visuals().dark_mode;
    let green = accent(ui);
    let radius = (rect.height() * 0.27).clamp(90.0, 210.0);
    let center = rect.right_bottom() - Vec2::splat(radius * 1.32);
    radar(&painter, rect, center, radius, green, dark, &scenery, now);
    let glow = if dark { 0.04 } else { 0.07 };
    let back = ui.visuals().panel_fill.lerp_to_gamma(green, glow);
    let turn = passed(now, scenery.started, TURN);
    emblem(&painter, center, radius, green, back, turn);
    brackets(&painter, rect.shrink(6.0), green.gamma_multiply(0.45));
}

/// How bright a contact at `degrees` is: full as the sweep passes, then fading to a rest.
fn contact_light(sweep: f32, degrees: f32) -> f32 {
    let ago = (sweep - degrees).rem_euclid(360.0) / 360.0;
    0.14 + 0.46 * (1.0 - ago).powi(3)
}

/// Where controllers connected show: bearing and distance in rings, apart enough for their names.
const CONTACTS: [(f32, f32); 8] = [
    (288.0, 2.6),
    (322.0, 1.7),
    (302.0, 1.9),
    (275.0, 1.8),
    (346.0, 1.6),
    (300.0, 3.3),
    (315.0, 2.9),
    (276.0, 3.6),
];

/// Range rings, bearings, the sweep with its fading trail and a contact per controller connected
/// with its name under it, like an aircraft's type, over all of `rect`; it lights up from the middle as a profile starts.
#[allow(clippy::too_many_arguments)]
fn radar(
    painter: &egui::Painter,
    rect: Rect,
    center: Pos2,
    radius: f32,
    green: Color32,
    dark: bool,
    scenery: &Scenery,
    now: f64,
) {
    let sweep = scenery.sweep;
    let ink = green.gamma_multiply(if dark { 0.09 } else { 0.2 });
    let line = Stroke::new(1.0_f32, ink);
    let whole = (rect.left_top() - center).length();
    // How far it is lit: everything but the glow ends there.
    let boot = passed(now, scenery.started, BOOT);
    let start = radius * 1.12;
    let reach = start + (whole - start) * settle(boot);

    // The screen glows from the middle.
    let mut glow = egui::Mesh::default();
    glow.colored_vertex(
        center,
        green.gamma_multiply(if dark { 0.045 } else { 0.08 }),
    );
    for i in 0..=48 {
        let edge = center + bearing(i as f32 * 7.5) * whole * 0.8;
        glow.colored_vertex(edge, Color32::TRANSPARENT);
        if i > 0 {
            glow.add_triangle(0, i, i + 1);
        }
    }
    painter.add(glow);
    if boot < 1.0 {
        let front = Stroke::new(3.0_f32, green.gamma_multiply(0.5 * (1.0 - boot)));
        painter.circle_stroke(center, reach, front);
    }

    // The sweep and, behind it, its trail.
    const TRAIL: f32 = 46.0;
    const STEPS: u32 = 24;
    let mut trail = egui::Mesh::default();
    let strongest = if dark { 0.075 } else { 0.13 };
    for i in 0..=STEPS {
        let part = i as f32 / STEPS as f32;
        let color = green.gamma_multiply(strongest * part * part);
        let along = bearing(sweep - TRAIL + TRAIL * part);
        trail.colored_vertex(center + along * radius * 1.12, color);
        trail.colored_vertex(center + along * reach, color);
        if i > 0 {
            let k = i * 2;
            trail.add_triangle(k - 2, k - 1, k);
            trail.add_triangle(k - 1, k, k + 1);
        }
    }
    painter.add(trail);
    let along = bearing(sweep);
    painter.line_segment(
        [center + along * radius * 1.12, center + along * reach],
        Stroke::new(1.5_f32, green.gamma_multiply(0.25)),
    );

    // Bearings every 30 degrees, rings around the emblem's.
    for i in 0..12 {
        let along = bearing(i as f32 * 30.0);
        painter.line_segment(
            [center + along * radius * 1.12, center + along * reach],
            Stroke::new(1.0_f32, ink.gamma_multiply(0.6)),
        );
    }
    let step = radius * 0.72;
    let mut ring = 1;
    while radius + ring as f32 * step < reach {
        let r = radius + ring as f32 * step;
        painter.circle_stroke(center, r, line);
        for i in 0..72 {
            let along = bearing(i as f32 * 5.0);
            let mark = if i % 6 == 0 { 7.0 } else { 3.0 };
            painter.line_segment([center + along * r, center + along * (r - mark)], line);
        }
        if ring == 1 {
            let font = FontId::proportional(9.0);
            let color = green.gamma_multiply(0.32);
            for degrees in [270, 285, 300, 315, 330, 345, 0] {
                let at = center + bearing(degrees as f32 + 1.6) * (r + 8.0);
                let text = format!("{degrees:03}");
                painter.text(at, Align2::CENTER_CENTER, text, font.clone(), color);
            }
        }
        ring += 1;
    }

    // Contacts: brighter the shorter ago the sweep passed them, with a ring as they appear; the
    // first is tracked.
    for (i, (&(degrees, rings), contact)) in CONTACTS.iter().zip(&scenery.contacts).enumerate() {
        let from_center = radius + rings * step;
        let Some(contact) = contact.as_ref().filter(|_| from_center <= reach) else {
            continue;
        };
        let ping = passed(now, contact.since, PING);
        let light = contact_light(sweep, degrees).max(1.0 - ping);
        let at = center + bearing(degrees) * from_center;
        painter.circle_filled(at, 6.0, green.gamma_multiply(light * 0.25));
        painter.circle_filled(at, 2.5, green.gamma_multiply(light));
        if ping < 1.0 {
            let ring = Stroke::new(2.0_f32, green.gamma_multiply(1.0 - ping));
            painter.circle_stroke(at, 4.0 + 40.0 * settle(ping), ring);
        }
        if i == 0 {
            let target = Rect::from_center_size(at, Vec2::splat(24.0));
            brackets(painter, target, green.gamma_multiply(light));
        }
        let color = green.gamma_multiply((light + 0.35).min(1.0));
        let under = at + vec2(0.0, 15.0);
        let font = FontId::proportional(11.0);
        painter.text(under, Align2::CENTER_TOP, tag(&contact.name), font, color);
    }
}

/// A controller's name as a radar writes an aircraft's type: capitals, not too long.
fn tag(name: &str) -> String {
    const LONGEST: usize = 22;
    let name = name.trim();
    let mut tag: String = name.chars().take(LONGEST).collect();
    if name.chars().count() > LONGEST {
        tag.truncate(tag.trim_end().len());
        tag.push('…');
    }
    tag.to_uppercase()
}

/// Four corner marks around `rect`.
pub fn brackets(painter: &egui::Painter, rect: Rect, color: Color32) {
    let arm = (rect.width().min(rect.height()) * 0.3).min(14.0);
    let stroke = Stroke::new(1.5_f32, color);
    for (corner, x, y) in [
        (rect.left_top(), 1.0, 1.0),
        (rect.right_top(), -1.0, 1.0),
        (rect.right_bottom(), -1.0, -1.0),
        (rect.left_bottom(), 1.0, -1.0),
    ] {
        let points = vec![
            corner + vec2(arm * x, 0.0),
            corner,
            corner + vec2(0.0, arm * y),
        ];
        painter.line(points, stroke);
    }
}

/// The app's logo inside the compass ring: its arrow turns around the stick (yaw) and, longer than
/// in the logo, breaks out of the ring. `turn` = how much of its turn around the stick, as a
/// profile starts, it has done; it breaks the ring at the end.
pub fn emblem(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    green: Color32,
    back: Color32,
    turn: f32,
) {
    let out = settle(((turn - 0.6) / 0.4).clamp(0.0, 1.0));
    let dark = back.r() < 128;
    /// Where the arrow breaks the ring.
    const BREAK: f32 = 97.0;
    // Solid colors: its parts overlap.
    let mix = |color: Color32, part: f32| back.lerp_to_gamma(color, part);
    let ring = mix(green, if dark { 0.3 } else { 0.42 });
    let faint = mix(green, if dark { 0.18 } else { 0.28 });
    let bold = mix(green, if dark { 0.38 } else { 0.42 });
    let body = if dark {
        mix(Color32::WHITE, 0.27)
    } else {
        mix(Color32::BLACK, 0.26)
    };
    let at = |degrees: f32, r: f32| center + bearing(degrees) * radius * r;

    // The compass ring with its scale, open where the arrow went through.
    let gap = 13.0 * out;
    let arc = |from: f32, to: f32, r: f32| -> Vec<Pos2> {
        let steps = ((to - from).abs() / 4.0).ceil().max(1.0) as i32;
        (0..=steps)
            .map(|i| at(from + (to - from) * i as f32 / steps as f32, r))
            .collect()
    };
    painter.line(
        arc(BREAK + gap, BREAK + 360.0 - gap, 1.0),
        Stroke::new(2.5_f32, ring),
    );
    for i in 0..72 {
        let degrees = i as f32 * 5.0;
        if (degrees - BREAK).abs() < gap + 2.0 * out {
            continue;
        }
        let long = i % 6 == 0;
        let inner = if long { 0.9 } else { 0.95 };
        let width = if long { 2.0 } else { 1.0 };
        painter.line_segment(
            [at(degrees, inner), at(degrees, 0.985)],
            Stroke::new(width, faint),
        );
    }
    // Its pieces fly off.
    for (degrees, r, tilt, size) in [
        (BREAK - 15.0, 1.09, 20.0, 0.075),
        (BREAK - 9.0, 1.2, -35.0, 0.05),
        (BREAK + 14.0, 1.1, -25.0, 0.07),
        (BREAK + 10.0, 1.23, 40.0, 0.045),
    ] {
        let along = bearing(degrees + 90.0 + tilt) * radius * size * out;
        let middle = at(degrees, 1.0 + (r - 1.0) * out);
        painter.line_segment([middle - along, middle + along], Stroke::new(3.0_f32, ring));
    }

    // From here on in the coordinates of assets/icon/Yawbreaker.svg.
    let scale = radius / 118.0;
    let logo = |x: f32, y: f32| center + vec2(x - 130.0, y - 132.0) * scale;
    // The arrow's path around the stick, from its tail behind it (315) over the left (180) and the
    // front (90) to its tip, wider at the end, out through the ring.
    let ahead = 360.0 * (1.0 - settle(turn));
    let path: Vec<(f32, Pos2)> = (0..=100)
        .map(|i| {
            let degrees = 315.0 - 3.0 * i as f32;
            let t = ((181.0 - degrees) / 166.0).max(0.0);
            let wide = 1.0 + 0.28 * out * t.powi(4);
            let degrees = (degrees + ahead).rem_euclid(360.0);
            let (sin, cos) = degrees.to_radians().sin_cos();
            let at = logo(130.0 + 88.0 * wide * cos, 144.0 + 32.0 * wide * sin);
            (degrees, at)
        })
        .collect();
    let end = path.len() - 1;
    let in_front = |i: usize| path[i].0 <= 180.0;
    let thick = 17.0 * scale;
    let part = |points: &[(f32, f32)], color: Color32| {
        let points = points.iter().map(|&(x, y)| logo(x, y)).collect();
        painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    };

    // The arrow's parts before or behind the stick.
    let arrow = |front: bool| {
        let mut from = 0;
        while from < end {
            let to = (from + 1..end).find(|&i| in_front(i) != in_front(from));
            let to = to.unwrap_or(end);
            if in_front(from) == front {
                let points = path[from..=to].iter().map(|p| p.1).collect();
                painter.line(points, Stroke::new(thick, bold));
            }
            from = to;
        }
        if in_front(0) == front {
            painter.circle_filled(path[0].1, thick / 2.0, bold);
        }
        if in_front(end) == front {
            let tip = path[end].1;
            let along = (tip - path[end - 3].1).normalized();
            let heading = (along + bearing(BREAK - 20.0) * out).normalized() * scale;
            let side = vec2(-heading.y, heading.x);
            let neck = tip - heading * 5.0;
            painter.add(Shape::convex_polygon(
                vec![
                    neck + heading * 50.0,
                    neck + side * 27.0,
                    neck - side * 27.0,
                ],
                bold,
                Stroke::NONE,
            ));
        }
    };
    arrow(false);

    // The stick: its left and right edges from top to bottom, as strips between them.
    let curve = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        (1..=8).map(move |i| {
            let t = i as f32 / 8.0;
            let (p, q, r) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
            (p * a.0 + q * b.0 + r * c.0, p * a.1 + q * b.1 + r * c.1)
        })
    };
    let mut left = vec![(120.0, 40.0)];
    left.extend(curve((120.0, 40.0), (104.0, 40.0), (102.0, 56.0)));
    left.push((98.0, 86.0));
    left.extend(curve((98.0, 86.0), (96.0, 99.0), (105.0, 109.0)));
    left.extend(curve((105.0, 109.0), (111.0, 116.0), (111.0, 126.0)));
    left.push((107.0, 178.0));
    let mut right = vec![(120.0, 40.0), (150.0, 43.0)];
    right.extend(curve((150.0, 43.0), (167.0, 45.0), (166.0, 62.0)));
    right.push((162.0, 88.0));
    right.extend(curve((162.0, 88.0), (160.0, 100.0), (162.0, 114.0)));
    right.push((169.0, 178.0));
    let outline: Vec<Pos2> = left
        .iter()
        .chain(right.iter().rev())
        .map(|&(x, y)| logo(x, y))
        .collect();
    painter.add(Shape::closed_line(
        outline.clone(),
        Stroke::new(16.0 * scale, back),
    ));
    let edge = |line: &[(f32, f32)], y: f32| {
        let i = line.partition_point(|p| p.1 < y).clamp(1, line.len() - 1);
        let (a, b) = (line[i - 1], line[i]);
        let t = (y - a.1) / (b.1 - a.1).max(0.001);
        a.0 + (b.0 - a.0) * t.clamp(0.0, 1.0)
    };
    let mut stick = egui::Mesh::default();
    for i in 0..=69_u32 {
        let y = 40.0 + i as f32 * 2.0;
        stick.colored_vertex(logo(edge(&left, y), y), body);
        stick.colored_vertex(logo(edge(&right, y), y), body);
        if i > 0 {
            let k = i * 2;
            stick.add_triangle(k - 2, k - 1, k);
            stick.add_triangle(k - 1, k, k + 1);
        }
    }
    painter.add(stick);
    // Smooths the strips' edges.
    painter.add(Shape::closed_line(outline, Stroke::new(1.0_f32, body)));
    painter.circle_filled(logo(134.0, 66.0), 10.0 * scale, back);
    let top = [
        (115.0, 30.0),
        (147.0, 30.0),
        (150.0, 33.0),
        (150.0, 40.0),
        (112.0, 37.0),
        (112.0, 33.0),
    ];
    part(&top, bold);
    part(
        &[(84.0, 60.0), (94.0, 61.0), (92.0, 80.0), (81.0, 78.0)],
        bold,
    );
    part(
        &[(81.0, 78.0), (92.0, 80.0), (95.0, 93.0), (87.0, 97.0)],
        bold,
    );
    let base = Rect::from_min_max(logo(73.0, 200.0), logo(191.0, 226.0));
    painter.rect_filled(base, 12.0 * scale, body);

    // A gap between the stick and what passes before it.
    for near in path.split(|p| !(47.0..=133.0).contains(&p.0)) {
        let points = near.iter().map(|p| p.1).collect();
        painter.line(points, Stroke::new(33.0 * scale, back));
    }
    arrow(true);
}

/// A dark instrument plate with a frame, a screw in each corner and a scale along its edges, for
/// what is looked at (a controller's picture).
pub fn plate(ui: &egui::Ui, rect: Rect) {
    let painter = ui.painter();
    let dark = ui.visuals().dark_mode;
    let (fill, ink) = if dark {
        (
            Color32::from_rgb(0x15, 0x17, 0x1b),
            Color32::from_white_alpha(26),
        )
    } else {
        (
            Color32::from_rgb(0xfa, 0xfb, 0xfc),
            Color32::from_black_alpha(40),
        )
    };
    painter.rect(
        rect,
        10.0,
        fill,
        Stroke::new(1.0_f32, line_color(dark)),
        StrokeKind::Inside,
    );
    if rect.width() < 160.0 || rect.height() < 120.0 {
        return;
    }
    let stroke = Stroke::new(1.0_f32, ink);
    let count = |length: f32| ((length / 2.0 - 32.0) / 12.0).max(0.0) as i32;
    let long = |i: i32| if i % 5 == 0 { 7.0 } else { 4.0 };
    let (nx, ny) = (count(rect.width()), count(rect.height()));
    for i in -nx..=nx {
        let x = rect.center().x + i as f32 * 12.0;
        for (y, inward) in [(rect.top() + 3.0, 1.0), (rect.bottom() - 3.0, -1.0)] {
            painter.line_segment([pos2(x, y), pos2(x, y + inward * long(i))], stroke);
        }
    }
    for i in -ny..=ny {
        let y = rect.center().y + i as f32 * 12.0;
        for (x, inward) in [(rect.left() + 3.0, 1.0), (rect.right() - 3.0, -1.0)] {
            painter.line_segment([pos2(x, y), pos2(x + inward * long(i), y)], stroke);
        }
    }
    let inner = rect.shrink(14.0);
    for (at, turn) in [
        (inner.left_top(), 0.4),
        (inner.right_top(), 1.9),
        (inner.right_bottom(), 1.1),
        (inner.left_bottom(), 2.7),
    ] {
        screw(painter, at, 4.5, turn, dark);
    }
}

/// A column beside the page's middle: a little darker than it, the drawing behind shows through.
pub fn column(ui: &egui::Ui) -> egui::Frame {
    let shade = if ui.visuals().dark_mode { 46 } else { 8 };
    egui::Frame::new()
        .fill(Color32::from_black_alpha(shade))
        .inner_margin(egui::Margin::symmetric(8, 6))
}

/// `area` with room for its scroll bar always kept free. egui takes that room only while the bar
/// shows: contents that shrink with the width (pictures) then fit, the bar goes, they grow and no
/// longer fit, and so on every frame.
pub fn steady_scroll<R>(
    ui: &mut egui::Ui,
    area: egui::ScrollArea,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let scroll = &mut ui.spacing_mut().scroll;
    let bar = std::mem::replace(&mut scroll.floating_allocated_width, 0.0);
    let inner = area
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width() - bar);
            add_contents(ui)
        })
        .inner;
    ui.spacing_mut().scroll.floating_allocated_width = bar;
    inner
}

/// Title of a part of a page: small spaced capitals over a thin line that starts green.
pub fn section(ui: &mut egui::Ui, title: &str) {
    let size = vec2(ui.available_width(), 20.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, title));
    let color = ui.visuals().weak_text_color();
    let mut text = spaced(title, bold(11.0), color, 1.5);
    text.wrap = egui::text::TextWrapping::truncate_at_width(rect.width());
    let galley = ui.fonts_mut(|f| f.layout_job(text));
    ui.painter().galley(rect.left_top(), galley, color);
    let y = rect.bottom() - 2.0;
    let line = Stroke::new(1.0_f32, line_color(ui.visuals().dark_mode));
    ui.painter().hline(rect.x_range(), y, line);
    let mark = Stroke::new(2.0_f32, accent(ui));
    ui.painter().hline(
        rect.left()..=(rect.left() + 24.0).min(rect.right()),
        y,
        mark,
    );
    // Three slanted strokes at its end.
    for i in 1..=3 {
        let x = rect.right() - i as f32 * 6.0;
        let stroke = [pos2(x, y - 4.0), pos2(x + 4.0, y - 11.0)];
        ui.painter()
            .line_segment(stroke, Stroke::new(2.0_f32, accent(ui).gamma_multiply(0.5)));
    }
}

/// `text` in capitals with room between them.
fn spaced(text: &str, font: FontId, color: Color32, spacing: f32) -> egui::text::LayoutJob {
    let format = egui::TextFormat {
        extra_letter_spacing: spacing,
        ..egui::TextFormat::simple(font, color)
    };
    egui::text::LayoutJob::single_section(text.to_uppercase(), format)
}

fn layout(ui: &egui::Ui, job: egui::text::LayoutJob) -> std::sync::Arc<egui::Galley> {
    ui.fonts_mut(|f| f.layout_job(job))
}

/// The program's name in the header.
pub fn title(ui: &mut egui::Ui, text: &str) {
    let color = ui.visuals().strong_text_color();
    let galley = layout(ui, spaced(text, bold(17.0), color, 3.0));
    ui.add(egui::Label::new(galley).selectable(false));
}

/// An entry of the page menu.
pub struct MenuEntry<'a> {
    /// Empty: `paint_icon` draws it.
    pub glyph: &'a str,
    pub label: String,
    pub tip: String,
    pub selected: bool,
}

const MENU_ICON: f32 = 16.0;

/// The pages side by side, the shown one lit with a green line under it. Icons go first when the
/// window is too narrow for icons and names, then the letters get smaller. Returns the entry
/// clicked.
pub fn menu(
    ui: &mut egui::Ui,
    entries: &[MenuEntry],
    names: bool,
    paint_icon: impl Fn(&egui::Painter, Pos2, f32, Color32),
) -> Option<usize> {
    let measure = |ui: &egui::Ui, size: f32| -> Vec<f32> {
        entries
            .iter()
            .map(|e| {
                layout(ui, spaced(&e.label, bold(size), Color32::WHITE, 0.6))
                    .size()
                    .x
            })
            .collect()
    };
    let room = ui.available_width();
    let mut font = 12.0;
    let mut widths = measure(ui, font);
    let icon_room = MENU_ICON + 7.0;
    let needs = |widths: &[f32], icon: f32| {
        widths.iter().sum::<f32>() + widths.len() as f32 * (icon + 2.0 * SPACE_M)
    };
    let icons = !names || needs(&widths, icon_room) <= room;
    if names && !icons && needs(&widths, 0.0) > room {
        font = 10.5;
        widths = measure(ui, font);
    }
    let mut clicked = None;
    ui.spacing_mut().item_spacing.x = 0.0;
    for (i, (entry, text_width)) in entries.iter().zip(widths).enumerate() {
        let content = match (icons, names) {
            (true, true) => icon_room + text_width,
            (true, false) => MENU_ICON + SPACE_M,
            _ => text_width,
        };
        let size = vec2(content + 2.0 * SPACE_M, MENU_HEIGHT);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, entry.selected, &entry.label)
        });
        crate::tutorial::mark(ui, &entry.label, rect);
        let lit = entry.selected || response.hovered() || response.has_focus();
        let color = if entry.selected {
            accent(ui)
        } else if lit {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };
        let painter = ui.painter();
        if entry.selected {
            let glow = accent(ui);
            shade(
                painter,
                rect,
                glow.gamma_multiply(0.02),
                glow.gamma_multiply(0.22),
            );
            let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 3.0), rect.max);
            painter.rect_filled(foot, 0.0, glow);
        } else if lit {
            painter.rect_filled(rect, 0.0, Color32::from_white_alpha(10));
        }
        let mut x = rect.left() + SPACE_M;
        if icons {
            let width = if names { MENU_ICON } else { content };
            let at = pos2(x + width / 2.0, rect.center().y);
            if entry.glyph.is_empty() {
                paint_icon(painter, at, MENU_ICON + 3.0, color);
            } else {
                let font = FontId::proportional(MENU_ICON);
                painter.text(at, Align2::CENTER_CENTER, entry.glyph, font, color);
            }
            x += icon_room;
        }
        if names {
            let galley = layout(ui, spaced(&entry.label, bold(font), color, 0.6));
            let y = rect.center().y - galley.size().y / 2.0;
            ui.painter().galley(pos2(x, y), galley, color);
        }
        if response.on_hover_text(&entry.tip).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A button of a toolbar: an icon with its name in capitals beside it while
/// [`toolbar_labels`] is on (else the tooltip says it). With [`Self::selected`] it is a toggle,
/// with [`Self::main`] the bar's big one.
pub struct ToolbarItem<'a> {
    glyph: &'a str,
    badge: Option<&'a str>,
    label: &'a str,
    tooltip: &'a str,
    enabled: bool,
    selected: Option<bool>,
    main: bool,
}

impl<'a> ToolbarItem<'a> {
    pub fn new(glyph: &'a str, label: &'a str, tooltip: &'a str) -> Self {
        Self {
            glyph,
            badge: None,
            label,
            tooltip,
            enabled: true,
            selected: None,
            main: false,
        }
    }

    /// A small glyph beside the icon (a plus for "add", a minus for "remove").
    pub fn badge(mut self, badge: &'a str) -> Self {
        self.badge = Some(badge);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// A toggle, on or off.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Filled with the accent while it waits to be pressed, always with its name.
    pub fn main(mut self) -> Self {
        self.main = true;
        self
    }

    pub fn show(self, ui: &mut egui::Ui) -> Response {
        let on = self.selected.unwrap_or(false);
        let accent = accent(ui);
        let named = !self.label.is_empty() && (self.main || toolbar_labels(ui.ctx()));
        let (icon_size, text_size) = if self.main {
            (17.0, 13.0)
        } else {
            (16.0, 11.5)
        };
        let job = |color| spaced(self.label, bold(text_size), color, 0.5);
        let text_width = if named {
            layout(ui, job(Color32::WHITE)).size().x + 6.0
        } else {
            0.0
        };
        let badge_width = if self.badge.is_some() { 9.0 } else { 0.0 };
        let pad = if self.main { SPACE_M + 4.0 } else { SPACE_S };
        let size = vec2(
            pad * 2.0 + icon_size + badge_width + text_width,
            TOOL_HEIGHT,
        );
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        crate::tutorial::mark(ui, self.label, rect);
        response.widget_info(|| {
            let name = if self.label.is_empty() {
                self.tooltip
            } else {
                self.label
            };
            egui::WidgetInfo::selected(egui::Role::Button, self.enabled, on, name)
        });
        if ui.is_rect_visible(rect) {
            let visuals = ui.visuals();
            let lit = self.enabled && (response.hovered() || response.has_focus());
            let line = Stroke::new(1.0_f32, line_color(visuals.dark_mode));
            let (fill, stroke, ink) = if !self.enabled {
                let faded = visuals.weak_text_color().gamma_multiply(0.7);
                let edge = if self.main { line } else { Stroke::NONE };
                (Color32::TRANSPARENT, edge, faded)
            } else if self.main && !on {
                let fill = if lit {
                    accent.gamma_multiply(0.85)
                } else {
                    accent
                };
                (fill, Stroke::NONE, Color32::from_rgb(0x12, 0x16, 0x0a))
            } else if on {
                let fill = accent.gamma_multiply(if lit { 0.28 } else { 0.18 });
                (fill, Stroke::new(1.0_f32, accent), accent)
            } else if lit {
                let ink = visuals.strong_text_color();
                (visuals.widgets.inactive.weak_bg_fill, line, ink)
            } else {
                (Color32::TRANSPARENT, Stroke::NONE, visuals.text_color())
            };
            let painter = ui.painter();
            painter.rect(rect, 8.0, fill, stroke, StrokeKind::Inside);
            let y = rect.center().y;
            let mut x = rect.left() + pad;
            painter.text(
                pos2(x + icon_size / 2.0, y),
                Align2::CENTER_CENTER,
                self.glyph,
                FontId::proportional(icon_size),
                ink,
            );
            x += icon_size;
            if let Some(badge) = self.badge {
                painter.text(
                    pos2(x + 4.0, y - 5.0),
                    Align2::CENTER_CENTER,
                    badge,
                    FontId::proportional(9.0),
                    ink,
                );
                x += badge_width;
            }
            if named {
                let galley = layout(ui, job(ink));
                let at = pos2(x + 6.0, y - galley.size().y / 2.0);
                ui.painter().galley(at, galley, ink);
            }
        }
        // Why it cannot be used now, too (a disabled button says nothing otherwise).
        let tooltip = crate::glossary::explain(ui.ctx(), self.tooltip);
        response.on_hover_text(tooltip)
    }
}

/// Toolbar button that opens a menu below it.
pub fn toolbar_menu<R>(
    ui: &mut egui::Ui,
    item: ToolbarItem<'_>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let response = item.show(ui);
    egui::Popup::menu(&response)
        .show(add_contents)
        .map(|inner| inner.inner)
}

/// The arrow at the end of the page menu that shows or hides the pages' names.
pub fn menu_expander(ui: &mut egui::Ui, names: bool, tooltip: &str) -> Response {
    let glyph = if names {
        icon::CARET_DOUBLE_LEFT
    } else {
        icon::CARET_DOUBLE_RIGHT
    };
    ui.add(egui::Button::new(glyph).frame(false))
        .on_hover_text(tooltip)
}

/// A square warning light of the cockpit, glowing while `on`.
pub fn lamp(ui: &mut egui::Ui, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
    let light = Rect::from_center_size(rect.center(), Vec2::splat(9.0));
    let dark = ui.visuals().dark_mode;
    let painter = ui.painter();
    if on {
        painter.rect_filled(light.expand(3.0), 2.0, accent(ui).gamma_multiply(0.3));
        painter.rect_filled(light, 0.0, accent(ui));
    } else {
        let off = ui.visuals().widgets.inactive.weak_bg_fill;
        let edge = Stroke::new(1.0_f32, line_color(dark));
        painter.rect(light, 0.0, off, edge, StrokeKind::Inside);
    }
    response
}

/// Toggle switch with an optional caption, used instead of checkboxes: a lever that slides in a
/// slot, `ui.add(switch(&mut on, "caption"))`.
pub fn switch<'a>(on: &'a mut bool, text: impl Into<egui::WidgetText>) -> impl egui::Widget + 'a {
    let text = text.into();
    move |ui: &mut egui::Ui| {
        let row = ui.spacing().interact_size.y;
        let slot = vec2(36.0, 18.0);
        let gap = ui.spacing().icon_spacing * 2.0;
        let galley = (!text.is_empty()).then(|| {
            let wrap = ui.available_width() - slot.x - gap;
            text.into_galley(ui, None, wrap, egui::TextStyle::Button)
        });
        let width = slot.x + galley.as_ref().map_or(0.0, |g| gap + g.size().x);
        let height = galley.as_ref().map_or(row, |g| g.size().y.max(row));
        let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        if response.clicked() {
            *on = !*on;
            response.mark_changed();
        }
        if let Some(galley) = &galley {
            crate::tutorial::mark(ui, galley.text(), rect);
        }
        let checked = *on;
        response.widget_info(|| {
            let name = galley.as_ref().map_or("", |g| g.text());
            egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), checked, name)
        });
        if ui.is_rect_visible(rect) {
            let t = ui.ctx().animate_bool_responsive(response.id, checked);
            let visuals = ui.style().interact(&response);
            let slot = Rect::from_min_size(pos2(rect.left(), rect.center().y - slot.y / 2.0), slot);
            let lit = accent(ui).gamma_multiply(if ui.is_enabled() { 1.0 } else { 0.5 });
            let (fill, stroke, lever) = if checked {
                (lit.gamma_multiply(0.25), Stroke::new(1.0_f32, lit), lit)
            } else {
                let fill = ui.visuals().extreme_bg_color;
                (fill, visuals.bg_stroke, ui.visuals().weak_text_color())
            };
            let painter = ui.painter();
            painter.rect(slot, 4.0, fill, stroke, StrokeKind::Inside);
            let half = vec2(7.0, 6.0);
            let x = egui::lerp(
                (slot.left() + 3.0 + half.x)..=(slot.right() - 3.0 - half.x),
                t,
            );
            let knob = Rect::from_center_size(pos2(x, slot.center().y), half * 2.0);
            painter.rect_filled(knob, 1.0, lever);
            // The grip on the lever.
            let grip = Stroke::new(1.0_f32, Color32::from_black_alpha(110));
            for dx in [-2.0, 2.0] {
                painter.vline(x + dx, knob.shrink(3.0).y_range(), grip);
            }
            if let Some(galley) = galley {
                let at = pos2(slot.right() + gap, rect.center().y - galley.size().y / 2.0);
                painter.galley(at, galley, visuals.text_color());
            }
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(size: Vec2, radius: f32) -> Shape {
        Shape::rect_filled(
            Rect::from_min_size(Pos2::ZERO, size),
            radius,
            Color32::WHITE,
        )
    }

    #[test]
    fn rounded_boxes_get_cut_corners_and_small_marks_and_pills_stay() {
        let mut button = Shape::Vec(vec![rect(vec2(80.0, 26.0), 8.0)]);
        cut(&mut button, 1.0);
        let Shape::Vec(inside) = &button else {
            panic!("the group stays a group");
        };
        let Shape::Path(path) = &inside[0] else {
            panic!("a rounded box becomes a cut one");
        };
        assert_eq!(path.points.len(), 6);
        assert!(!path.points.contains(&Pos2::ZERO));
        assert!(path.points.contains(&pos2(80.0, 0.0)));

        for mut kept in [
            rect(vec2(80.0, 26.0), 0.0),
            rect(vec2(8.0, 8.0), 4.0),
            rect(vec2(40.0, 20.0), 10.0),
        ] {
            cut(&mut kept, 1.0);
            assert!(matches!(kept, Shape::Rect(_)));
        }
    }

    /// WCAG's contrast ratio.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let c = egui::Rgba::from(c);
            0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b() + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn texts_read_well_on_every_background() {
        let ctx = egui::Context::default();
        crate::style::apply(&ctx, crate::settings::Theme::Dark, None);
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let v = ctx.style_of(theme).visuals.clone();
            let button = v.widgets.inactive.weak_bg_fill;
            for back in [v.panel_fill, v.window_fill, v.faint_bg_color, button] {
                assert!(contrast(v.text_color(), back) > 7.0, "{theme:?} {back:?}");
                let weak = contrast(v.weak_text_color(), back);
                assert!(weak > 5.5, "{theme:?} {back:?}: {weak}");
            }
        }
    }

    #[test]
    fn the_sweep_turns_only_while_a_profile_runs_and_when_wanted() {
        let ctx = egui::Context::default();
        let sweep = |time: f64, radar: bool, animations: bool, running: bool| {
            let show = Now {
                radar,
                animations,
                running,
                ..still()
            };
            frame(&ctx, time, &show).sweep
        };
        assert_eq!(sweep(1.0, true, true, false), SWEEP_REST);
        assert_eq!(sweep(1.1, true, false, true), SWEEP_REST);
        assert_eq!(sweep(1.2, false, true, true), SWEEP_REST);
        let turned = sweep(1.3, true, true, true);
        assert!((turned - SWEEP_REST - 0.1 * SWEEP_SPEED).abs() < 0.01);
        // A long pause is no jump.
        assert!(sweep(60.0, true, true, true) - turned < 10.0);
        assert!(contact_light(300.0, 299.0) > contact_light(300.0, 200.0));
        assert!(contact_light(300.0, 200.0) > contact_light(300.0, 301.0));
    }

    fn still<'a>() -> Now<'a> {
        Now {
            radar: true,
            animations: true,
            running: false,
            page: 0,
            mode: None,
            controllers: Vec::new(),
        }
    }

    fn frame(ctx: &egui::Context, time: f64, show: &Now) -> Scenery {
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            animate(ui.ctx(), show);
            page(ui, ui.max_rect());
            entering(ui).label("page");
            mode_banner(ui);
        })
        .textures_delta
        .clear();
        scenery(ctx)
    }

    fn named(id: &str) -> (String, String) {
        (id.into(), format!("Stick {id}"))
    }

    fn contact(id: &str, since: f64) -> Option<Contact> {
        let (id, name) = named(id);
        Some(Contact { id, name, since })
    }

    #[test]
    fn names_on_the_radar_are_short_capitals() {
        assert_eq!(tag(" X56 Stick "), "X56 STICK");
        assert_eq!(
            tag("Contrôleur très long avec un nom sans fin"),
            "CONTRÔLEUR TRÈS LONG A…"
        );
    }

    #[test]
    fn every_controller_has_its_name_under_its_contact() {
        let names = [
            "X56 Stick",
            "X56 Throttle",
            "T.16000M",
            "G29 Driving Force",
            "Extreme 3D Pro",
            "HOTAS Warthog Throttle",
            "MFD Cougar",
            "Flight Yoke System",
        ];
        for size in [
            vec2(1100.0, 560.0),
            vec2(1500.0, 700.0),
            vec2(2540.0, 1250.0),
        ] {
            let ctx = egui::Context::default();
            crate::style::install_fonts(&ctx, false);
            let show = Now {
                animations: false,
                controllers: names.map(|n| (n.into(), n.into())).to_vec(),
                ..still()
            };
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                animate(ui.ctx(), &show);
                page(ui, screen);
            });
            output.textures_delta.clear();
            let labels: Vec<(String, Rect)> = (output.shapes.iter())
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) => Some((t.galley.text().into(), t.visual_bounding_rect())),
                    _ => None,
                })
                .collect();
            for name in names {
                let (_, at) = labels.iter().find(|l| l.0 == tag(name)).expect(name);
                assert!(screen.contains_rect(*at), "{name} {at:?} in {size}");
                let over = labels
                    .iter()
                    .find(|l| l.0 != tag(name) && l.1.intersects(*at));
                assert!(over.is_none(), "{name} {at:?} under {over:?} in {size}");
            }
        }
    }

    #[test]
    fn what_changes_is_animated_only_when_wanted() {
        for animations in [true, false] {
            let ctx = egui::Context::default();
            crate::style::install_fonts(&ctx, false);
            let mut show = Now {
                animations,
                ..still()
            };
            let when = |time: f64| if animations { time } else { NEVER };
            let s = frame(&ctx, 1.0, &show);
            assert_eq!((s.started, s.slid, s.mode_since), (NEVER, 1.0, NEVER));
            show.running = true;
            show.mode = Some("Default");
            show.controllers = vec![named("a"), named("b")];
            let s = frame(&ctx, 2.0, &show);
            assert_eq!((s.started, s.mode_since), (when(2.0), NEVER));
            assert_eq!(s.contacts[1], contact("b", when(2.0)));
            show.mode = Some("Landing");
            show.page = 3;
            show.controllers = vec![named("b"), named("c")];
            let s = frame(&ctx, 2.5, &show);
            let slid = if animations { 0.0 } else { 1.0 };
            assert_eq!((s.started, s.slid), (when(2.0), slid));
            assert_eq!(s.mode_since, when(2.5));
            // "b" stays where it was, "c" takes the place "a" left.
            assert_eq!(s.contacts[0], contact("c", when(2.5)));
            assert_eq!(s.contacts[1], contact("b", when(2.0)));
            // The first frame took long: the slide still shows.
            assert!(frame(&ctx, 3.5, &show).slid < 0.2 || !animations);
            for i in 0..20 {
                frame(&ctx, 3.6 + f64::from(i) * 0.016, &show);
            }
            assert_eq!(scenery(&ctx).slid, 1.0);
        }
    }

    #[test]
    fn a_press_makes_one_wave_unless_already_held() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("control");
        let since = |time: f64, pressed: bool| {
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                ripple(ui, ui.painter(), id, Pos2::ZERO, 7.0, pressed);
            })
            .textures_delta
            .clear();
            ctx.data(|d| d.get_temp::<(bool, f64)>(id)).unwrap().1
        };
        assert_eq!(since(1.0, true), NEVER, "held before it was shown");
        assert_eq!(since(2.0, false), NEVER);
        assert_eq!(since(3.0, true), 3.0);
        assert_eq!(since(3.2, true), 3.0);
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        since(4.0, false);
        assert_eq!(since(5.0, true), 3.0, "animations off");
    }

    #[test]
    fn a_picture_that_nearly_fits_does_not_flicker() {
        use std::{cell::RefCell, rc::Rc};
        let widths = Rc::new(RefCell::new(Vec::new()));
        let seen = widths.clone();
        let mut h = egui_kittest::Harness::builder()
            .with_size(vec2(400.0, 300.0))
            .with_context_setup(|ctx| {
                crate::style::install_fonts(ctx, false);
                crate::style::apply(ctx, crate::settings::Theme::Dark, None);
            })
            .build_ui(move |ui| {
                // As high as wide allows: too high only at the full width.
                let bar = ui.spacing().scroll.floating_allocated_width;
                let shape = (ui.available_height() + 2.0) / ui.available_width();
                let area = egui::ScrollArea::vertical().auto_shrink(false);
                steady_scroll(ui, area, |ui| {
                    let width = ui.available_width();
                    seen.borrow_mut().push(width);
                    ui.allocate_space(vec2(width, (width + bar) * shape));
                });
            });
        h.run_steps(8);
        let widths = widths.borrow();
        assert!(widths.iter().all(|w| *w == widths[0]), "{widths:?}");
    }

    #[test]
    fn the_text_font_hides_no_icon() {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::empty();
        fonts.families.insert(FontFamily::Proportional, Vec::new());
        crate::style::add_icon_font(&mut fonts);
        add_fonts(&mut fonts);
        add_bold_family(&mut fonts);
        let icons = FontFamily::Name("icons".into());
        fonts
            .families
            .insert(icons.clone(), vec!["phosphor".into()]);
        ctx.set_fonts(fonts);
        ctx.run_ui(Default::default(), |_| {})
            .textures_delta
            .clear();
        let icon = FontId::new(100.0, icons);
        ctx.fonts_mut(|f| {
            for c in ('\u{E000}'..='\u{F8FF}')
                .filter(|&c| f.has_glyph(&icon, c))
                .collect::<Vec<_>>()
            {
                let width = f.glyph_width(&icon, c);
                assert_eq!(
                    f.glyph_width(&FontId::proportional(100.0), c),
                    width,
                    "{c:?}"
                );
                assert_eq!(f.glyph_width(&bold(100.0), c), width, "bold {c:?}");
            }
        });
    }
}
