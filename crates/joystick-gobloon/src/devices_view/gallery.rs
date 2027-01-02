//! The Controllers page: every controller with a picture and its controls placed, connected or
//! not. A click on one shows its picture with the input behind each control, lit while worked.

use eframe::egui::Pos2;

use super::picture::Pictured;
use super::*;

const TILE: Vec2 = Vec2::new(250.0, 200.0);

/// "G923 (Xbox)" = "G923" for "Xbox": such versions share one tile and are chosen inside it.
fn version(name: &str) -> (&str, &str) {
    ["Xbox", "PlayStation"]
        .into_iter()
        .find_map(|v| Some((name.strip_suffix(&format!(" ({v})"))?, v)))
        .unwrap_or((name, ""))
}

/// Whether two controllers share a tile.
fn same_tile(a: &[String; 4], b: &[String; 4]) -> bool {
    version(&a[1]).0 == version(&b[1]).0
}

/// Whether every word of `search` is in the brand or name; case, dots, dashes and spaces inside a
/// name do not matter ("t16000m" finds "T.16000M").
fn found(search: &str, brand: &str, name: &str) -> bool {
    let plain = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let whole = plain(&format!("{brand}{name}"));
    search
        .split_whitespace()
        .all(|word| whole.contains(&plain(word)))
}

impl DevicesView {
    /// The controller's name from its picture ("X56 Stick"), else the one it reports.
    pub fn controller_name(&mut self, info: &gob_input::DeviceInfo) -> String {
        let pictures = self.pictures.get_or_insert_with(Default::default);
        let plugin = pictures.plugin_for(info);
        plugin.map_or(&info.name, |p| &p.manifest.name).clone()
    }

    pub fn gallery(&mut self, ui: &mut egui::Ui, i18n: &I18n, devices: &[DeviceState]) {
        let pictures = self.pictures.get_or_insert_with(Default::default);
        pictures.update(devices);
        self.thumbs.update(ui.ctx());
        let connected: HashMap<String, &DeviceState> = devices
            .iter()
            .filter_map(|d| Some((pictures.plugin_for(&d.info)?.id().to_string(), d)))
            .collect();
        // Brand, name, id and first view of each.
        let mut all: Vec<[String; 4]> = pictures
            .store
            .catalog
            .plugins
            .iter()
            .filter(|p| !p.manifest.controls.is_empty())
            .filter_map(|p| {
                let m = &p.manifest;
                let view = m.views.first()?.id.clone();
                Some([m.brand.clone(), m.name.clone(), m.id.clone(), view])
            })
            .collect();
        all.sort();
        if all.is_empty() {
            crate::app::empty_state(ui, icon::IMAGES, &i18n.tr("gallery-none"));
            return;
        }
        let open = self.gallery_open.clone();
        if let Some([brand, name, id, _]) = all.iter().find(|p| Some(&p[2]) == open.as_ref()) {
            let base = version(name).0;
            let versions: Vec<[&str; 2]> = all
                .iter()
                .filter(|p| p[0] == *brand && version(&p[1]).0 == base)
                .map(|p| [version(&p[1]).1, &p[2]])
                .collect();
            let title = format!("{brand} {base}");
            self.gallery_device(ui, i18n, &title, id, &versions, connected.get(id));
            return;
        }

        ui.horizontal(|ui| {
            style::search_field(
                ui,
                &mut self.gallery_search,
                &i18n.tr("gallery-search"),
                &i18n.tr("search-clear"),
                280.0,
            );
            ui.add_space(style::SPACE_M);
            ui.label(RichText::new(i18n.tr("gallery-hint")).weak());
        });
        ui.add_space(style::SPACE_S);
        all.retain(|[brand, name, ..]| found(&self.gallery_search, brand, name));
        if all.is_empty() {
            crate::app::empty_state(ui, icon::MAGNIFYING_GLASS, &i18n.tr("gallery-not-found"));
            return;
        }

        // The brand with the most controllers first, by name when they have as many.
        let mut brands: Vec<_> = all.chunk_by(|a, b| a[0] == b[0]).collect();
        brands.sort_by_key(|b| std::cmp::Reverse(b.chunk_by(same_tile).count()));

        style::steady_scroll(ui, egui::ScrollArea::vertical().auto_shrink(false), |ui| {
            for brand in brands {
                ui.heading(&brand[0][0]);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(style::SPACE_S);
                    for same in brand.chunk_by(same_tile) {
                        let plugged = same.iter().find(|p| connected.contains_key(&p[2]));
                        let [_, name, id, view] = plugged.unwrap_or(&same[0]);
                        let name = version(name).0;
                        let on = plugged.is_some();
                        if self.tile(ui, i18n, name, id, view, on).clicked() {
                            self.gallery_open = Some(id.clone());
                            self.picture_side.clear();
                        }
                    }
                });
                ui.add_space(style::SPACE_L);
            }
        });
    }

    /// One controller of the overview: its picture, its name and whether it is connected.
    fn tile(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        name: &str,
        id: &str,
        view: &str,
        connected: bool,
    ) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(TILE, Sense::click());
        crate::tutorial::mark(ui, "@card", rect);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let visuals = ui.style().interact(&response);
        ui.painter().rect(
            rect,
            6.0,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let line = |bottom: f32, text: &str, color| {
            ui.painter().text(
                Pos2::new(rect.center().x, rect.bottom() - bottom),
                Align2::CENTER_CENTER,
                text,
                egui::TextStyle::Body.resolve(ui.style()),
                color,
            );
        };
        line(34.0, name, ui.visuals().strong_text_color());
        if connected {
            line(15.0, &i18n.tr("gallery-connected"), style::accent(ui));
        }
        let room = Rect::from_min_max(rect.min, rect.max - Vec2::new(0.0, 48.0)).shrink(8.0);
        let pixels = room.size() * ui.ctx().pixels_per_point();
        let pixels = [pixels.x as u32, pixels.y as u32];
        let plugin = self.pictures.as_ref().and_then(|p| p.store.get(id));
        let picture = plugin.and_then(|p| p.pictures.get(view));
        let thumb = picture.and_then(|p| self.thumbs.get(ui.ctx(), id, p, pixels));
        if let Some(texture) = thumb {
            let size = texture.size_vec2();
            let size = size * (room.size() / size).min_elem();
            egui::Image::new(&texture).paint_at(ui, Rect::from_center_size(room.center(), size));
        }
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// One controller: its picture with every control's input.
    fn gallery_device(
        &mut self,
        ui: &mut egui::Ui,
        i18n: &I18n,
        title: &str,
        id: &str,
        versions: &[[&str; 2]],
        connected: Option<&&DeviceState>,
    ) {
        ui.horizontal(|ui| {
            if style::icon_button(ui, true, icon::ARROW_LEFT, &i18n.tr("gallery-back")).clicked() {
                self.gallery_open = None;
            }
            ui.heading(title);
            for [name, other] in versions.iter().filter(|_| versions.len() > 1) {
                if ui.selectable_label(*other == id, *name).clicked() {
                    self.gallery_open = Some(other.to_string());
                }
            }
            if connected.is_some() {
                ui.colored_label(style::accent(ui), i18n.tr("gallery-connected"));
            } else {
                ui.label(RichText::new(i18n.tr("device-disconnected")).weak());
            }
            self.correction_button(ui, i18n, id);
            self.test_button(ui, i18n, id, connected.is_some());
        });
        let pictures = self.pictures.get_or_insert_with(Default::default);
        let Some(shown) = pictures.store.get(id).map(Pictured::of) else {
            return;
        };
        if self.correction.as_ref().is_some_and(|c| c.is_for(id)) {
            self.correct(ui, i18n, title, &shown, connected.copied());
            return;
        }
        if self.button_test.as_ref().is_some_and(|t| t.is_for(id)) {
            self.test_buttons(ui, i18n, title, &shown, connected.copied());
            return;
        }
        // A controller not connected rests.
        let resting = DeviceState::new(gob_input::DeviceInfo {
            axes: (1..=8).collect(),
            ..Default::default()
        });
        let device = connected.copied().unwrap_or(&resting);
        let room = ui.available_height();
        style::steady_scroll(ui, egui::ScrollArea::vertical().auto_shrink(false), |ui| {
            self.picture(ui, i18n, device, &shown, None, None, room);
        });
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::*;

    #[test]
    fn every_controller_opens_connected_or_not() {
        let g29 = DeviceState::new(gob_input::DeviceInfo {
            guid: "00000000-0000-4000-8000-000000000002".into(),
            name: "Logitech G29 Driving Force Racing Wheel".into(),
            vendor_id: 0x046D,
            product_id: 0xC24F,
            axes: (1..=8).collect(),
            buttons: 25,
            ..Default::default()
        });
        let i18n = I18n::new(crate::LANGUAGES, None);
        let mut h = Harness::builder()
            .with_size(Vec2::new(1280.0, 900.0))
            .with_accessibility_check(false)
            .with_context_setup(|ctx| crate::style::install_fonts(ctx, false))
            .build_ui_state(
                move |ui, view: &mut DevicesView| {
                    style::set_toolbar_labels(ui.ctx(), true);
                    view.gallery(ui, &i18n, std::slice::from_ref(&g29));
                },
                DevicesView::default(),
            );
        h.run_steps(3);
        h.get_by_label("X56 Stick");
        let top = |brand: &str| h.get_by_label(brand).rect().top();
        assert!(
            top("Thrustmaster") < top("Logitech"),
            "most controllers first"
        );
        assert!(top("Logitech") < top("Honeycomb"));
        h.get_by_label("G29 Driving Force").click_accesskit();
        h.run_steps(3);
        h.get_by_label("Connected");
        h.get_by_label("Steering wheel");
        h.get_by_label_contains("All controllers").click();
        h.run_steps(3);
        h.get_by_label("Extreme 3D Pro").click_accesskit();
        h.run_steps(3);
        h.get_by_label("Not connected");
        h.get_by_label("POV");
        h.get_by_label_contains("All controllers").click();
        h.run_steps(3);
        // One tile for both versions, chosen inside it.
        h.get_by_label("G923").click_accesskit();
        h.run_steps(3);
        h.get_by_label("Triangle");
        h.get_by_label("Xbox").click();
        h.run_steps(3);
        assert!(h.query_by_label("Triangle").is_none());
        h.get_by_label_contains("All controllers").click();
        for (search, there, gone) in [
            ("thrustmaster", "T.16000M", "X56 Stick"),
            ("T16000m", "T.16000M", "HOTAS Cougar"),
            ("logitech g29", "G29 Driving Force", "X56 Stick"),
        ] {
            h.state_mut().gallery_search = search.into();
            h.run_steps(3);
            h.get_by_label(there);
            assert!(h.query_by_label(gone).is_none(), "{search}");
        }
        h.state_mut().gallery_search = "nothing like it".into();
        h.run_steps(3);
        h.get_by_label_contains("No controller matches");
    }
}
