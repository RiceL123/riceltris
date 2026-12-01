//! Terminal skins. A terminal draws colored cells, not textures, so a skin
//! here is a color palette: `~/.config/riceltris/skins/NAME.toml`, or an image
//! skin made for Jstris / TETR.IO (`NAME.png`), from which each tile's
//! average color is taken. TOML skins:
//!
//! ```toml
//! # Any of these; missing ones keep the default color.
//! I = "#50dce6"
//! J = "#5a6ef0"
//! L = "#f5a03c"
//! O = "#f0d746"
//! S = "#6ed75a"
//! T = "#b95adc"
//! Z = "#eb505f"
//! garbage = "#787882"
//! # Or derive everything from an image skin next to this file:
//! image = "my-jstris-skin.png"
//! format = "jstris"            # or "tetrio" (default: detected from the size)
//! order = "ghost z l o s i j t garbage"   # override the tile order
//! ```

use std::path::{Path, PathBuf};

use ratatui::style::Color;
use riceltris_core::skin::{SkinFormat, parse_order, tile_rects};

/// Board-byte indexed colors: 1..=7 pieces (I J L O S T Z), 8 garbage. 0 unused.
pub type Palette = [Color; 9];

pub const DEFAULT: Palette = [
    Color::Rgb(120, 120, 130),
    Color::Rgb(80, 220, 230),
    Color::Rgb(90, 110, 240),
    Color::Rgb(245, 160, 60),
    Color::Rgb(240, 215, 70),
    Color::Rgb(110, 215, 90),
    Color::Rgb(185, 90, 220),
    Color::Rgb(235, 80, 95),
    Color::Rgb(120, 120, 130),
];

pub fn dir() -> Option<PathBuf> {
    crate::settings::path().and_then(|p| p.parent().map(|d| d.join("skins")))
}

/// Skin names found in the skins directory (sorted), without extensions.
pub fn list() -> Vec<String> {
    let Some(dir) = dir() else { return Vec::new() };
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let ext = p.extension()?.to_str()?.to_ascii_lowercase();
            (ext == "toml" || ext == "png").then(|| p.file_stem()?.to_str().map(String::from)).flatten()
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

fn hex(s: &str) -> Option<Color> {
    let s = s.trim().trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).ok()?;
    match s.len() {
        6 => Some(Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)),
        3 => Some(Color::Rgb(((v >> 8) & 15) as u8 * 17, ((v >> 4) & 15) as u8 * 17, (v & 15) as u8 * 17)),
        _ => None,
    }
}

/// Loads skin `name` ("" or "default" = built-in colors).
pub fn load(name: &str) -> Result<Palette, String> {
    if name.is_empty() || name == "default" {
        return Ok(DEFAULT);
    }
    let dir = dir().ok_or("no config directory")?;
    let toml_path = dir.join(format!("{name}.toml"));
    if toml_path.exists() {
        return load_toml(&toml_path);
    }
    from_image(&dir.join(format!("{name}.png")), None, None)
}

fn load_toml(path: &Path) -> Result<Palette, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let t: toml::Table = text.parse().map_err(|e| format!("{}: {e}", path.display()))?;
    let get = |k: &str| t.get(k).and_then(|v| v.as_str());
    let mut pal = match get("image") {
        Some(img) => {
            let format = get("format").map(|f| SkinFormat::from_name(f).ok_or(format!("unknown format {f}"))).transpose()?;
            let order = get("order").map(|o| parse_order(o).ok_or(format!("bad order: {o}"))).transpose()?;
            from_image(&path.with_file_name(img), format, order)?
        }
        None => DEFAULT,
    };
    for (i, k) in ["", "I", "J", "L", "O", "S", "T", "Z", "garbage"].iter().enumerate().skip(1) {
        if let Some(v) = get(k).or_else(|| get(&k.to_lowercase())) {
            pal[i] = hex(v).ok_or(format!("{}: bad color for {k}: {v}", path.display()))?;
        }
    }
    Ok(pal)
}

/// Average color of each tile of a Jstris / TETR.IO image skin.
pub fn from_image(
    path: &Path,
    format: Option<SkinFormat>,
    order: Option<Vec<riceltris_core::skin::Tile>>,
) -> Result<Palette, String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(|e| err(&e))?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| err(&e))?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| err(&e))?;
    let (w, h) = (info.width, info.height);
    let channels = info.color_type.samples();
    let format = format
        .or_else(|| SkinFormat::detect(w, h))
        .ok_or_else(|| err(&format!("can't tell the layout of a {w}x{h} image (want 9:1 Jstris or 12.4:1 TETR.IO); set format in a .toml")))?;
    let order = order.unwrap_or_else(|| format.default_order());
    let mut pal = DEFAULT;
    for (slot, rect) in tile_rects(format, &order, w, h).iter().enumerate().skip(1) {
        let Some((x0, y0, size)) = *rect else { continue };
        let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
        for y in y0..(y0 + size).min(h) {
            for x in x0..(x0 + size).min(w) {
                let i = (y as usize * w as usize + x as usize) * channels;
                let px = &buf[i..i + channels];
                let (pr, pg, pb, a) = match channels {
                    1 => (px[0], px[0], px[0], 255),
                    2 => (px[0], px[0], px[0], px[1]),
                    3 => (px[0], px[1], px[2], 255),
                    _ => (px[0], px[1], px[2], px[3]),
                };
                if a < 128 {
                    continue;
                }
                r += pr as u64;
                g += pg as u64;
                b += pb as u64;
                n += 1;
            }
        }
        if n > 0 {
            pal[slot] = Color::Rgb((r / n) as u8, (g / n) as u8, (b / n) as u8);
        }
    }
    Ok(pal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_png(path: &Path, w: u32, h: u32, color_at: impl Fn(u32) -> [u8; 4]) {
        let file = std::fs::File::create(path).unwrap();
        let mut enc = png::Encoder::new(file, w, h);
        enc.set_color(png::ColorType::Rgba);
        let mut wr = enc.write_header().unwrap();
        let mut data = Vec::new();
        for _y in 0..h {
            for x in 0..w {
                data.extend(color_at(x));
            }
        }
        wr.write_image_data(&data).unwrap();
    }

    #[test]
    fn jstris_image_palette() {
        let dir = std::env::temp_dir().join(format!("riceltris-skin-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("s.png");
        // Tile i is gray level i*20; Jstris order: ghost z l o s i j t garbage.
        write_png(&p, 90, 10, |x| {
            let v = (x / 10) as u8 * 20;
            [v, v, v, 255]
        });
        let pal = from_image(&p, None, None).unwrap();
        assert_eq!(pal[7], Color::Rgb(20, 20, 20), "Z is tile 1");
        assert_eq!(pal[1], Color::Rgb(100, 100, 100), "I is tile 5");
        assert_eq!(pal[8], Color::Rgb(160, 160, 160), "garbage is tile 8");
        std::fs::write(dir.join("t.toml"), "image = \"s.png\"\nT = \"#ff0000\"\n").unwrap();
        let pal = load_toml(&dir.join("t.toml")).unwrap();
        assert_eq!(pal[6], Color::Rgb(255, 0, 0));
        assert_eq!(pal[7], Color::Rgb(20, 20, 20));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
