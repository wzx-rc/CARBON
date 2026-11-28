//! Génère les fonds d'écran des palettes (BMP 24 bits, sans dépendance).
//! Un dégradé radial très doux, tramé pour éviter les bandes.

use crate::model::Palette;
use std::path::{Path, PathBuf};

pub const WIDTH: u32 = 2560;
pub const HEIGHT: u32 = 1440;

struct Glow {
    cx: f32,
    cy: f32,
    radius: f32,
    color: [f32; 3],
    alpha: f32,
}

fn recipe(p: Palette) -> ([f32; 3], Vec<Glow>) {
    match p {
        Palette::Carbone => (
            [18.0, 16.0, 19.0],
            vec![Glow { cx: 0.5, cy: 1.15, radius: 0.85, color: [238.0, 235.0, 240.0], alpha: 0.055 }],
        ),
        Palette::DarkMatte => (
            [14.0, 15.0, 20.0],
            vec![
                Glow { cx: 0.85, cy: -0.10, radius: 0.70, color: [238.0, 106.0, 62.0], alpha: 0.10 },
                Glow { cx: 0.0, cy: 1.05, radius: 0.65, color: [74.0, 94.0, 150.0], alpha: 0.22 },
            ],
        ),
        Palette::WhiteMatte => (
            [243.0, 243.0, 245.0],
            vec![Glow { cx: 0.5, cy: -0.2, radius: 0.9, color: [255.0, 255.0, 255.0], alpha: 0.6 }],
        ),
    }
}

pub fn file_for(data_dir: &Path, p: Palette) -> PathBuf {
    data_dir.join(format!("fond-{}.bmp", p.slug()))
}

/// Écrit le fond de la palette s'il n'existe pas encore et renvoie son chemin.
pub fn ensure(data_dir: &Path, p: Palette) -> std::io::Result<PathBuf> {
    let path = file_for(data_dir, p);
    if !path.exists() {
        std::fs::create_dir_all(data_dir)?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, render_bmp(p, WIDTH, HEIGHT))?;
        std::fs::rename(&tmp, &path)?;
    }
    Ok(path)
}

pub fn render_bmp(p: Palette, w: u32, h: u32) -> Vec<u8> {
    let (base, glows) = recipe(p);
    let row = ((w * 3 + 3) / 4) * 4;
    let data_len = row * h;
    let mut out = Vec::with_capacity(54 + data_len as usize);
    // En-tête BITMAPFILEHEADER + BITMAPINFOHEADER.
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(54 + data_len).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    let aspect = w as f32 / h as f32;
    let pad = (row - w * 3) as usize;
    // Les lignes BMP vont du bas vers le haut.
    for yb in 0..h {
        let y = h - 1 - yb;
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let mut c = base;
            for g in &glows {
                let dx = (u - g.cx) * aspect;
                let dy = v - g.cy;
                let d = (dx * dx + dy * dy).sqrt() / (g.radius * aspect.max(1.0));
                let t = (1.0 - d).clamp(0.0, 1.0);
                let a = g.alpha * t * t * (3.0 - 2.0 * t);
                for i in 0..3 {
                    c[i] += (g.color[i] - c[i]) * a;
                }
            }
            // Tramage léger (bruit déterministe) contre les bandes.
            let n = hash(x, y) - 0.5;
            let px = |f: f32| (f + n).round().clamp(0.0, 255.0) as u8;
            out.extend_from_slice(&[px(c[2]), px(c[1]), px(c[0])]);
        }
        out.extend(std::iter::repeat(0u8).take(pad));
    }
    out
}

fn hash(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65535.0
}
