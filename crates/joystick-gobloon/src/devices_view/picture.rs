//! The Devices page's picture: the controller's photo with a card per control (its note, else what
//! it does), lit as it is worked; a click on a card opens the input's editor beside the picture.

use eframe::egui::{Pos2, Shape};
use gob_devices::{Control, Input, Inputs, Side};

use super::*;
use crate::game_view::part_label;

/// How far an axis has to go to count as moved.
const AXIS_MOVED: f32 = 0.03;
/// Between the photo and its cards: the lines bend there.
const GAP: f32 = 22.0;
const BETWEEN: f32 = 5.0;
const PAD: Vec2 = Vec2::new(8.0, 5.0);
const BAR: f32 = 64.0;

/// One input of a control: the turn of a knob, its push.
struct Part {
    /// Its name in the plugin and as shown.
    name: String,
    label: String,
    key: Key,
    /// The note or the actions.
    text: Option<String>,
    /// Where an axis is.
    value: Option<f32>,
    /// Held, or moving.
    on: bool,
}

/// One control: its card and its spot on the photo.
struct Card {
    at: Vec2,
    left: bool,
    title: String,
    selected: bool,
    parts: Vec<Part>,
}

/// The tops of cards of these (wanted top, height), in this order: each as near its wanted top as
/// the others allow, inside `room` unless they need more.
fn stack(cards: &[(f32, f32)], room: f32) -> Vec<f32> {
    let mut tops = Vec::with_capacity(cards.len());
    let mut next = 0.0f32;
    for (want, height) in cards {
        let top = want.max(next);
        tops.push(top);
        next = top + height + BETWEEN;
    }
    let needed: f32 = cards.iter().map(|(_, h)| h + BETWEEN).sum::<f32>() - BETWEEN;
    let mut end = room.max(needed);
    for (top, (_, height)) in tops.iter_mut().zip(cards).rev() {
        *top = top.min(end - height).max(0.0);
        end = *top - BETWEEN;
    }
    tops
}

/// How far the photo reaches: its start and its end, as shares of its width.
fn reach(outline: &[[f32; 2]]) -> [f32; 2] {
    let [start, end] = outline
        .iter()
        .filter(|b| b[0] < b[1])
        .fold([1.0f32, 0.0f32], |a, b| [a[0].min(b[0]), a[1].max(b[1])]);
    if start < end {
        [start, end]
    } else {
        [0.0, 1.0]
    }
}

/// How far `p` is from the line `a`-`b`.
fn distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    let t = ((p - a).dot(along) / along.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + along * t - p).length()
}

fn cross(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> bool {
    let side = |a: Vec2, b: Vec2, p: Vec2| (b - a).x * (p - a).y - (b - a).y * (p - a).x;
    side(a.0, a.1, b.0) * side(a.0, a.1, b.1) < 0.0
        && side(b.0, b.1, a.0) * side(b.0, b.1, a.1) < 0.0
}

/// Where the cards go beside a photo.
pub(crate) struct Room {
    pub height: f32,
    /// Where the lines of the left and the right cards bend.
    pub bends: [f32; 2],
    /// From a card's top to its line.
    pub title: f32,
}

/// The column (0 = left) and the top of every card, so that no lines cross where that can be:
/// from the columns asked for, cards change places or columns while it gets better.
pub(crate) fn arrange(
    spots: &[Vec2],
    heights: &[f32],
    left: &[bool],
    room: &Room,
) -> Vec<(usize, f32)> {
    let tops = |column: &[usize]| {
        let wants: Vec<(f32, f32)> = column
            .iter()
            .map(|&i| (spots[i].y - room.title, heights[i]))
            .collect();
        stack(&wants, room.height)
    };
    let cost = |columns: &[Vec<usize>; 2]| {
        let mut lines = Vec::with_capacity(spots.len());
        let mut cost = 0.0;
        for (side, column) in columns.iter().enumerate() {
            for (&i, top) in column.iter().zip(tops(column)) {
                let bend = Vec2::new(room.bends[side], top + room.title);
                cost += (spots[i] - bend).length();
                // Below the photo's end the page has to be scrolled.
                cost += 5.0 * (top + heights[i] - room.height).max(0.0);
                lines.push((bend, spots[i]));
            }
        }
        for (n, &a) in lines.iter().enumerate() {
            for (m, &b) in lines.iter().enumerate() {
                if m > n && cross(a, b) {
                    cost += 2000.0;
                }
                // Through another control's spot.
                if m != n && (a.1 - b.1).length() > 9.0 && distance(b.1, a.0, a.1) < 9.0 {
                    cost += 300.0;
                }
            }
        }
        cost
    };
    let mut columns = [true, false].map(|side| {
        let mut column: Vec<usize> = (0..spots.len()).filter(|&i| left[i] == side).collect();
        column.sort_by(|&a, &b| spots[a].y.total_cmp(&spots[b].y));
        column
    });
    let mut best = cost(&columns);
    // Each round makes it better, so it ends; a few are enough.
    for _ in 0..12 {
        let before = best;
        for card in 0..spots.len() {
            let from = usize::from(!columns[0].contains(&card));
            let at = columns[from].iter().position(|&i| i == card).unwrap_or(0);
            let mut to = (from, at);
            columns[from].remove(at);
            for side in 0..2 {
                for place in 0..=columns[side].len() {
                    columns[side].insert(place, card);
                    let now = cost(&columns);
                    if now < best - 0.01 {
                        (best, to) = (now, (side, place));
                    }
                    columns[side].remove(place);
                }
            }
            columns[to.0].insert(to.1, card);
        }
        if best >= before {
            break;
        }
    }
    let mut out = vec![(0, 0.0); spots.len()];
    for (side, column) in columns.iter().enumerate() {
        for (&i, top) in column.iter().zip(tops(column)) {
            out[i] = (side, top);
        }
    }
    out
}

/// The photo with the cards right beside it, looking like the list's. Returns the input clicked.
#[allow(clippy::too_many_arguments)]
fn show_cards(
    ui: &mut egui::Ui,
    texture: &egui::TextureHandle,
    size: Vec2,
    outline: &[[f32; 2]],
    cards: &[Card],
    credit: Option<&str>,
    room: f32,
) -> Option<Key> {
    let title_font = egui::TextStyle::Body.resolve(ui.style());
    let small = FontId::proportional(ui.text_style_height(&egui::TextStyle::Small) + 1.0);
    let (title_h, line_h) =
        ui.fonts_mut(|f| (f.row_height(&title_font), f.row_height(&small) + 3.0));
    let accent = style::accent(ui);
    let visuals = ui.visuals().clone();
    let (text, strong, weak) = (
        visuals.text_color(),
        visuals.strong_text_color(),
        visuals.weak_text_color(),
    );

    let width = ui.available_width();
    let column = (width * 0.24).clamp(130.0, 250.0);
    let line_w = column - 2.0 * PAD.x;
    let natural = size.y * crate::mapping::picture_scale(size);
    // Less the tabs above and the credit below.
    let height = (room - 3.5 * line_h).clamp(280.0, natural * 1.3);
    let scale = ((width - 2.0 * (column + GAP)).max(80.0) / size.x).min(height / size.y);
    let photo = size * scale;

    // Every part's place in its card: (part, x, line). Parts with nothing to say share a line.
    let measure = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.to_string(), small.clone(), text)
            .size()
            .x
    };
    let lay = |c: &Card| {
        let mut places = Vec::new();
        let (mut x, mut line) = (0.0f32, 0);
        for p in &c.parts {
            let mark = if arrow(p) || p.value.is_some() {
                0.0
            } else {
                16.0
            };
            let bar = p.value.map_or(0.0, |_| BAR + 6.0);
            let w = mark + measure(&p.label) + 8.0 + bar;
            let alone = p.text.is_some();
            if x > 0.0 && (alone || x + w > line_w) {
                (x, line) = (0.0, line + 1);
            }
            places.push((x, line, if alone { line_w } else { w }));
            (x, line) = if alone {
                (0.0, line + 1)
            } else {
                (x + w + 6.0, line)
            };
        }
        let lines = if x > 0.0 { line + 1 } else { line };
        (places, title_h + 2.0 + lines as f32 * line_h + 2.0 * PAD.y)
    };
    let laid: Vec<_> = cards.iter().map(lay).collect();
    let heights: Vec<f32> = laid.iter().map(|l| l.1).collect();
    let reach = reach(outline).map(|x| x * photo.x);
    // The best places take a while to find: kept until something changes size.
    let sizes = heights.iter().map(|h| h.to_bits());
    let known = ui
        .scope_id()
        .with(("picture-places", photo.x.to_bits()))
        .with((
            photo.y.to_bits(),
            reach.map(f32::to_bits),
            sizes.collect::<Vec<_>>(),
            cards
                .iter()
                .map(|c| (c.at.x.to_bits(), c.at.y.to_bits(), c.left))
                .collect::<Vec<_>>(),
        ));
    let places: Vec<(usize, f32)> = ui.data(|d| d.get_temp(known)).unwrap_or_else(|| {
        let spots: Vec<Vec2> = cards.iter().map(|c| c.at * scale).collect();
        let left: Vec<bool> = cards.iter().map(|c| c.left).collect();
        let room = Room {
            height: photo.y,
            bends: [reach[0] - GAP / 2.0, reach[1] + GAP / 2.0],
            title: PAD.y + title_h / 2.0,
        };
        let places = arrange(&spots, &heights, &left, &room);
        ui.data_mut(|d| d.insert_temp(known, places.clone()));
        places
    });
    let bottom = places
        .iter()
        .zip(&heights)
        .fold(photo.y, |bottom, (p, h)| bottom.max(p.1 + h));

    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, bottom + line_h), Sense::hover());
    crate::tutorial::mark(ui, "@picture", rect);
    let photo = Rect::from_min_size(
        Pos2::new(rect.center().x - photo.x / 2.0, rect.top()),
        photo,
    );
    egui::Image::new(texture).paint_at(ui, photo);
    let painter = ui.painter_at(rect.expand(8.0));
    if let Some(credit) = credit {
        painter.text(
            photo.center_bottom(),
            Align2::CENTER_TOP,
            credit,
            small.clone(),
            weak,
        );
    }

    let mut clicked = None;
    // The lit ones last, over the others' lines.
    let mut order: Vec<usize> = (0..cards.len()).collect();
    order.sort_by_key(|&i| cards[i].parts.iter().any(|p| p.on));
    for i in order {
        let (c, (parts, card_h)) = (&cards[i], &laid[i]);
        let (side, top) = places[i];
        let left = side == 0;
        let x = if left {
            photo.left() + reach[0] - GAP - column
        } else {
            photo.left() + reach[1] + GAP
        };
        let card = Rect::from_min_size(Pos2::new(x, rect.top() + top), Vec2::new(column, *card_h));
        let spot = photo.min + c.at * scale;
        let id = ui.scope_id().with(("picture-card", &c.title, i));
        let near = Rect::from_center_size(spot, Vec2::splat(20.0));
        let response = ui
            .interact(card, id, Sense::click())
            .union(ui.interact(near, id.with("spot"), Sense::click()))
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, c.title.as_str()));
        let places: Vec<Rect> = parts
            .iter()
            .map(|&(x, line, w)| {
                let min = card.min + PAD + Vec2::new(x, title_h + 2.0 + line as f32 * line_h);
                Rect::from_min_size(min, Vec2::new(w, line_h))
            })
            .collect();
        if response.clicked() {
            // The part under the pointer, else the first.
            let at = response.interact_pointer_pos();
            let hit = places
                .iter()
                .position(|r| at.is_some_and(|p| r.contains(p)));
            clicked = c.parts.get(hit.unwrap_or(0)).map(|p| p.key);
        }

        let lit = c.parts.iter().any(|p| p.on);
        let hot = lit || response.hovered();
        // Line, spot and card, in the list's colors.
        let (edge, bend) = if left {
            (card.right(), card.right() + GAP / 2.0)
        } else {
            (card.left(), card.left() - GAP / 2.0)
        };
        let y = card.top() + PAD.y + title_h / 2.0;
        let line = if hot {
            Stroke::new(2.0_f32, accent)
        } else {
            Stroke::new(1.0_f32, text)
        };
        painter.line(vec![Pos2::new(edge, y), Pos2::new(bend, y), spot], line);
        let quiet = (strong, visuals.extreme_bg_color);
        let pressed = c.parts.iter().any(|p| p.on && p.value.is_none());
        crate::cockpit::ripple(ui, &painter, id.with("ripple"), spot, 7.0, pressed);
        paint_spot(&painter, spot, &c.parts, accent, quiet);
        let (fill, stroke) = if hot || c.selected {
            let strength = if lit { 0.2 } else { 0.08 };
            (
                accent.gamma_multiply(strength),
                Stroke::new(1.5_f32, accent),
            )
        } else {
            (
                Color32::TRANSPARENT,
                visuals.widgets.noninteractive.bg_stroke,
            )
        };
        painter.rect(card, 6.0, fill, stroke, egui::StrokeKind::Inside);

        let inside = painter.with_clip_rect(card.shrink(3.0));
        let title = Pos2::new(card.left() + PAD.x, card.top() + PAD.y);
        inside.text(
            title,
            Align2::LEFT_TOP,
            &c.title,
            title_font.clone(),
            strong,
        );
        for (p, place) in c.parts.iter().zip(&places) {
            let mut at = place.left_center();
            let color = if p.on { accent } else { strong };
            if arrow(p) {
                // A direction held: its arrow on an accent plate.
                if p.on {
                    let plate =
                        Rect::from_center_size(at + Vec2::new(6.0, 0.0), Vec2::splat(line_h));
                    inside.rect_filled(plate, 4.0, accent);
                }
            } else if p.value.is_none() {
                let fill = if p.on { accent } else { Color32::TRANSPARENT };
                let ring = Stroke::new(1.5_f32, if p.on { accent } else { text });
                inside.circle(at + Vec2::new(6.0, 0.0), 4.5, fill, ring);
                at.x += 16.0;
            }
            let color = if arrow(p) && p.on {
                visuals.extreme_bg_color
            } else {
                color
            };
            let label = inside.text(at, Align2::LEFT_CENTER, &p.label, small.clone(), color);
            if !p.label.is_empty() {
                at.x = label.right() + 8.0;
            }
            if let Some(value) = p.value {
                axis_bar(ui, &inside, at, BAR, value);
                at.x += BAR + 6.0;
            }
            if let Some(what) = &p.text {
                inside.text(at, Align2::LEFT_CENTER, what, small.clone(), strong);
            }
        }
        let tip: Vec<String> = c
            .parts
            .iter()
            .filter_map(|p| Some(format!("{} {}", p.label, p.text.as_ref()?)))
            .collect();
        if !tip.is_empty() {
            response.on_hover_text(tip.join("\n"));
        }
    }
    clicked
}

/// The part is a direction, whose label is an arrow.
fn arrow(p: &Part) -> bool {
    matches!(p.name.as_str(), "up" | "right" | "down" | "left")
}

/// A control's spot on the photo. Each kind of part shows differently there: a button held fills
/// it, a turn or a lever runs around it, a stick's tilt moves a dot, a direction adds a wedge.
fn paint_spot(
    painter: &egui::Painter,
    spot: Pos2,
    parts: &[Part],
    accent: Color32,
    (ring, back): (Color32, Color32),
) {
    const R: f32 = 7.0;
    let ring = if parts.iter().any(|p| p.on) {
        accent
    } else {
        ring
    };
    let pressed = parts.iter().any(|p| p.on && p.value.is_none() && !arrow(p));
    painter.circle(
        spot,
        R,
        if pressed {
            accent
        } else {
            back.gamma_multiply(0.6)
        },
        Stroke::new(2.0_f32, ring),
    );
    if parts.len() > 1 {
        // More than one input: a second, thin ring.
        painter.circle_stroke(
            spot,
            R + 4.0,
            Stroke::new(1.0_f32, ring.gamma_multiply(0.7)),
        );
    }
    let axis = |name: &str| parts.iter().find(|p| p.name == name && p.value.is_some());
    let (x, y) = (axis("x"), axis("y"));
    if x.or(y).is_some() {
        let v = |p: Option<&Part>| p.and_then(|p| p.value).unwrap_or(0.0);
        let on = x.is_some_and(|p| p.on) || y.is_some_and(|p| p.on);
        if on {
            let tilt = Vec2::new(v(x), v(y)) * (R + 4.0);
            painter.line_segment([spot, spot + tilt], Stroke::new(2.0_f32, accent));
            painter.circle_filled(spot + tilt, 4.0, accent);
        }
    }
    for p in parts.iter().filter(|p| p.on) {
        if let Some(value) = p.value.filter(|_| p.name != "x" && p.name != "y") {
            // From the top, half a turn each way.
            let arc = (0..=24)
                .map(|i| {
                    let a = value * std::f32::consts::PI * i as f32 / 24.0;
                    spot + Vec2::new(a.sin(), -a.cos()) * (R + 6.0)
                })
                .collect();
            painter.add(Shape::line(arc, Stroke::new(4.0_f32, accent)));
        }
        let way = match p.name.as_str() {
            "up" => Vec2::new(0.0, -1.0),
            "right" => Vec2::new(1.0, 0.0),
            "down" => Vec2::new(0.0, 1.0),
            "left" => Vec2::new(-1.0, 0.0),
            _ => continue,
        };
        let (tip, base) = (spot + way * (R + 11.0), spot + way * (R + 3.0));
        let across = way.rot90() * 6.0;
        painter.add(Shape::convex_polygon(
            vec![tip, base + across, base - across],
            accent,
            Stroke::NONE,
        ));
    }
}

/// The inputs' bindings and the profile's actions by id.
type Bindings<'a> = (
    &'a BTreeMap<Key, Bound<'a>>,
    &'a HashMap<&'a str, &'a Action>,
);

/// What the picture needs of the controller's device plugin.
pub(super) struct Pictured {
    pub(super) id: String,
    /// Id and name of each.
    views: Vec<(String, String)>,
    pub(super) controls: Vec<Control>,
    pub(super) inputs: Inputs,
    credit: Option<String>,
}

fn key_of(input: Input) -> Key {
    match input {
        Input::Button(n) => (Kind::Button, u32::from(n)),
        Input::Axis(slot) => (Kind::Axis, u32::from(slot)),
        Input::Hat(n) | Input::HatDirection(n, _) => (Kind::Hat, u32::from(n)),
    }
}

impl Pictured {
    pub(super) fn of(p: &gob_devices::DevicePlugin) -> Self {
        Self {
            id: p.id().to_string(),
            views: p
                .manifest
                .views
                .iter()
                .map(|v| (v.id.clone(), v.name.clone()))
                .collect(),
            controls: p.manifest.controls.clone(),
            inputs: p.inputs.clone(),
            credit: p.manifest.credit.clone(),
        }
    }

    /// A control's inputs with their part names, each once: a POV hat is one input.
    fn keys(&self, c: &Control) -> Vec<(String, Key, Input)> {
        let mut out: Vec<(String, Key, Input)> = Vec::new();
        for part in c.parts() {
            let Some(input) = self.inputs.get(&c.id, part) else {
                continue;
            };
            let key = key_of(input);
            if out.iter().any(|(_, k, _)| *k == key) {
                continue;
            }
            out.push(match input {
                Input::HatDirection(n, _) => (String::new(), key, Input::Hat(n)),
                _ => (part.to_string(), key, input),
            });
        }
        out
    }

    /// The view a picture opens on: the one picked, else the first.
    pub(super) fn view<'a>(&'a self, picked: &'a str) -> &'a str {
        let mut ids = self.views.iter().map(|(id, _)| id.as_str());
        ids.clone()
            .find(|id| *id == picked)
            .or(ids.next())
            .unwrap_or_default()
    }

    pub(super) fn view_of(&self, key: Key) -> Option<&str> {
        self.control_of(key).map(|c| c.view.as_str())
    }

    fn control_of(&self, key: Key) -> Option<&Control> {
        self.controls
            .iter()
            .find(|c| self.keys(c).iter().any(|(_, k, _)| *k == key))
    }
}

/// A view's name ("Front"), translated when it is a common one.
pub(crate) fn view_name(i18n: &I18n, name: &str) -> String {
    let key = format!("view-{}", name.to_lowercase());
    Some(i18n.tr(&key))
        .filter(|l| *l != key)
        .unwrap_or_else(|| name.to_string())
}

/// A control's name: translated when it is a common one ("Trigger",
/// "Button 7"), else as on the device.
pub(crate) fn control_name(i18n: &I18n, c: &Control) -> String {
    let key = format!("control-{}", c.id);
    let name = i18n.tr(&key);
    if name != key {
        return name;
    }
    let numbered = |word: &str, key: &str| {
        let n: u32 = c.name.strip_prefix(word)?.parse().ok()?;
        Some(i18n.trf(key, &[("n", n.into())]))
    };
    numbered("Button ", "vjoy-button-n")
        .or_else(|| numbered("Hat ", "vjoy-hat-n"))
        .unwrap_or_else(|| c.name.clone())
}

/// What the binding with action `root` does in short: its note, else its actions.
pub(crate) fn root_text(
    i18n: &I18n,
    root: &Action,
    index: &HashMap<&str, &Action>,
    vjoy_names: &HashMap<u32, String>,
) -> Option<String> {
    description(root).or_else(|| {
        let names: Vec<String> = root
            .child_ids()
            .into_iter()
            .filter_map(|id| index.get(id))
            .map(|a| short_chip(&chip_text(i18n, a, vjoy_names)).to_string())
            .collect();
        (!names.is_empty()).then(|| names.join(" + "))
    })
}

impl DevicesView {
    /// The tab's picture, when its device has one with controls on it.
    pub(super) fn pictured(&mut self, tab: &Tab) -> Option<Pictured> {
        let live = tab.live.filter(|_| !tab.logical)?;
        let pictures = self.pictures.get_or_insert_with(Default::default);
        pictures.update(std::slice::from_ref(live));
        let p = pictures.plugin_for(&live.info)?;
        if p.manifest.controls.is_empty() {
            return None;
        }
        Some(Pictured::of(p))
    }

    /// The page is not shown: its pictures leave the memory.
    pub fn release_pictures(&mut self) {
        if let Some(pictures) = &mut self.pictures {
            pictures.forget_pictures();
        }
    }

    /// The input's note, else its actions in short.
    fn input_text(
        &self,
        i18n: &I18n,
        bound: Bound,
        index: &HashMap<&str, &Action>,
    ) -> Option<String> {
        root_text(i18n, bound.root(index)?, index, &self.vjoy_names)
    }

    /// Makes a sheet to print of picture `id`: what each control does in the mode shown.
    fn print(
        &self,
        ui: &egui::Ui,
        i18n: &I18n,
        id: &str,
        rows: &std::collections::BTreeMap<Key, Bound>,
        index: &HashMap<&str, &Action>,
    ) {
        let Some(plugin) = self.pictures.as_ref().and_then(|p| p.store.get(id)) else {
            return;
        };
        let mut title = format!("{} {}", plugin.manifest.brand, plugin.manifest.name);
        if let Some(mode) = self.mode.as_deref().filter(|m| *m != "Default") {
            title += &format!(" ({mode})");
        }
        let sheet = crate::cheat_sheet::Sheet::new(i18n, plugin, &title, |input| {
            let bound = rows.get(&key_of(input)).copied().unwrap_or(Bound::None);
            self.input_text(i18n, bound, index).into_iter().collect()
        });
        if let Some(sheet) = sheet {
            crate::cheat_sheet::save(ui.ctx(), sheet, &title);
        }
    }

    /// The sides of a controller with more than one picture.
    pub(super) fn view_tabs(&mut self, ui: &mut egui::Ui, i18n: &I18n, shown: &Pictured) {
        if shown.views.len() > 1 {
            ui.horizontal(|ui| {
                for (id, name) in &shown.views {
                    let on = shown.view(&self.picture_side) == id;
                    if ui.selectable_label(on, view_name(i18n, name)).clicked() {
                        self.picture_side = id.clone();
                    }
                }
            });
        }
    }

    /// The picture with its cards, saying what each input does in the profile (`bound`: the inputs'
    /// bindings and the actions by id), else its name. Returns the input whose card was clicked.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn picture(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        device: &DeviceState,
        shown: &Pictured,
        bound: Option<Bindings>,
        selected: Option<Key>,
        // Height to fit in.
        room: f32,
    ) -> Option<Key> {
        ui.horizontal(|ui| {
            self.view_tabs(ui, i18n, shown);
            if let Some((rows, index)) = bound
                && crate::cheat_sheet::button(ui, i18n)
            {
                self.print(ui, i18n, &shown.id, rows, index);
            }
        });
        let view = shown.view(&self.picture_side).to_string();
        let (texture, size) = self
            .pictures
            .as_mut()
            .and_then(|p| p.picture(ui.ctx(), &shown.id, &view))?;
        let now = ui.input(|i| i.time);
        let outline = self.pictures.as_ref().map_or(Vec::new(), |p| {
            p.outline(ui.ctx(), &shown.id, &view).to_vec()
        });
        let outline = &outline;
        let cards: Vec<Card> = shown
            .controls
            .iter()
            .filter(|c| c.view == view)
            .map(|c| {
                let keys = shown.keys(c);
                let title = control_name(i18n, c);
                let says = |key: Key| match bound {
                    Some((rows, index)) => {
                        let bound = rows.get(&key).copied().unwrap_or(Bound::None);
                        self.input_text(i18n, bound, index)
                    }
                    None => Some(input_name(i18n, key, None)).filter(|name| *name != title),
                };
                let texts: Vec<_> = keys.iter().map(|(_, key, _)| says(*key)).collect();
                Card {
                    at: Vec2::new(c.at[0], c.at[1]),
                    left: c.side == Side::Left,
                    title,
                    selected: keys.iter().any(|(_, k, _)| Some(*k) == selected),
                    parts: keys
                        .into_iter()
                        .zip(texts)
                        .map(|((part, key, input), text)| {
                            let value = gob_devices::axis_value(device, input);
                            Part {
                                label: part_label(i18n, &part),
                                name: part,
                                key,
                                text,
                                on: match value {
                                    Some(v) => self.axis_moving(&device.info.guid, key.1, v, now),
                                    None => gob_devices::is_active(device, input),
                                },
                                value,
                            }
                        })
                        .collect(),
                }
            })
            .collect();
        if cards
            .iter()
            .any(|c| c.parts.iter().any(|p| p.on && p.value.is_some()))
        {
            ui.ctx().request_repaint_after(crate::mapping::AXIS_LIT);
        }
        show_cards(
            ui,
            &texture,
            size,
            outline,
            &cards,
            shown.credit.as_deref(),
            room,
        )
    }

    /// Whether the axis moved a moment ago; a trembling one at rest did not.
    fn axis_moving(&mut self, guid: &str, slot: u32, value: f32, now: f64) -> bool {
        let last = self
            .axis_moves
            .entry((guid.to_string(), slot))
            .or_insert((value, f64::NEG_INFINITY));
        if (value - last.0).abs() > AXIS_MOVED {
            *last = (value, now);
        }
        now - last.1 < crate::mapping::AXIS_LIT.as_secs_f64()
    }

    /// Above the editor beside the picture: the control's name, its parts to pick one, and a
    /// button that closes the editor. Returns the part picked.
    pub(super) fn picture_editor_head(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        shown: &Pictured,
        selected: Option<Key>,
    ) -> Option<Key> {
        let mut picked = None;
        let control = selected.and_then(|k| shown.control_of(k));
        ui.horizontal(|ui| {
            if let Some(c) = control {
                ui.heading(control_name(i18n, c));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if style::icon_button(ui, true, icon::X, &i18n.tr("picture-close")).clicked() {
                    self.picture_editor = false;
                }
            });
        });
        let keys = control.map(|c| shown.keys(c)).unwrap_or_default();
        if keys.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                for (part, key, _) in &keys {
                    let label = part_label(i18n, part);
                    if ui
                        .selectable_label(selected == Some(*key), label)
                        .on_hover_text(input_name(i18n, *key, None))
                        .clicked()
                    {
                        picked = Some(*key);
                    }
                }
            });
        }
        ui.separator();
        picked
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use gob_input::DeviceInfo;

    use super::*;

    const GUID: &str = "00000000-0000-4000-8000-000000000002";

    struct App {
        view: DevicesView,
        profile: LoadedProfile,
        devices: Vec<DeviceState>,
        ops: Vec<Op>,
    }

    /// The Devices page with an X-56 throttle, SW1 mapped with a note, SW2 mapped without.
    fn harness() -> Harness<'static, App> {
        let mut p = Profile::default();
        for (id, note) in [("6", Some("Tren abajo")), ("7", None)] {
            let root = p.bind(GUID, "button", id, "Default");
            p.add_child(
                &root,
                "actions",
                Action::new(&gob_core::NewAction::Description),
            );
            if let Some(note) = note {
                p.action_mut(&root)
                    .unwrap()
                    .set("action-label", "string", note);
            }
        }
        let device = DeviceState::new(DeviceInfo {
            guid: GUID.into(),
            name: "Saitek Pro Flight X-56 Rhino Throttle".into(),
            vendor_id: 0x0738,
            product_id: 0xA221,
            axes: (1..=8).collect(),
            buttons: 36,
            ..Default::default()
        });
        let app = App {
            view: DevicesView {
                layout: DeviceLayout::Picture,
                ..Default::default()
            },
            profile: LoadedProfile::new(p, None),
            devices: vec![device],
            ops: Vec::new(),
        };
        let i18n = I18n::new(crate::LANGUAGES, None);
        let mut h = Harness::builder()
            .with_size(Vec2::new(1280.0, 1000.0))
            // The page's mode selector has no accessible name.
            .with_accessibility_check(false)
            .with_context_setup(|ctx| crate::style::install_fonts(ctx, false))
            .build_ui_state(
                move |ui, a: &mut App| {
                    style::set_toolbar_labels(ui.ctx(), true);
                    a.view
                        .show(ui, &i18n, Some(&a.profile), &a.devices, &mut a.ops, &[]);
                },
                app,
            );
        h.run_steps(3);
        h
    }

    #[test]
    fn a_pressed_button_is_selected_and_a_new_note_binds_an_unbound_one() {
        let mut h = harness();
        assert!(
            h.query_by_label_contains("Close").is_none(),
            "the editor is closed"
        );
        let app = h.state_mut();
        app.view.picture_editor = true;
        let press = |id| InputEvent::Button {
            device: GUID.into(),
            id,
            pressed: true,
        };
        app.view
            .handle_events([press(5)].into_iter(), &app.devices, true, false, &[]);
        h.run_steps(3);
        assert_eq!(
            h.state().view.selected_input.get(GUID),
            Some(&(Kind::Button, 5))
        );
        assert!(
            h.query_all_by_label("H").count() > 1,
            "its card and the editor's heading"
        );
        assert_eq!(h.state().view.picture_side, "rear", "H is on the back");
        h.get_by_label_contains("Add a note").click();
        h.run_steps(2);
        assert!(
            matches!(h.state().ops.as_slice(), [Op::Bind { input_id, add: None, .. }] if input_id == "5")
        );
    }

    #[test]
    fn cards_stay_beside_the_photo_and_never_overlap() {
        // Low ones move up to stay inside; more than fit run on below.
        assert_eq!(stack(&[(-10.0, 20.0), (5.0, 20.0)], 100.0), [0.0, 25.0]);
        assert_eq!(stack(&[(90.0, 20.0), (95.0, 20.0)], 100.0), [55.0, 80.0]);
        assert_eq!(stack(&[(0.0, 60.0), (0.0, 60.0)], 100.0), [0.0, 65.0]);
        assert_eq!(reach(&[[0.4, 0.6], [1.0, 0.0], [0.1, 0.9]]), [0.1, 0.9]);
        assert_eq!(reach(&[]), [0.0, 1.0]);
    }

    /// Every shipped picture, at the size of a small window.
    #[test]
    fn no_lines_cross_on_any_picture() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/devices");
        let catalog = gob_devices::Catalog::load(&[dir.into()]);
        let mut bad = Vec::new();
        for plugin in &catalog.plugins {
            let shown = Pictured::of(plugin);
            for (view, _) in &shown.views {
                let on: Vec<&Control> = shown.controls.iter().filter(|c| c.view == *view).collect();
                if on.is_empty() {
                    continue;
                }
                let image = &plugin
                    .manifest
                    .views
                    .iter()
                    .find(|v| v.id == *view)
                    .unwrap()
                    .image;
                let bytes = std::fs::read(plugin.dir.join(image)).unwrap();
                let size =
                    |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as f32;
                let (w, h) = (size(16), size(20));
                let scale = (700.0 / w).min(800.0 / h);
                let spots: Vec<Vec2> = on
                    .iter()
                    .map(|c| Vec2::new(c.at[0], c.at[1]) * scale)
                    .collect();
                let heights: Vec<f32> = on
                    .iter()
                    .map(|c| 30.0 + 16.0 * if c.parts().len() > 2 { 4.0 } else { 1.0 })
                    .collect();
                let left: Vec<bool> = on.iter().map(|c| c.side == Side::Left).collect();
                let room = Room {
                    height: h * scale,
                    bends: [-11.0, w * scale + 11.0],
                    title: 14.0,
                };
                let places = arrange(&spots, &heights, &left, &room);
                let lines: Vec<(Vec2, Vec2)> = places
                    .iter()
                    .zip(&spots)
                    .map(|(p, s)| (Vec2::new(room.bends[p.0], p.1 + room.title), *s))
                    .collect();
                for n in 0..lines.len() {
                    for m in 0..n {
                        if cross(lines[n], lines[m]) {
                            bad.push(format!("{} {view}: {} x {}", shown.id, on[m].id, on[n].id));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn an_axis_is_lit_while_it_moves_only() {
        let mut v = DevicesView::default();
        assert!(!v.axis_moving(GUID, 3, 0.5, 0.0), "at rest since the start");
        assert!(!v.axis_moving(GUID, 3, 0.51, 0.1), "trembling");
        assert!(v.axis_moving(GUID, 3, 0.7, 0.2));
        assert!(v.axis_moving(GUID, 3, 0.7, 0.5));
        assert!(!v.axis_moving(GUID, 3, 0.7, 2.0));
    }

    #[test]
    fn a_card_of_the_list_opens_the_editor_beside_the_picture() {
        let mut h = harness();
        h.state_mut().view.layout = DeviceLayout::Both;
        h.run_steps(3);
        assert!(h.query_by_label_contains("Close").is_none());
        assert!(
            h.query_by_label_contains("H4").is_some(),
            "the picture is there"
        );
        // Cards say their names to the eye only: clicked by place, the first one.
        h.get_by_label("X Axis").click();
        h.run_steps(3);
        h.get_by_label_contains("Close");
    }

    #[test]
    fn a_disconnected_device_leaves_the_profile_after_a_question() {
        let mut h = harness();
        let profile = &mut h.state_mut().profile.profile;
        for (id, name) in [("old-pad", "Old pad"), ("old-stick", "Old stick")] {
            profile.devices.push(gob_core::Device {
                id: id.into(),
                name: name.into(),
            });
        }
        profile.bind("OLD-STICK", "button", "1", "Default");
        h.run_steps(2);
        let remove = |h: &mut Harness<'static, App>, name: &str| {
            // The last icon in the tab.
            let tab = h.get_by_label_contains(name).rect();
            let at = Pos2::new(tab.right() - 16.0, tab.center().y);
            h.hover_at(at);
            h.run_steps(1);
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
                h.run_steps(1);
            }
            h.run_steps(2);
        };
        remove(&mut h, "Old pad");
        assert!(matches!(h.state().ops.as_slice(), [Op::RemoveDevice(d)] if d == "old-pad"));
        h.state_mut().ops.clear();
        remove(&mut h, "Old stick");
        assert!(h.state().ops.is_empty(), "it asks first");
        h.get_by_label_contains("one mapping");
        h.get_by_label(&format!("{}  Remove", icon::TRASH)).click();
        h.run_steps(2);
        let Some(Op::RemoveDevice(d)) = h.state_mut().ops.pop() else {
            panic!("not removed");
        };
        let p = &mut h.state_mut().profile.profile;
        let (inputs, actions) = (p.inputs.len(), p.library.len());
        p.remove_device(&d);
        assert_eq!((p.inputs.len(), p.library.len()), (inputs - 1, actions - 1));
        assert!(!p.devices.iter().any(|x| x.id == d));
    }

    #[test]
    fn notes_come_before_actions() {
        let h = harness();
        let a = h.state();
        let index = a.profile.profile.action_index();
        let i18n = I18n::new(crate::LANGUAGES, None);
        let text = |n: usize| {
            let bound = Bound::Own(&a.profile.profile.inputs[n]);
            a.view.input_text(&i18n, bound, &index)
        };
        assert_eq!(text(0).as_deref(), Some("Tren abajo"));
        assert_eq!(text(1).as_deref(), Some("Description"));
    }
}
