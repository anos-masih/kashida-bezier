//! Visual preview & font capability diagnostic CLI for `kashida-bezier`.
//!
//! Usage:
//! ```sh
//! cargo run --release --bin kashida-preview -- /path/to/font.ttf [output.html]
//! ```

use kashida_bezier::{
    justify_line_v2, probe_font_capability_from_bytes, shape_bidi_line, GlyphPath, JustifyOptions,
};
use rustybuzz::Face;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::time::Instant;

const HERO_LINE: &str = "نشست حرمت شرم کفر";
const PARAGRAPH_LINES: &[&str] = &[
    "اردو زبان کی خطاطی اور نستعلیق کا حسن صدیوں کی محنت کا نتیجہ ہے",
    "صفحہ ساز ایک جدید اشاعتی سافٹ ویئر ہے جو لینکس پر دستیاب ہے",
    "نسبت معاملات انصاف سنتا سلام پاکستان اور محبت کی خوبصورت مثالیں",
    "صفحہ 25 پر SafhaSaz کا کشیدہ انجن دیکھیں",
];
const WORDS: &[&str] = &[
    "نشست",
    "حرمت",
    "شرم",
    "کفر",
    "انصاف",
    "نسبت",
    "مرتب",
    "معاملات",
    "سنتا",
    "سلام",
    "شمس",
    "کشش",
    "خصوصی",
    "صمیم",
    "الله",
    "کے",
];

fn render_svg(
    glyphs: &[GlyphPath],
    target_width_units: Option<i32>,
    extra_space_units: f32,
) -> (String, i32) {
    let mut pen_x: f32 = 0.0;
    let mut paths = String::new();
    let _ = extra_space_units;
    for g in glyphs {
        if !g.path_d.is_empty() {
            let tx = pen_x.round() as i32 + g.x_offset;
            let ty = g.y_offset;
            let _ = write!(
                paths,
                r##"<path d="{}" transform="translate({} {})" fill="#0f172a"/>"##,
                g.path_d, tx, ty
            );
        }
        pen_x += g.x_advance as f32;
    }
    let pen_i = pen_x.round() as i32;
    let upem = glyphs.first().map(|g| g.units_per_em as i32).unwrap_or(1000);
    let asc = glyphs.first().map(|g| g.ascender as i32).unwrap_or(upem);
    let desc = glyphs.first().map(|g| g.descender as i32).unwrap_or(-(upem / 2));
    let pad = upem / 5;
    let content_w = target_width_units.unwrap_or(pen_i).max(pen_i);
    let vw = content_w + 2 * pad;
    let vh = (asc - desc) + 2 * pad;
    let guide = if let Some(tw) = target_width_units {
        format!(
            r##"<line x1="0" y1="{desc}" x2="0" y2="{asc}" stroke="#0ea5e9" stroke-dasharray="28 18" stroke-width="{sw}" opacity="0.55"/><line x1="{tw}" y1="{desc}" x2="{tw}" y2="{asc}" stroke="#0ea5e9" stroke-dasharray="28 18" stroke-width="{sw}" opacity="0.55"/>"##,
            sw = (upem / 180).max(4)
        )
    } else {
        String::new()
    };

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vx} {vy} {vw} {vh}" height="82" style="max-width:100%;display:block;margin-left:auto"><g transform="scale(1,-1)">{guide}{paths}</g></svg>"##,
        vx = -pad,
        vy = -(asc + pad),
        vw = vw.max(upem),
        vh = vh.max(upem),
    );
    (svg, pen_i)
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
        .unwrap_or("kashida_v200_preview.html");

    let font_bytes = fs::read(font_path).unwrap_or_else(|e| {
        eprintln!("Failed to read font '{font_path}': {e}");
        std::process::exit(1);
    });
    let face = Face::from_slice(&font_bytes, 0).unwrap_or_else(|| {
        eprintln!("Failed to parse font '{font_path}'");
        std::process::exit(1);
    });
    let cap = probe_font_capability_from_bytes(&font_bytes).expect("probe failed");
    let upem = face.units_per_em().max(1) as f32;
    let font_size_px = 48.0f32;
    let scale = font_size_px / upem;
    let opts = JustifyOptions::default();

    let mut body = String::new();
    let _ = write!(
        body,
        r##"<div class="meta"><strong>Font:</strong> {font_path}<br><strong>Strategy:</strong> <code>{}</code> · <strong>upem:</strong> {} · <strong>jalt:</strong> {} · <strong>swsh:</strong> {} · <strong>tatweel glyph:</strong> {} · <strong>native tatweel:</strong> {} (Δ={:.1}/ch) · <strong>ligature-heavy:</strong> {}</div>"##,
        cap.strategy.as_str(),
        cap.units_per_em,
        cap.supports_jalt,
        cap.supports_swsh,
        cap.has_tatweel_glyph,
        cap.supports_tatweel,
        cap.tatweel_delta_units,
        cap.is_ligature_heavy
    );

    // Hero line (`image.png` exact text)
    let (nat_g, _) = shape_bidi_line(&face, HERO_LINE);
    let nat_w: i32 = nat_g.iter().map(|g| g.x_advance).sum();
    let hero_target_px = (nat_w as f32 * 1.24) * scale;
    let hero_target_units = (hero_target_px / scale).round() as i32;
    let t0 = Instant::now();
    let hero_res = justify_line_v2(HERO_LINE, hero_target_px, font_size_px, &font_bytes, &opts).unwrap();
    let hero_us = t0.elapsed().as_micros();
    let (svg_nat, _) = render_svg(&nat_g, Some(hero_target_units), 0.0);
    let (svg_jus, w_jus) = render_svg(&hero_res.glyphs, Some(hero_target_units), hero_res.extra_word_spacing_px);
    let _ = write!(
        body,
        r##"<section class="card"><h2>Hero line: {HERO_LINE}</h2><div class="label">Natural (w={nat_w}, target={hero_target_units})</div>{svg_nat}<div class="label" style="margin-top:10px">Justified · strategy=<code>{}</code> · w={w_jus} · stretched={} · extra_space={:.2}px · {hero_us}µs</div>{svg_jus}</section>"##,
        hero_res.strategy.as_str(),
        hero_res.stretched_count,
        hero_res.extra_word_spacing_px
    );

    // Multi-line justified paragraph
    let mut max_line_nat = 0i32;
    for &ln in PARAGRAPH_LINES {
        let (gs, _) = shape_bidi_line(&face, ln);
        let w: i32 = gs.iter().map(|g| g.x_advance).sum();
        max_line_nat = max_line_nat.max(w);
    }
    let para_target_units = (max_line_nat as f32 * 1.12).round() as i32;
    let para_target_px = para_target_units as f32 * scale;
    body.push_str(r##"<section class="card"><h2>Justified lines (justify_line_v2)</h2>"##);
    for &ln in PARAGRAPH_LINES {
        let r = justify_line_v2(ln, para_target_px, font_size_px, &font_bytes, &opts).unwrap();
        let (svg, w) = render_svg(&r.glyphs, Some(para_target_units), r.extra_word_spacing_px);
        let _ = write!(
            body,
            r##"<div class="line"><div class="label">{ln} — <code>{}</code> · {}/{} units · stretched={} · space_fb={:.2}px</div>{svg}</div>"##,
            r.strategy.as_str(),
            w,
            para_target_units,
            r.stretched_count,
            r.extra_word_spacing_px
        );
    }
    body.push_str("</section>");

    // Individual word gallery
    body.push_str(r##"<section class="card"><h2>Word gallery (Natural vs Justified +22%)</h2><div class="grid">"##);
    for &word in WORDS {
        let (ng, _) = shape_bidi_line(&face, word);
        let nw: i32 = ng.iter().map(|g| g.x_advance).sum();
        let tgt_px = (nw as f32 * 1.28) * scale;
        let r = justify_line_v2(word, tgt_px, font_size_px, &font_bytes, &opts).unwrap();
        let (s1, _) = render_svg(&ng, None, 0.0);
        let (s2, _) = render_svg(&r.glyphs, None, 0.0);
        let _ = write!(
            body,
            r##"<div class="wcell"><div class="label">{word} · <code>{}</code> ({}→{})</div>{s1}{s2}</div>"##,
            r.strategy.as_str(),
            r.natural_width_units,
            r.final_width_units
        );
    }
    body.push_str("</div></section>");

    let ver = env!("CARGO_PKG_VERSION");
    let html = format!(
        r##"<!DOCTYPE html><html lang="ur"><head><meta charset="utf-8"><title>kashida-bezier v{ver} preview</title><style>
body{{font-family:system-ui,sans-serif;background:#f1f5f9;padding:20px;max-width:1180px;margin:0 auto;color:#0f172a}}
.meta{{background:#e0f2fe;border:1px solid #7dd3fc;border-radius:10px;padding:12px 16px;margin-bottom:16px;font-size:13px;line-height:1.6}}
.card{{background:#fff;border:1px solid #cbd5e1;border-radius:12px;padding:16px;margin-bottom:16px}}
h1{{margin:0 0 12px 0;font-size:22px}}
h2{{margin:0 0 10px 0;font-size:16px}}
.label{{font-size:11px;color:#475569;margin-bottom:4px}}
.line{{border-top:1px solid #e2e8f0;padding:10px 0}}
.grid{{display:grid;grid-template-columns:repeat(4,1fr);gap:10px}}
.wcell{{border:1px solid #e2e8f0;border-radius:8px;padding:8px;background:#f8fafc}}
code{{background:#e2e8f0;padding:1px 5px;border-radius:4px;font-size:11px}}
</style></head><body><h1>kashida-bezier v{ver} preview</h1>{body}</body></html>"##
    );
    fs::write(out_path, html).unwrap_or_else(|e| {
        eprintln!("Failed to write '{out_path}': {e}");
        std::process::exit(1);
    });
    println!("Wrote preview to {out_path}");
}
