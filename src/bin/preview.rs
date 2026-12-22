//! CLI preview generator for `kashida-bezier` v0.5.0.
//!
//! Usage:
//! ```sh
//! cargo run --release --bin kashida-preview -- /path/to/NotoNastaliqUrdu-Regular.ttf kashida_v050_preview.html
//! ```

use kashida_bezier::{apply_vector_kashida, shape_rtl, GlyphPath};
use rustybuzz::Face;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::time::Instant;

const WORDS: &[&str] = &[
    "شکر",
    "پرستار",
    "پرستش",
    "سچائی",
    "مسیح",
    "آزمائشی",
    "صحراؤں",
    "ستاروں",
    "خوشیوں",
    "مسافروں",
    "جستجو",
    "صمیم",
    "سفر",
    "کوائف",
    "سلام",
    "پاکستان",
    "انصاف",
];
const FULL_LINE: &str = "خُداوند کا شکر کرو کیونکہ وہ بھلا ہے۔";
const STRENGTHS: &[f32] = &[0.0, 0.4, 0.8];

fn render_svg(glyphs: &[GlyphPath]) -> (String, i32) {
    let mut pen_x: i32 = 0;
    let mut paths = String::new();
    for g in glyphs {
        if !g.path_d.is_empty() {
            let tx = pen_x + g.x_offset;
            let ty = g.y_offset;
            let _ = write!(
                paths,
                r##"<path d="{}" transform="translate({} {})" fill="#0f172a"/>"##,
                g.path_d, tx, ty
            );
        }
        pen_x = pen_x.saturating_add(g.x_advance);
    }

    let upem = glyphs.first().map(|g| g.units_per_em as i32).unwrap_or(1000);
    let asc = glyphs.first().map(|g| g.ascender as i32).unwrap_or(upem);
    let desc = glyphs.first().map(|g| g.descender as i32).unwrap_or(-(upem / 2));
    let pad = upem / 6;
    let vw = pen_x + 2 * pad;
    let vh = (asc - desc) + 2 * pad;

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vx} {vy} {vw} {vh}" width="100%" style="max-height:110px;display:block"><g transform="scale(1,-1)">{paths}</g></svg>"##,
        vx = -pad,
        vy = -(asc + pad),
        vw = vw.max(upem),
        vh = vh.max(upem),
        paths = paths,
    );
    (svg, pen_x)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: kashida-preview <font.ttf|otf> [output.html]");
        std::process::exit(1);
    }
    let font_path = &args[1];
    let out_path = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("kashida_v050_preview.html");

    let font_bytes = fs::read(font_path).unwrap_or_else(|e| {
        eprintln!("Failed to read font '{font_path}': {e}");
        std::process::exit(1);
    });
    let face = Face::from_slice(&font_bytes, 0).unwrap_or_else(|| {
        eprintln!("Failed to parse font '{font_path}'");
        std::process::exit(1);
    });

    let mut body = String::new();

    // Full multi-word Urdu line section
    let _ = write!(
        body,
        r##"<section style="background:#fff;border:1px solid #e2e8f0;border-radius:10px;padding:16px;margin-bottom:16px;break-inside:avoid">"##
    );
    let _ = write!(
        body,
        r##"<div style="font-size:20px;font-weight:600;margin-bottom:10px;direction:rtl">{FULL_LINE}</div>"##
    );
    for &strength in STRENGTHS {
        let (mut glyphs, infos) = shape_rtl(&face, FULL_LINE);
        let t0 = Instant::now();
        let count = apply_vector_kashida(&face, &mut glyphs, &infos, FULL_LINE, strength);
        let us = t0.elapsed().as_micros();
        let (svg, adv) = render_svg(&glyphs);
        let _ = write!(
            body,
            r##"<div style="border:1px solid #e2e8f0;border-radius:8px;padding:10px;margin-bottom:8px"><div style="font-size:11px;color:#475569;margin-bottom:6px">strength={strength:.1} · adv={adv} · {count} stretched · {us}µs</div>{svg}</div>"##
        );
    }
    body.push_str("</section>");

    // Single-word stress-test cards
    for word in WORDS {
        let _ = write!(
            body,
            r##"<section style="background:#fff;border:1px solid #e2e8f0;border-radius:10px;padding:16px;margin-bottom:16px;break-inside:avoid">"##
        );
        let _ = write!(
            body,
            r##"<div style="font-size:20px;font-weight:600;margin-bottom:10px;direction:rtl">{word}</div><div style="display:grid;grid-template-columns:repeat(3,1fr);gap:12px">"##
        );
        for &strength in STRENGTHS {
            let (mut glyphs, infos) = shape_rtl(&face, word);
            let t0 = Instant::now();
            let count = apply_vector_kashida(&face, &mut glyphs, &infos, word, strength);
            let us = t0.elapsed().as_micros();
            let (svg, adv) = render_svg(&glyphs);
            let _ = write!(
                body,
                r##"<div style="border:1px solid #e2e8f0;border-radius:8px;padding:10px"><div style="font-size:11px;color:#475569;margin-bottom:6px">strength={strength:.1} · adv={adv} · {count} stretched · {us}µs</div>{svg}</div>"##
            );
        }
        body.push_str("</div></section>");
    }

    let html = format!(
        r##"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>kashida-bezier v0.5.0 preview</title></head><body style="font-family:system-ui,sans-serif;background:#f8fafc;padding:24px;max-width:1100px;margin:0 auto"><h1 style="margin-top:0">kashida-bezier v0.5.0 preview</h1>{body}</body></html>"##
    );
    fs::write(out_path, html).unwrap_or_else(|e| {
        eprintln!("Failed to write '{out_path}': {e}");
        std::process::exit(1);
    });
    println!("Wrote preview to {out_path}");
}
