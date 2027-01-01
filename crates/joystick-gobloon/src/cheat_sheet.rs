//! A sheet to print: a controller's pictures with what each control does, one page per picture,
//! as a PDF. Every page is drawn as an SVG, by the library that draws the device pictures, with
//! the system's fonts; that takes a moment, so a thread does it ([`save`]) and the app tells the
//! user when it is done ([`done`]).

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use eframe::egui::{self, Vec2};
use gob_devices::{DevicePlugin, Input, Palette, Picture, Side};
use gob_i18n::I18n;

use crate::devices_view::{Room, arrange, control_name, view_name};

/// An A4 page on its side, in tenths of a millimeter: also its pixels (254 per inch).
const PAGE: [f32; 2] = [2970.0, 2100.0];
const MARGIN: f32 = 80.0;
/// The title's height, and the credit's under the picture.
const HEAD: f32 = 120.0;
const FOOT: f32 = 50.0;
const COLUMN: f32 = 800.0;
/// Between the picture and the cards: the lines bend there.
const GAP: f32 = 70.0;
const PAD: f32 = 14.0;
/// Letters as big as fit, within these.
const LETTERS: [f32; 2] = [36.0, 20.0];
/// [`arrange`] counts in screen points, which are about so many of ours.
const POINT: f32 = 3.0;

#[derive(Clone)]
struct Card {
    at: Vec2,
    left: bool,
    title: String,
    lines: Vec<String>,
}

struct Page {
    title: String,
    picture: Picture,
    size: Vec2,
    credit: String,
    cards: Vec<Card>,
}

pub struct Sheet(Vec<Page>);

impl Sheet {
    /// The pictures of `plugin` titled `title`; `says`: what an input does, a line each. Only the
    /// controls that do something are on it; `None` when none does.
    pub fn new(
        i18n: &I18n,
        plugin: &DevicePlugin,
        title: &str,
        says: impl Fn(Input) -> Vec<String>,
    ) -> Option<Self> {
        let views = &plugin.manifest.views;
        let pages = views.iter().filter_map(|view| {
            let picture = plugin.pictures.get(&view.id)?;
            let [_, _, w, h] = picture.bounds()?;
            let cards: Vec<Card> = (plugin.manifest.controls.iter())
                .filter(|c| c.view == view.id)
                .filter_map(|c| {
                    let mut lines = Vec::new();
                    for part in c.parts() {
                        let Some(input) = plugin.inputs.get(&c.id, part) else {
                            continue;
                        };
                        let label = part_label(i18n, part);
                        lines.extend(says(input).into_iter().map(|line| {
                            let line = printable(&line);
                            format!("{label} {line}").trim().to_string()
                        }));
                    }
                    lines.dedup();
                    (!lines.is_empty()).then(|| Card {
                        at: Vec2::from(c.at),
                        left: c.side == Side::Left,
                        title: printable(&control_name(i18n, c)),
                        lines,
                    })
                })
                .collect();
            let several = views.len() > 1;
            let side = several.then(|| format!(" - {}", view_name(i18n, &view.name)));
            (!cards.is_empty()).then(|| Page {
                title: printable(&format!("{title}{}", side.unwrap_or_default())),
                picture: picture.clone(),
                size: Vec2::new(w, h),
                credit: plugin.manifest.credit.clone().unwrap_or_default(),
                cards,
            })
        });
        let pages: Vec<Page> = pages.collect();
        (!pages.is_empty()).then_some(Self(pages))
    }

    pub fn write_to(&self, file: &Path) -> Result<(), String> {
        gob_core::file::write_whole(file, &self.pdf()?).map_err(|e| e.to_string())
    }

    fn pdf(&self) -> Result<Vec<u8>, String> {
        let pages: Result<Vec<_>, String> = self
            .0
            .iter()
            .map(|p| gob_devices::rasterize_svg(&p.svg()?, 1.0, Some([255; 3])))
            .collect();
        pdf(&pages?)
    }
}

/// A part's short name; the icons of the screen are in no font of the system.
fn part_label(i18n: &I18n, part: &str) -> String {
    match part {
        "up" => "↑".into(),
        "right" => "→".into(),
        "down" => "↓".into(),
        "left" => "←".into(),
        "cw" => "↻".into(),
        "ccw" => "↺".into(),
        part => crate::game_view::part_label(i18n, part),
    }
}

/// `text` without the program's own icons and what XML does not take.
fn printable(text: &str) -> String {
    let text: String = text
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{fffe}'..='\u{ffff}')
        })
        .collect();
    text.trim().to_string()
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// About how wide `c` is, as a share of the letters' height.
/// shortcut: a guess for the system's font, measure with the font if texts ever touch the edge.
fn width(c: char) -> f32 {
    match c {
        '\u{1100}'.. => 1.0,
        'm' | 'w' | 'M' | 'W' | '@' | '%' => 0.9,
        'i' | 'l' | 'j' | 'I' | ' ' | '.' | ',' | ':' | '\'' => 0.32,
        c if c.is_uppercase() => 0.7,
        _ => 0.57,
    }
}

/// `text` in lines at most `room` letters' heights wide, broken at spaces where there are any.
fn wrap(text: &str, room: f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut used = 0.0;
    for word in text.split_inclusive(' ') {
        let wide: f32 = word.trim_end().chars().map(width).sum();
        if used > 0.0 && used + wide > room {
            lines.push(String::new());
            used = 0.0;
        }
        for c in word.chars() {
            if used + width(c) > room && c != ' ' {
                lines.push(String::new());
                used = 0.0;
            }
            used += width(c);
            lines.last_mut().expect("one at least").push(c);
        }
    }
    lines
}

/// `picture` inside an SVG: a photo as it is, since a drawing in a drawing may hold none.
fn embedded(picture: &Picture) -> Result<String, String> {
    let photo = |file: &Path| std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()));
    let (kind, bytes) = match picture {
        Picture::Png { file, .. } => ("png", photo(file)?),
        Picture::Jpeg { file, .. } => ("jpeg", photo(file)?),
        Picture::Svg(_) => ("svg+xml", picture.as_svg(&Palette::light())?.into_bytes()),
    };
    let bytes = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
    Ok(format!("data:image/{kind};base64,{bytes}"))
}

impl Page {
    fn svg(&self) -> Result<String, String> {
        let room = PAGE[1] - 2.0 * MARGIN - HEAD - FOOT;
        let inner = PAGE[0] - 2.0 * (MARGIN + COLUMN + GAP);
        let scale = (inner / self.size.x).min(room / self.size.y);
        let photo = self.size * scale;
        // The biggest letters all cards fit with; with the smallest the page gets longer.
        let mut letters = LETTERS[0];
        let (places, heights, texts, bottom) = loop {
            let line = letters * 1.3;
            let texts: Vec<Vec<String>> = self
                .cards
                .iter()
                .map(|c| {
                    let wide = (COLUMN - 2.0 * PAD) / letters;
                    c.lines.iter().flat_map(|l| wrap(l, wide)).collect()
                })
                .collect();
            let heights: Vec<f32> = texts
                .iter()
                .map(|t| (t.len() + 1) as f32 * line + 2.0 * PAD)
                .collect();
            let places = arrange(
                &(self.cards.iter())
                    .map(|c| c.at * scale / POINT)
                    .collect::<Vec<_>>(),
                &heights.iter().map(|h| h / POINT).collect::<Vec<_>>(),
                &self.cards.iter().map(|c| c.left).collect::<Vec<_>>(),
                &Room {
                    height: room / POINT,
                    bends: [-GAP / 2.0 / POINT, (photo.x + GAP / 2.0) / POINT],
                    title: (PAD + line / 2.0) / POINT,
                },
            );
            let bottom = places
                .iter()
                .zip(&heights)
                .fold(0.0f32, |b, (p, h)| b.max(p.1 * POINT + h));
            if bottom <= room || letters <= LETTERS[1] {
                break (places, heights, texts, bottom.max(room));
            }
            letters -= 2.0;
        };
        let line = letters * 1.3;
        let (w, h) = (PAGE[0], bottom + 2.0 * MARGIN + HEAD + FOOT);
        let top = MARGIN + HEAD;
        let left = (w - photo.x) / 2.0;
        let image = embedded(&self.picture)?;
        let mut svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="Segoe UI, Noto Sans, DejaVu Sans, Arial, sans-serif" fill="#111">
<text x="{MARGIN}" y="{}" font-size="60" font-weight="bold">{}</text>
<text x="{}" y="{}" font-size="26" fill="#555" text-anchor="end">Yawbreaker</text>
<image x="{left}" y="{top}" width="{}" height="{}" href="{image}"/>
<text x="{}" y="{}" font-size="22" fill="#555" text-anchor="middle">{}</text>
"##,
            MARGIN + 55.0,
            escaped(&self.title),
            w - MARGIN,
            MARGIN + 55.0,
            photo.x,
            photo.y,
            w / 2.0,
            h - MARGIN,
            escaped(&printable(&self.credit)),
        );
        let write = |svg: &mut String, text: std::fmt::Arguments| {
            svg.write_fmt(text).map_err(|e| e.to_string())
        };
        for (((c, place), height), lines) in
            self.cards.iter().zip(&places).zip(&heights).zip(&texts)
        {
            let y = top + place.1 * POINT;
            // The edge towards the picture, and where the line bends.
            let (x, edge, bend) = if place.0 == 0 {
                let x = left - GAP - COLUMN;
                (x, x + COLUMN, left - GAP / 2.0)
            } else {
                let x = left + photo.x + GAP;
                (x, x, x - GAP / 2.0)
            };
            let (sx, sy) = (left + c.at.x * scale, top + c.at.y * scale);
            let middle = y + PAD + line / 2.0;
            write(
                &mut svg,
                format_args!(
                    r##"<polyline points="{edge},{middle} {bend},{middle} {sx},{sy}" fill="none" stroke="#fff" stroke-width="7"/>
<polyline points="{edge},{middle} {bend},{middle} {sx},{sy}" fill="none" stroke="#3a7d0a" stroke-width="3"/>
<circle cx="{sx}" cy="{sy}" r="11" fill="#fff" stroke="#3a7d0a" stroke-width="5"/>
<rect x="{x}" y="{y}" width="{COLUMN}" height="{height}" rx="10" fill="#fff" stroke="#888" stroke-width="2"/>
<text x="{}" y="{}" font-size="{letters}" font-weight="bold">{}</text>
"##,
                    x + PAD,
                    y + PAD + letters,
                    escaped(&c.title),
                ),
            )?;
            for (n, text) in lines.iter().enumerate() {
                write(
                    &mut svg,
                    format_args!(
                        "<text x=\"{}\" y=\"{}\" font-size=\"{letters}\">{}</text>\n",
                        x + PAD,
                        y + PAD + letters + (n + 1) as f32 * line,
                        escaped(text.trim_end()),
                    ),
                )?;
            }
        }
        svg.push_str("</svg>");
        Ok(svg)
    }
}

/// A PDF with a picture on each page, as wide as an A4 page on its side.
fn pdf(pages: &[gob_devices::Rgba]) -> Result<Vec<u8>, String> {
    const WIDTH: f32 = 841.89;
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut starts = Vec::new();
    let mut object = |out: &mut Vec<u8>, head: String, stream: Option<&[u8]>| {
        starts.push(out.len());
        out.extend(format!("{} 0 obj\n{head}\n", starts.len()).bytes());
        if let Some(stream) = stream {
            out.extend(b"stream\n");
            out.extend(stream);
            out.extend(b"\nendstream\n");
        }
        out.extend(b"endobj\n");
    };
    object(&mut out, "<</Type/Catalog/Pages 2 0 R>>".into(), None);
    // Three objects for each page, after the first two.
    let kids: String = (0..pages.len())
        .map(|n| format!("{} 0 R ", 3 + n * 3))
        .collect();
    let list = format!("<</Type/Pages/Kids[{kids}]/Count {}>>", pages.len());
    object(&mut out, list, None);
    for (n, page) in pages.iter().enumerate() {
        let [w, h] = page.size;
        let height = WIDTH * h as f32 / w as f32;
        let (image, content) = (4 + n * 3, 5 + n * 3);
        object(
            &mut out,
            format!(
                "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {WIDTH} {height}]/Contents {content} 0 R\
                 /Resources<</XObject<</I {image} 0 R>>>>>>"
            ),
            None,
        );
        let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        let rgb: Vec<u8> = (page.pixels.as_chunks::<4>().0.iter())
            .flat_map(|[r, g, b, _]| [*r, *g, *b])
            .collect();
        let packed = zlib.write_all(&rgb).and_then(|()| zlib.finish());
        let packed = packed.map_err(|e| e.to_string())?;
        object(
            &mut out,
            format!(
                "<</Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceRGB\
                 /BitsPerComponent 8/Filter/FlateDecode/Length {}>>",
                packed.len()
            ),
            Some(&packed),
        );
        let draw = format!("{WIDTH} 0 0 {height} 0 0 cm /I Do");
        let head = format!("<</Length {}>>", draw.len());
        object(&mut out, head, Some(draw.as_bytes()));
    }
    let table = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", starts.len() + 1).bytes());
    for start in &starts {
        out.extend(format!("{start:010} 00000 n \n").bytes());
    }
    let size = starts.len() + 1;
    out.extend(
        format!("trailer\n<</Size {size}/Root 1 0 R>>\nstartxref\n{table}\n%%EOF\n").bytes(),
    );
    Ok(out)
}

/// The last sheet written, until the app tells the user.
static DONE: Mutex<Option<Result<PathBuf, String>>> = Mutex::new(None);

pub fn done() -> Option<Result<PathBuf, String>> {
    DONE.lock().ok()?.take()
}

/// Asks where to save `sheet` and writes it on a thread.
pub fn save(ctx: &egui::Context, sheet: Sheet, name: &str) {
    let name: String = name
        .chars()
        .map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c })
        .collect();
    let Some(to) = rfd::FileDialog::new()
        .set_file_name(format!("{name}.pdf"))
        .add_filter("PDF", &["pdf"])
        .save_file()
    else {
        return;
    };
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let result = sheet.write_to(&to);
        if let Err(e) = &result {
            log::error!("cheat sheet {}: {e}", to.display());
        }
        if let Ok(mut done) = DONE.lock() {
            *done = Some(result.map(|()| to));
        }
        ctx.request_repaint();
    });
}

/// The button that makes a sheet.
pub fn button(ui: &mut egui::Ui, i18n: &I18n) -> bool {
    let text = format!("{}  {}", crate::style::icon::PRINTER, i18n.tr("sheet-make"));
    ui.button(text)
        .on_hover_text(i18n.tr("sheet-make-tip"))
        .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_break_at_spaces_and_lose_nothing() {
        let text = "Toggle the landing system and Verylongwordwithoutanyspaces 起落架起落架起落架";
        let lines = wrap(text, 8.0);
        assert_eq!(lines.concat(), text);
        assert!(lines.len() > 5);
        for line in &lines {
            let wide: f32 = line.trim_end().chars().map(width).sum();
            assert!(wide <= 8.0, "{line}");
        }
        assert_eq!(wrap("short", 8.0), ["short"]);
    }

    #[test]
    fn a_controller_becomes_a_pdf_with_a_page_per_picture() {
        let i18n = I18n::new(crate::LANGUAGES, None);
        let pictures = crate::mapping::Mapper::default();
        let plugin = pictures
            .store
            .catalog
            .plugins
            .iter()
            .find(|p| p.id() == "logitech-x56-throttle")
            .expect("plugin");
        assert!(Sheet::new(&i18n, plugin, "Empty", |_| Vec::new()).is_none());
        let sheet = Sheet::new(&i18n, plugin, "X-56 <&> Star Citizen", |input| {
            vec![
                format!("Acción de prueba para {input}, 测试 시험"),
                "M2: otra cosa".into(),
            ]
        })
        .expect("a sheet");
        assert_eq!(sheet.0.len(), plugin.manifest.views.len());
        // The photo is there: the middle of the page is not just paper and lines.
        let svg = sheet.0[0].svg().expect("draws");
        let page = gob_devices::rasterize_svg(&svg, 0.1, Some([255; 3])).expect("draws");
        let dark = |p: &&[u8; 4]| p[0] < 100;
        let dark = page.pixels.as_chunks::<4>().0.iter().filter(dark).count();
        assert!(dark > page.pixels.len() / 4 / 20, "{dark}");
        let pdf = sheet.pdf().expect("draws");
        assert!(pdf.starts_with(b"%PDF-") && pdf.ends_with(b"%%EOF\n"));
        // The table at the end points at the objects.
        let text = String::from_utf8_lossy(&pdf[pdf.len() - 800..]).into_owned();
        let start = text.split("startxref\n").nth(1).expect("table");
        let start: usize = start.lines().next().expect("line").parse().expect("number");
        assert!(pdf[start..].starts_with(b"xref\n"));
    }
}
