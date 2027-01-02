//! What the app does for the guided tours (`tutorial`): shows what each step talks about.

use super::*;
use crate::tutorial::{Scene, Tour, Tutorial};

impl JoystickGobloonApp {
    pub(super) fn start_tour(&mut self, tour: &'static Tour) {
        // Pages in windows of their own come back: the tour points at them here.
        match tour.page {
            Page::Viewer => self.viewer_window = false,
            Page::Calibration => self.calibration_window = false,
            Page::Game => self.game_window = false,
            _ => {}
        }
        self.tutorial = Some(Tutorial::new(tour, self.settings.advanced));
    }

    /// Before the window is drawn: goes to what this step shows; F1 starts the page's first tour.
    pub(super) fn tutorial_scene(&mut self, ctx: &egui::Context) -> Option<Scene> {
        if self.tutorial.is_none()
            && self.welcome.is_none()
            && !crate::key_capture::recording(ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F1))
            && let Some(tour) = crate::tutorial::of_page(self.page, self.settings.advanced)
        {
            self.start_tour(tour);
        }
        let tutorial = self.tutorial.as_ref()?;
        tutorial.begin(ctx, &self.i18n);
        let scene = tutorial.scene();
        self.page = match scene {
            Scene::Page(page) => page,
            Scene::Settings(tab) => {
                self.settings_tab = tab;
                Page::Settings
            }
            Scene::Profile | Scene::Input(..) => Page::Devices,
            Scene::Calibration => Page::Calibration,
            Scene::Script => Page::Scripts,
        };
        Some(scene)
    }

    /// Draws the page with the sample instead of the user's own things, where the step wants it.
    pub(super) fn tutorial_page(&mut self, ui: &mut egui::Ui, scene: Scene) -> bool {
        let Some(tutorial) = &mut self.tutorial else {
            return false;
        };
        let demo = &mut tutorial.demo;
        match scene {
            Scene::Profile => demo.profile(ui, &self.i18n, &self.settings, None),
            Scene::Input(ty, id) => demo.profile(ui, &self.i18n, &self.settings, Some((ty, id))),
            Scene::Calibration => demo.calibration(ui, &self.i18n),
            Scene::Script => demo.scripts(ui, &self.i18n),
            Scene::Page(_) | Scene::Settings(_) => return false,
        }
        true
    }

    /// Over the window, once everything in it is drawn.
    pub(super) fn show_tutorial(&mut self, ctx: &egui::Context) {
        if let Some(tutorial) = &mut self.tutorial
            && tutorial.show(ctx, &self.i18n)
        {
            self.tutorial = None;
            Tutorial::end(ctx);
        }
    }
}

#[cfg(debug_assertions)]
impl JoystickGobloonApp {
    /// Opens a step for a screenshot (`JOYSTICK_GOBLOON_START_PAGE=tour-<tour>-<step>`).
    pub(super) fn debug_tour(&mut self, name: &str) {
        let mut at = name.split('-').skip(1).map(|n| n.parse().unwrap_or(0));
        let (tour, step) = (at.next().unwrap_or(0), at.next().unwrap_or(0));
        self.start_tour(&crate::tutorial::TOURS[tour]);
        if let Some(t) = &mut self.tutorial {
            t.jump(step, name == "tour-check");
        }
    }
}
