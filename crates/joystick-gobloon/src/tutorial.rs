//! The guided tours: one over the whole program, offered after the welcome, and some for each
//! page. The rest of the window dims, the logo's arrow flies out of its ring to the part talked
//! about and the card beside it explains it. What to point at is found by the text on screen, as
//! in `glossary`; parts without one of their own call [`mark`].

mod demo;
mod steps;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::{
    self, Align, Color32, CornerRadius, Id, Layout, Pos2, Rect, RichText, Shape, Stroke,
    StrokeKind, Vec2, pos2, vec2,
};
use gob_i18n::I18n;

use crate::cockpit;
use crate::style::{self, icon};
pub use demo::Demo;
pub use steps::{Scene, TOURS, Tour};

/// The logo beside the card, and in the middle of a card that points at nothing.
const EMBLEM: f32 = 40.0;
const BIG_EMBLEM: f32 = 84.0;
const CARD_WIDTH: f32 = 400.0;
/// Seconds: the focus flies to the next part, the arrow leaves the ring and grows.
const FLY: f64 = 0.45;
const ARROW_FROM: f64 = 0.3;
const ARROW: f64 = 0.45;

/// Where the parts named by [`mark`] are in this frame; there while a tour runs.
#[derive(Clone, Default)]
struct Marks(Arc<HashMap<String, Rect>>);

fn marks_id() -> Id {
    Id::unique("tutorial-marks")
}

fn wanted_id() -> Id {
    Id::unique("tutorial-wanted")
}

/// Says where the part `name` is ("@..." or the text on it, as [`plain`] makes it); scrolls to it
/// when the tour has just come to it. Costs nothing while no tour runs.
pub fn mark(ui: &egui::Ui, name: &str, rect: Rect) {
    let ctx = ui.ctx();
    let Some(Marks(mut marks)) = ctx.data(|d| d.get_temp(marks_id())) else {
        return;
    };
    let name = if name.starts_with('@') {
        name.to_owned()
    } else {
        plain(name)
    };
    // The first of several alike (one per axis, per card) is the one meant.
    if marks.contains_key(&name) {
        return;
    }
    let wanted: Option<Arc<Vec<String>>> = ctx.data(|d| d.get_temp(wanted_id()));
    if wanted.is_some_and(|w| w.contains(&name)) && !ui.clip_rect().contains_rect(rect) {
        ui.scroll_to_rect(rect, Some(Align::Center));
    }
    let rect = rect.intersect(ui.clip_rect());
    Arc::make_mut(&mut marks).insert(name, rect);
    ctx.data_mut(|d| d.insert_temp(marks_id(), Marks(marks)));
}

/// Whether a tour runs: the program then shows the names the tour talks about.
pub fn running(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Marks>(marks_id())).is_some()
}

/// Lower case, without the icon, colon or dots around it.
fn plain(text: &str) -> String {
    text.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// What the user chose on the card.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Go {
    Back,
    Next,
    Close,
}

pub struct Tutorial {
    tour: &'static Tour,
    /// The steps of the tour that this mode shows.
    steps: Vec<&'static steps::Step>,
    at: usize,
    /// When this step began (egui's clock), `None` before its first frame.
    since: Option<f64>,
    /// What was lit and where the card was when the step began.
    from: (Option<Rect>, Option<Rect>),
    lit: Option<Rect>,
    card: Option<Rect>,
    size: Vec2,
    pub demo: Demo,
    #[cfg(debug_assertions)]
    walk: bool,
}

impl Tutorial {
    pub fn new(tour: &'static Tour, advanced: bool) -> Self {
        Self {
            tour,
            steps: (tour.steps.iter())
                .filter(|s| advanced || !s.advanced)
                .collect(),
            at: 0,
            since: None,
            from: (None, None),
            lit: None,
            card: None,
            size: vec2(CARD_WIDTH, 220.0),
            demo: Demo::new(),
            #[cfg(debug_assertions)]
            walk: false,
        }
    }

    /// Debug builds: a later step, for screenshot checks; `walk` = goes through all tours by
    /// itself and says what it does not find.
    #[cfg(debug_assertions)]
    pub fn jump(&mut self, step: usize, walk: bool) {
        self.at = step.min(self.steps.len() - 1);
        self.walk = walk;
    }

    #[cfg(debug_assertions)]
    fn walk_on(&mut self, t: f64, found: bool) -> bool {
        if !self.walk || t < 0.5 {
            return false;
        }
        let step = self.steps[self.at];
        if !found && !step.at.is_empty() {
            eprintln!("not found: {} {} {:?}", self.tour.name, self.at, step.at);
        }
        if self.go(Go::Next) {
            let advanced = std::env::var("JOYSTICK_GOBLOON_TAB").as_deref() != Ok("simple");
            let mut left = TOURS
                .iter()
                .skip_while(|t| !std::ptr::eq(*t, self.tour))
                .skip(1);
            let Some(tour) = left.find(|t| advanced || !t.advanced) else {
                eprintln!("walked through all");
                return true;
            };
            *self = Self::new(tour, advanced);
            self.walk = true;
        }
        false
    }

    /// What the program has to show for this step.
    pub fn scene(&self) -> Scene {
        // The last one named holds until another is.
        (self.steps[..=self.at].iter().rev())
            .find_map(|s| s.scene)
            .unwrap_or(Scene::Page(self.tour.page))
    }

    /// Before the window is drawn: takes this frame's marks.
    pub fn begin(&self, ctx: &egui::Context, i18n: &I18n) {
        let names: Vec<String> = (self.steps[self.at].at.iter())
            .flat_map(|key| names(key, i18n))
            .collect();
        ctx.data_mut(|d| {
            d.insert_temp(marks_id(), Marks::default());
            d.insert_temp(wanted_id(), Arc::new(names));
        });
    }

    /// No tour runs any more: nothing collects marks.
    pub fn end(ctx: &egui::Context) {
        ctx.data_mut(|d| d.remove::<Marks>(marks_id()));
    }

    fn go(&mut self, go: Go) -> bool {
        match go {
            Go::Close => return true,
            Go::Next if self.at + 1 == self.steps.len() => return true,
            Go::Next => self.at += 1,
            Go::Back if self.at == 0 => return false,
            Go::Back => self.at -= 1,
        }
        self.since = None;
        false
    }

    /// Over everything else of the window; `true` once the tour is over.
    pub fn show(&mut self, ctx: &egui::Context, i18n: &I18n) -> bool {
        let step = self.steps[self.at];
        let animated = ctx.global_style().animation_time > 0.0;
        let now = ctx.input(|i| i.time);
        let since = *self.since.get_or_insert_with(|| {
            self.from = (self.lit, self.card);
            now
        });
        let t = if animated { now - since } else { f64::MAX };
        let part = |from: f64, length: f64| ((t - from) / length).clamp(0.0, 1.0) as f32;

        let screen = ctx.content_rect();
        let target = find(ctx, i18n, step).map(|r| r.intersect(screen));
        let fly = cockpit::settle(part(0.0, FLY));
        let lit = target.map(|to| {
            // From everything at the start: the focus closes in on its first part.
            let from = self.from.0.unwrap_or(screen);
            from.lerp_towards(&to, fly)
        });
        let place = match target {
            Some(target) => place(screen, target, self.size),
            None => Rect::from_center_size(
                screen.center() + vec2(0.0, BIG_EMBLEM / 2.0 + 8.0),
                self.size,
            ),
        };
        let card = match self.from.1 {
            Some(from) => from.lerp_towards(&place, fly),
            None => place,
        };
        (self.lit, self.card) = (lit, Some(card));

        let mut go = ctx.input_mut(|i| {
            let none = egui::Modifiers::NONE;
            if i.consume_key(none, egui::Key::ArrowRight) || i.consume_key(none, egui::Key::Enter) {
                Some(Go::Next)
            } else if i.consume_key(none, egui::Key::ArrowLeft) {
                Some(Go::Back)
            } else if i.consume_key(none, egui::Key::Escape) {
                Some(Go::Close)
            } else {
                None
            }
        });
        // A modal keeps the program under it from being used by mistake; what it dims is drawn
        // here instead.
        egui::Modal::new(Id::unique("tutorial"))
            .backdrop_color(Color32::TRANSPARENT)
            .area(
                egui::Area::new(Id::unique("tutorial"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(card.min)
                    .constrain(false),
            )
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let painter = ctx.layer_painter(ui.layer_id()).with_clip_rect(screen);
                dim(&painter, screen, lit);
                let green = style::accent(ui);
                if let Some(lit) = lit {
                    lock(&painter, lit, green, part(FLY, 0.35), animated.then_some(t));
                }
                let back = ui.visuals().window_fill;
                let turn = part(0.0, 1.1);
                match target {
                    Some(target) => {
                        let logo = emblem_place(screen, card, target);
                        let grown = cockpit::settle(part(ARROW_FROM, ARROW));
                        let bob = if animated && grown >= 1.0 {
                            ((t * 4.0).sin() * 4.0) as f32
                        } else {
                            0.0
                        };
                        badge(&painter, logo, EMBLEM, green, back, turn);
                        if grown > 0.0 {
                            arrow(&painter, logo, target, green, back, grown, bob);
                        }
                    }
                    None => {
                        let logo = card.center_top() - vec2(0.0, BIG_EMBLEM * 0.8);
                        badge(&painter, logo, BIG_EMBLEM, green, back, turn);
                    }
                }
                let frame = egui::Frame::popup(ui.style())
                    .inner_margin(20)
                    .stroke(Stroke::new(1.5_f32, green));
                let shown = frame.show(ui, |ui| {
                    ui.set_width(CARD_WIDTH.min(screen.width() - 64.0) - 40.0);
                    self.contents(ui, i18n, step)
                });
                self.size = shown.response.rect.size();
                go = go.or(shown.inner);
            });
        if animated {
            let pause = if t < 1.5 { 0 } else { 33 };
            ctx.request_repaint_after(std::time::Duration::from_millis(pause));
        }
        #[cfg(debug_assertions)]
        if self.walk_on(t, target.is_some()) {
            return true;
        }
        go.is_some_and(|go| self.go(go))
    }

    fn contents(&self, ui: &mut egui::Ui, i18n: &I18n, step: &steps::Step) -> Option<Go> {
        let mut go = None;
        let green = style::accent(ui);
        ui.horizontal(|ui| {
            let tour = i18n.tr(self.tour.name).to_uppercase();
            ui.label(RichText::new(tour).font(cockpit::bold(11.0)).color(green));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = gob_ui::icon_button(ui, true, icon::X, &i18n.tr("tour-close"));
                if close.clicked() {
                    go = Some(Go::Close);
                }
                let count = format!("{} / {}", self.at + 1, self.steps.len());
                ui.label(RichText::new(count).weak());
            });
        });
        // How far the tour is.
        let (bar, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 3.0), egui::Sense::hover());
        let done = (self.at + 1) as f32 / self.steps.len() as f32;
        let faint = ui.visuals().widgets.noninteractive.bg_stroke.color;
        ui.painter().rect_filled(bar, 0.0, faint);
        let done = Rect::from_min_size(bar.min, vec2(bar.width() * done, bar.height()));
        ui.painter().rect_filled(done, 0.0, green);
        ui.add_space(style::SPACE_S);
        let title = i18n.tr(step.title());
        let title = title.trim_matches(|c: char| ":.…".contains(c));
        ui.label(RichText::new(title).font(cockpit::bold(17.0)));
        ui.add_space(style::SPACE_XS);
        for key in step.text {
            ui.label(RichText::new(i18n.tr(key)).size(14.0));
            ui.add_space(style::SPACE_XS);
        }
        if !matches!(self.scene(), Scene::Page(_) | Scene::Settings(_)) {
            let note = format!("{}  {}", icon::INFO, i18n.tr("tour-example"));
            ui.label(RichText::new(note).weak().size(12.0));
        }
        let last = self.at + 1 == self.steps.len();
        let next = i18n.tr(if last { "tour-finish" } else { "tour-next" });
        let mut buttons = vec![style::DialogButton::primary(next)];
        if self.at > 0 {
            buttons.push(style::DialogButton::secondary(i18n.tr("tour-back")));
        }
        match style::dialog_buttons(ui, &buttons) {
            Some(0) => go = Some(Go::Next),
            Some(_) => go = Some(Go::Back),
            None => {}
        }
        go
    }
}

/// What may stand on screen for `key`: a mark, or a text and the short name a button makes of it.
fn names(key: &str, i18n: &I18n) -> Vec<String> {
    if key.starts_with('@') {
        return vec![key.to_owned()];
    }
    let text = i18n.tr(key);
    let mut names = vec![plain(&text)];
    names.extend(style::short_name(&text).map(plain));
    names
}

/// Where the parts of `step` are on the pages, as one area.
fn find(ctx: &egui::Context, i18n: &I18n, step: &steps::Step) -> Option<Rect> {
    let Marks(marks) = ctx.data(|d| d.get_temp(marks_id()))?;
    let mut found: Option<Rect> = None;
    for key in step.at {
        let names = names(key, i18n);
        let seen = |n: &String| marks.get(n).copied().filter(|r| r.is_positive());
        let marked = names.iter().find_map(seen);
        if let Some(rect) = marked.or_else(|| find_text(ctx, &names)) {
            found = Some(found.map_or(rect, |f| f.union(rect)));
        }
    }
    let mut rect = found?;
    rect.max += Vec2::from(step.more);
    Some(rect.expand(6.0))
}

/// The first text that is one of `names`, with the button around it.
fn find_text(ctx: &egui::Context, names: &[String]) -> Option<Rect> {
    ctx.graphics(|g| {
        let list = g.get(egui::LayerId::background())?;
        let text = list.all_entries().find_map(|s| match &s.shape {
            Shape::Text(t) if names.contains(&plain(t.galley.text())) => {
                let rect = t.visual_bounding_rect().intersect(s.clip_rect);
                rect.is_positive().then_some(rect)
            }
            _ => None,
        })?;
        let around = |r: &Rect| {
            r.contains_rect(text) && r.height() <= 46.0 && r.width() <= text.width() + 120.0
        };
        let boxes = list.all_entries().filter_map(|s| match &s.shape {
            Shape::Rect(r) => Some(r.rect),
            _ => None,
        });
        let area = |r: &Rect| r.area();
        let smallest = boxes
            .filter(around)
            .min_by(|a, b| area(a).total_cmp(&area(b)));
        Some(smallest.unwrap_or(text))
    })
}

/// How far apart two areas are, 0 when they touch.
fn gap(a: Rect, b: Rect) -> f32 {
    let x = (a.left() - b.right()).max(b.left() - a.right()).max(0.0);
    let y = (a.top() - b.bottom()).max(b.top() - a.bottom()).max(0.0);
    vec2(x, y).length()
}

/// A place for the card: clear of `target`, with room for the logo and its arrow between them.
fn place(screen: Rect, target: Rect, size: Vec2) -> Rect {
    const STEPS: i32 = 12;
    let ideal = 2.0 * EMBLEM + 70.0;
    let free = screen.shrink(20.0);
    let room = (free.size() - size).max(Vec2::ZERO);
    let mut best = (f32::MAX, Rect::from_min_size(free.min, size));
    for x in 0..=STEPS {
        for y in 0..=STEPS {
            let at = free.min + room * (vec2(x as f32, y as f32) / STEPS as f32);
            let card = Rect::from_min_size(at, size);
            let covered = card.intersect(target);
            let covered = if covered.is_positive() {
                covered.area()
            } else {
                0.0
            };
            let gap = gap(card, target);
            let near = if gap < ideal {
                3.0 * (ideal - gap)
            } else {
                gap - ideal
            };
            let aside = (card.center() - screen.center()).length() * 0.2;
            let score = covered + near + aside;
            if score < best.0 {
                best = (score, card);
            }
        }
    }
    best.1
}

/// The logo on the side of the card that looks at `target`.
fn emblem_place(screen: Rect, card: Rect, target: Rect) -> Pos2 {
    let edge = card.clamp(target.center());
    let to = target.center() - edge;
    let out = if to.length() > 1.0 {
        to.normalized()
    } else {
        vec2(-1.0, 0.0)
    };
    // Whole beside the card, wherever it looks.
    let reach = EMBLEM + 10.0;
    let mut at = edge + out * reach;
    if card.expand(reach - 2.0).contains(at) {
        let (x, y) = (out.x.abs() >= out.y.abs(), out);
        at = if x {
            pos2(edge.x + reach * y.x.signum(), at.y)
        } else {
            pos2(at.x, edge.y + reach * y.y.signum())
        };
    }
    screen.shrink(EMBLEM + 4.0).clamp(at)
}

/// Everything but `lit` in the dark.
fn dim(painter: &egui::Painter, screen: Rect, lit: Option<Rect>) {
    let dark = Color32::from_black_alpha(165);
    let Some(lit) = lit else {
        painter.rect_filled(screen, 0.0, dark);
        return;
    };
    let (a, b) = (lit.min, lit.max);
    for rect in [
        Rect::from_min_max(screen.min, pos2(screen.right(), a.y)),
        Rect::from_min_max(pos2(screen.left(), b.y), screen.max),
        Rect::from_min_max(pos2(screen.left(), a.y), pos2(a.x, b.y)),
        Rect::from_min_max(pos2(b.x, a.y), pos2(screen.right(), b.y)),
    ] {
        if rect.is_positive() {
            painter.rect_filled(rect, 0.0, dark);
        }
    }
}

/// The radar's lock on `lit`: a thin frame with corner marks closing in, then waves going out.
/// `time` = seconds of this step, `None` without animations.
fn lock(painter: &egui::Painter, lit: Rect, green: Color32, closed: f32, time: Option<f64>) {
    let thin = Stroke::new(1.0_f32, green.gamma_multiply(0.7));
    painter.rect_stroke(lit, CornerRadius::ZERO, thin, StrokeKind::Outside);
    let away = 18.0 * (1.0 - cockpit::settle(closed));
    cockpit::brackets(painter, lit.expand(4.0 + away), green);
    let Some(time) = time.filter(|_| closed >= 1.0) else {
        return;
    };
    let wave = (time.rem_euclid(1.8) / 1.8) as f32;
    let faint = green.gamma_multiply(0.5 * (1.0 - wave));
    let out = lit.expand(4.0 + 16.0 * cockpit::settle(wave));
    painter.rect_stroke(
        out,
        CornerRadius::ZERO,
        Stroke::new(2.0_f32, faint),
        StrokeKind::Outside,
    );
}

/// The logo on a round plate.
fn badge(painter: &egui::Painter, at: Pos2, radius: f32, green: Color32, back: Color32, turn: f32) {
    painter.circle(
        at,
        radius * 1.16,
        back,
        Stroke::new(1.5_f32, green.gamma_multiply(0.6)),
    );
    cockpit::emblem(painter, at, radius, green, back, turn);
}

/// The logo's arrow, flown out of its ring: a bent band from the ring to the edge of `target`,
/// `grown` of its way, its head moving by `bob`; the ring's pieces fly off where it left.
fn arrow(
    painter: &egui::Painter,
    logo: Pos2,
    target: Rect,
    green: Color32,
    back: Color32,
    grown: f32,
    bob: f32,
) {
    const THICK: f32 = 8.0;
    const HEAD: f32 = 24.0;
    // Towards a wide part's nearest place, not its far middle.
    let inner = target
        .shrink2((target.size() / 2.0 - Vec2::splat(4.0)).clamp(Vec2::ZERO, Vec2::splat(40.0)));
    // The logo may stand over a part that leaves no room: then to its middle.
    let aim = if inner.contains(logo) {
        target.center()
    } else {
        inner.clamp(logo)
    };
    let Some(way) = (aim - logo)
        .length()
        .gt(&1.0)
        .then(|| (aim - logo).normalized())
    else {
        return;
    };
    // The tip stops at the edge of the lit part.
    let mut tip = aim;
    while target.expand(6.0).contains(tip) && (tip - logo).dot(way) > 0.0 {
        tip -= way * 2.0;
    }
    let start = logo + way * EMBLEM * 1.16;
    // Right beside a part it reaches into it, long enough to be seen.
    let length = (tip - start).dot(way).max(HEAD * 2.0);
    tip = start + way * (length + bob);
    let side = vec2(-way.y, way.x);
    let bend = start + way * length * 0.5 + side * (length * 0.22).min(60.0);
    let at = |t: f32| {
        let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
        pos2(
            a * start.x + b * bend.x + c * tip.x,
            a * start.y + b * bend.y + c * tip.y,
        )
    };
    let end = at(grown);
    let heading = (end - at((grown - 0.06).max(0.0))).normalized();
    let neck = end - heading * HEAD;
    let mut band: Vec<Pos2> = (0..=32)
        .map(|i| at(grown * i as f32 / 32.0))
        .take_while(|p| (*p - end).length() > HEAD * 0.8)
        .collect();
    band.push(neck + heading * 2.0);
    let across = vec2(-heading.y, heading.x) * HEAD * 0.62;
    let head = |grow: f32| {
        let (along, across) = (heading * grow, across + across.normalized() * grow);
        vec![end + along, neck - along + across, neck - along - across]
    };
    // A dark edge keeps it apart from what it flies over.
    painter.line(band.clone(), Stroke::new(THICK + 5.0, back));
    painter.add(Shape::convex_polygon(head(3.0), back, Stroke::NONE));
    painter.line(band, Stroke::new(THICK, green));
    painter.add(Shape::convex_polygon(head(0.0), green, Stroke::NONE));
    for (turn, far, size) in [
        (0.55, 1.34, 5.0),
        (-0.5, 1.3, 6.0),
        (0.85, 1.28, 3.5),
        (-0.8, 1.38, 3.0),
    ] {
        let way = egui::emath::Rot2::from_angle(turn) * way;
        let middle = logo + way * EMBLEM * (1.16 + (far - 1.16) * grown);
        let along = vec2(-way.y, way.x) * size;
        painter.line_segment(
            [middle - along, middle + along],
            Stroke::new(2.5_f32, green),
        );
    }
}

/// The button that is always there: a menu with the shown page's tours first, then all others.
/// The tour chosen, if any.
pub fn menu(
    ui: &mut egui::Ui,
    i18n: &I18n,
    page: crate::app::Page,
    advanced: bool,
) -> Option<&'static Tour> {
    let (label, tip) = (i18n.tr("tb-tutorial"), i18n.tr("tour-menu-tip"));
    let item = style::ToolbarItem::new(icon::GRADUATION_CAP, &label, &tip);
    let mut chosen = None;
    style::toolbar_menu(ui, item, |ui| {
        ui.set_min_width(260.0);
        let mut list = |ui: &mut egui::Ui, title: &str, here: bool| {
            let tours = TOURS.iter().filter(|t| advanced || !t.advanced);
            let mut tours = tours
                .filter(|t| (t.page == page && !t.general) == here)
                .peekable();
            if tours.peek().is_none() {
                return;
            }
            style::section(ui, &i18n.tr(title));
            for tour in tours {
                let text = format!("{}  {}", tour.glyph, i18n.tr(tour.name));
                if ui.button(text).clicked() {
                    chosen = Some(tour);
                    ui.close();
                }
            }
        };
        list(ui, "tour-menu-here", true);
        list(ui, "tour-menu-others", false);
    });
    chosen
}

/// The first tour of `page` (F1).
pub fn of_page(page: crate::app::Page, advanced: bool) -> Option<&'static Tour> {
    TOURS
        .iter()
        .find(|t| t.page == page && !t.general && (advanced || !t.advanced))
}

/// The tour over the whole program.
pub fn general() -> &'static Tour {
    &TOURS[0]
}
