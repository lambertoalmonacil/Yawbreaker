//! The small pictures of the Controllers page's tiles, made on a thread of their own: there are
//! many of them, and the window must not wait.

use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use gob_devices::{Palette, Picture};

use super::*;

/// Plugin id, dark theme and the pixels it has to fit in.
type Key = (String, bool, [u32; 2]);
/// The thread's work to do and what it has ready.
type Worker = (Sender<(Key, Picture)>, Receiver<(Key, ColorImage)>);

#[derive(Default)]
pub(super) struct Thumbs {
    /// `None` while it is made, and for a picture that cannot be read.
    made: HashMap<Key, Option<TextureHandle>>,
    worker: Option<Worker>,
    /// The device plugins the pictures are from ([`crate::mapping::store::loaded`]).
    loaded: u64,
}

impl Thumbs {
    /// Once per frame: takes over what is ready.
    pub fn update(&mut self, ctx: &Context) {
        let loaded = crate::mapping::store::loaded();
        if self.loaded != loaded {
            // With its worker: what that still makes is from the old plugins.
            *self = Self {
                loaded,
                ..Self::default()
            };
        }
        let Some((_, ready)) = &self.worker else {
            return;
        };
        for (key, image) in ready.try_iter() {
            let texture = ctx.load_texture(&key.0, image, TextureOptions::LINEAR);
            self.made.insert(key, Some(texture));
        }
    }

    /// The picture of plugin `id` within `room` pixels, once it is made.
    pub fn get(
        &mut self,
        ctx: &Context,
        id: &str,
        picture: &Picture,
        room: [u32; 2],
    ) -> Option<TextureHandle> {
        let key = (id.to_string(), ctx.global_style().visuals.dark_mode, room);
        if let Some(made) = self.made.get(&key) {
            return made.clone();
        }
        let (jobs, _) = self.worker.get_or_insert_with(|| start(ctx.clone()));
        // A worker that is gone leaves the tile without a picture.
        let _ = jobs.send((key.clone(), picture.clone()));
        self.made.insert(key, None);
        None
    }
}

/// The thread ends with its `Thumbs`.
fn start(ctx: Context) -> Worker {
    let (jobs, todo) = channel::<(Key, Picture)>();
    let (done, ready) = channel();
    let work = move || {
        for (key, picture) in todo {
            let palette = if key.1 {
                Palette::dark()
            } else {
                Palette::light()
            };
            let mut rgba = match picture.rasterize(&palette, 1.0) {
                Ok(rgba) => rgba.shrunk(key.2),
                Err(e) => {
                    log::warn!("device plugin {}: {e}", key.0);
                    continue;
                }
            };
            rgba.lift_blacks();
            let size = rgba.size.map(|n| n as usize);
            let image = ColorImage::from_rgba_premultiplied(size, &rgba.pixels);
            if done.send((key, image)).is_err() {
                return;
            }
            ctx.request_repaint();
        }
    };
    let thread = std::thread::Builder::new().name("thumbnails".into());
    if let Err(e) = thread.spawn(work) {
        log::error!("thumbnails: {e}");
    }
    (jobs, ready)
}
