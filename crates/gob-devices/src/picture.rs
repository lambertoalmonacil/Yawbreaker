//! A view's picture: a photo of the device (PNG with a transparent background, or JPEG) or an
//! SVG drawing.
//! Hotspots are in the picture's own units: pixels of a photo, the viewBox of a drawing.

use std::io::Read;
use std::path::{Path, PathBuf};

use crate::svg::{Palette, themed, view_box};

/// Photos stay in their files until drawn: all plugins' together are tens of megabytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    /// A PNG file and its size in pixels.
    Png {
        file: PathBuf,
        size: [u32; 2],
    },
    /// A JPEG file and its size in pixels (no transparency: shot on the page's background).
    Jpeg {
        file: PathBuf,
        size: [u32; 2],
    },
    Svg(String),
}

impl Picture {
    /// Reads a `.png` or `.svg` file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let name = path.display();
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match extension.as_str() {
            "png" => {
                let mut start = Vec::new();
                std::fs::File::open(path)
                    .and_then(|f| f.take(24).read_to_end(&mut start))
                    .map_err(|e| format!("{name}: {e}"))?;
                let size = png_size(&start).ok_or_else(|| format!("{name}: not a PNG"))?;
                let file = path.to_path_buf();
                Ok(Self::Png { file, size })
            }
            "jpg" | "jpeg" => {
                let bytes = std::fs::read(path).map_err(|e| format!("{name}: {e}"))?;
                let size = jpeg_size(&bytes).ok_or_else(|| format!("{name}: not a JPEG"))?;
                let file = path.to_path_buf();
                Ok(Self::Jpeg { file, size })
            }
            "svg" => std::fs::read_to_string(path)
                .map(Self::Svg)
                .map_err(|e| format!("{name}: {e}")),
            _ => Err(format!("{name}: pictures are .png, .jpg or .svg")),
        }
    }

    /// x, y, width, height of the picture in hotspot units.
    pub fn bounds(&self) -> Option<[f32; 4]> {
        match self {
            Self::Png { size: [w, h], .. } | Self::Jpeg { size: [w, h], .. } => {
                Some([0.0, 0.0, *w as f32, *h as f32])
            }
            Self::Svg(svg) => view_box(svg),
        }
    }
}

impl Picture {
    /// The picture as SVG: a drawing themed, a photo embedded as an image.
    pub fn as_svg(&self, palette: &Palette) -> Result<String, String> {
        let (mime, file, [w, h]) = match self {
            Self::Svg(svg) => return Ok(themed(svg, palette)),
            Self::Png { file, size } => ("image/png", file, size),
            Self::Jpeg { file, size } => ("image/jpeg", file, size),
        };
        Ok(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}"><image width="{w}" height="{h}" href="data:{mime};base64,{}"/></svg>"#,
            base64(&read(file)?)
        ))
    }

    /// Pixels to show: a photo at its own size, a drawing `scale` times its viewBox.
    pub fn rasterize(&self, palette: &Palette, scale: f32) -> Result<Rgba, String> {
        let scale = match self {
            Self::Svg(_) => scale,
            Self::Jpeg { .. } => 1.0,
            Self::Png { file, .. } => {
                let pixmap = resvg::tiny_skia::Pixmap::decode_png(&read(file)?)
                    .map_err(|e| format!("{}: {e}", file.display()))?;
                return Ok(Rgba {
                    size: [pixmap.width(), pixmap.height()],
                    pixels: pixmap.take(),
                });
            }
        };
        rasterize_svg(&self.as_svg(palette)?, scale, None)
    }
}

fn read(file: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))
}

/// Premultiplied RGBA pixels, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    pub size: [u32; 2],
    pub pixels: Vec<u8>,
}

impl Rgba {
    /// Made smaller to fit in `room`, each pixel the average of those it stands for; a picture
    /// that fits already stays as it is.
    pub fn shrunk(self, room: [u32; 2]) -> Self {
        let [w, h] = self.size.map(|n| n as usize);
        let part = |i: usize| f64::from(room[i].max(1)) / f64::from(self.size[i].max(1));
        let scale = part(0).min(part(1));
        if scale >= 1.0 {
            return self;
        }
        let small = |n: usize| ((n as f64 * scale).round() as usize).max(1);
        let (sw, sh) = (small(w), small(h));
        let span = |i: usize, n: usize, of: usize| {
            let from = i * n / of;
            from..((i + 1) * n / of).max(from + 1)
        };
        let mut pixels = Vec::with_capacity(sw * sh * 4);
        for y in 0..sh {
            for x in 0..sw {
                let (across, down) = (span(x, w, sw), span(y, h, sh));
                let count = (across.len() * down.len()) as u32;
                let mut sum = [0u32; 4];
                for row in down {
                    let row = &self.pixels[(row * w + across.start) * 4..][..across.len() * 4];
                    for p in row.as_chunks::<4>().0 {
                        for (sum, c) in sum.iter_mut().zip(p) {
                            *sum += u32::from(*c);
                        }
                    }
                }
                pixels.extend(sum.map(|s| ((s + count / 2) / count) as u8));
            }
        }
        Self {
            size: [sw as u32, sh as u32],
            pixels,
        }
    }

    /// Windows shows what is behind a window through pixels that are (nearly) black in some
    /// cases (transparent windows, window captures): the darkest parts of a photo would show as
    /// specks. A floor a little above black keeps them dark and opaque.
    pub fn lift_blacks(&mut self) {
        const FLOOR: u16 = 16;
        for p in self.pixels.as_chunks_mut::<4>().0 {
            let floor = (FLOOR * u16::from(p[3]) / 255) as u8;
            for c in &mut p[..3] {
                *c = (*c).max(floor);
            }
        }
    }
}

/// Renders `svg` at `scale` over `background` (transparent without one).
pub fn rasterize_svg(svg: &str, scale: f32, background: Option<[u8; 3]>) -> Result<Rgba, String> {
    use resvg::{tiny_skia, usvg};
    let mut options = usvg::Options::default();
    // Slow (every font of the system), and few drawings have texts.
    if svg.contains("<text") {
        options.fontdb_mut().load_system_fonts();
    }
    let tree = usvg::Tree::from_str(svg, &options).map_err(|e| e.to_string())?;
    let size = tree
        .size()
        .to_int_size()
        .scale_by(scale)
        .ok_or("empty picture")?;
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height()).ok_or("empty picture")?;
    if let Some([r, g, b]) = background {
        pixmap.fill(tiny_skia::Color::from_rgba8(r, g, b, 255));
    }
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(Rgba {
        size: [size.width(), size.height()],
        pixels: pixmap.take(),
    })
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Width and height from a PNG's IHDR chunk.
pub fn png_size(bytes: &[u8]) -> Option<[u32; 2]> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < 24 || !bytes.starts_with(SIGNATURE) || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let number = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    Some([number(16), number(20)])
}

/// Width and height from a JPEG's start-of-frame segment.
pub fn jpeg_size(bytes: &[u8]) -> Option<[u32; 2]> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut at = 2;
    while at + 9 < bytes.len() {
        if bytes[at] != 0xFF {
            return None;
        }
        let marker = bytes[at + 1];
        let length = usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
        // SOF0..SOF15 except DHT (C4), JPG (C8) and DAC (CC).
        if (0xC0..=0xCF).contains(&marker) && ![0xC4, 0xC8, 0xCC].contains(&marker) {
            let h = u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]);
            let w = u16::from_be_bytes([bytes[at + 7], bytes[at + 8]]);
            return Some([u32::from(w), u32::from(h)]);
        }
        at += 2 + length;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_png_size() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&1200u32.to_be_bytes());
        png.extend_from_slice(&900u32.to_be_bytes());
        assert_eq!(png_size(&png), Some([1200, 900]));
        assert_eq!(png_size(b"GIF89a"), None);
    }

    #[test]
    fn rasterizes_drawings_and_photos() {
        let svg = Picture::Svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 20"><rect class="body" width="10" height="20"/></svg>"#.into(),
        );
        let rgba = svg.rasterize(&Palette::dark(), 2.0).unwrap();
        assert_eq!(rgba.size, [20, 40]);
        assert_eq!(rgba.pixels.len(), 20 * 40 * 4);
        assert_eq!(rgba.pixels[3], 255, "drawn opaque");
        assert_eq!(base64(b"Ma"), "TWE=");
    }

    #[test]
    fn a_picture_shrinks_to_the_average_of_its_pixels() {
        // 4x2: the left half white, the right half see-through.
        let row = [[255u8; 8], [0; 8]].concat();
        let picture = Rgba {
            size: [4, 2],
            pixels: [row.clone(), row].concat(),
        };
        let small = picture.clone().shrunk([2, 5]);
        assert_eq!(small.size, [2, 1]);
        assert_eq!(small.pixels, [[255; 4], [0; 4]].concat());
        assert_eq!(picture.clone().shrunk([1, 1]).pixels, [128; 4]);
        assert_eq!(picture.clone().shrunk([9, 9]), picture);
    }

    #[test]
    fn reads_jpeg_size() {
        // SOI, an APP0 segment of 4 bytes, SOF0 with height 600 and width 800.
        let jpeg = [
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x02,
            0x58, 0x03, 0x20, 0x03,
        ];
        assert_eq!(jpeg_size(&jpeg), Some([800, 600]));
        assert_eq!(jpeg_size(b"GIF89a"), None);
    }
}
