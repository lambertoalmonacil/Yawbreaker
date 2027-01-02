use std::cell::Cell;

use eframe::egui::{Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gob_i18n::I18n;

use super::*;
use crate::app::Page;

#[test]
fn all_steps_have_their_texts() {
    let i18n = I18n::new(crate::LANGUAGES, None);
    for tour in &TOURS {
        assert!(!tour.steps.is_empty());
        for step in tour.steps {
            let parts = step.at.iter().filter(|k| !k.starts_with('@'));
            for key in parts.chain(step.text).chain([&step.title(), &tour.name]) {
                assert_ne!(&i18n.tr(key), key, "{}: {key:?}", tour.name);
            }
        }
    }
}

#[test]
fn every_page_has_a_tour() {
    use Page::*;
    for page in [Devices, VJoy, Viewer, Gallery, Calibration, Game, Settings] {
        assert!(of_page(page, false).is_some(), "{page:?}");
    }
    assert!(of_page(Apps, false).is_none() && of_page(Apps, true).is_some());
    assert!(general().general);
}

#[test]
fn the_card_leaves_the_part_free() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 600.0));
    let size = vec2(400.0, 260.0);
    for x in [0.0, 300.0, 550.0, 1090.0] {
        for y in [0.0, 200.0, 290.0, 560.0] {
            let part = Rect::from_min_size(pos2(x, y), vec2(110.0, 40.0));
            let card = place(screen, part, size);
            assert!(screen.contains_rect(card) && !card.intersects(part));
            let logo = emblem_place(screen, card, part);
            assert!(screen.contains(logo) && !part.contains(logo), "{part:?}");
        }
    }
}

#[test]
fn the_menu_starts_a_tour() {
    let i18n = I18n::new(crate::LANGUAGES, None);
    let chosen = Cell::new(None);
    let mut h = Harness::builder()
        .with_size(vec2(600.0, 700.0))
        .with_accessibility_check(false)
        .with_context_setup(|ctx| style::install_fonts(ctx, false))
        .build_ui(|ui| {
            style::set_toolbar_labels(ui.ctx(), true);
            if let Some(tour) = menu(ui, &i18n, Page::Calibration, false) {
                chosen.set(Some(tour.name));
            }
        });
    h.get_by_label_contains(&i18n.tr("tb-tutorial"))
        .click_accesskit();
    h.run_steps(5);
    // Advanced pages' tours wait for the advanced mode.
    assert!(h.query_by_label_contains(&i18n.tr("tour-macros")).is_none());
    h.get_by_label_contains(&i18n.tr("tour-calibration"))
        .click_accesskit();
    h.run_steps(5);
    assert_eq!(chosen.get(), Some("tour-calibration"));
}
