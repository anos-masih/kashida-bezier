# kashida-bezier (v3.2.0)

Hybrid **Urdu, Nastaliq, Arabic, and Persian Kashida justification engine** written in pure Rust for Linux/desktop publishing (SafhaSaz and any HarfBuzz/`rustybuzz` consumer) — **no proprietary fonts bundled, no font patching**.

Repository: <https://github.com/anos-masih/kashida-bezier>


## What's New in v3.2.0

- **Explicit strategy override (`JustifyOptions::force_strategy`)**: Callers can pin `Some(KashidaStrategy::NativeTatweel)` (or another tier) instead of relying solely on runtime auto-selection.
- **Native Tatweel output (`text_with_tatweel`)**: When `AppliedStrategy::NativeTatweel` runs, the modified UTF-8 string with `U+0640` insertions is returned alongside shaped glyph outlines for consistent DOM/PDF/editor reuse.
- **Word-wise kashida justification**: Keeps classical per-word elongation balanced without arbitrary line-wide 2-word caps.
- **Real contour edge tangents & v3 *qat* calibration (default on)**: Inherits v3.1.0 measured *qat*, 6-*qat* *kashish*, proportional dot remap, and `site_quality()` scoring out of the box (use `KashidaConfig::legacy_v2()` for v2.3.0 behavior).

### Quick Usage (Rust)

```rust
let cap = kashida_bezier::probe_font_capability(&face);
let mut opts = kashida_bezier::JustifyOptions::default();
opts.force_strategy = Some(kashida_bezier::KashidaStrategy::NativeTatweel);
let res = kashida_bezier::justify_line_with_face(&face, word, target_units, &cap, &opts);
```

## Architecture (3-Tier Automatic Waterfall)

`justify_line_v2` probes any TTF/OTF font at runtime (cacheable via `FontCapabilityCache`) and automatically selects the highest-quality Kashida strategy the font supports:

1. **Tier 1 — OpenType `jalt` / `swsh` alternates** (per-word UTF-8 byte ranges via `rustybuzz::Feature`)
   - Delivers genuine hand-drawn calligraphic Kashida alternates on fonts like **Gulzar** (SIL OFL) and other OpenType Nastaliq/Arabic fonts with `jalt`/`swsh`.
2. **Tier 2 — Font-native `U+0640` (tatweel) elongation**
   - Uses [raqim-kashida](https://www.google.com/search?q=https%3A%2F%2Fcrates.io%2Fcrates%2Fraqim-kashida) (`arabic-nastaliq` / `arabic-naskh` / `arabic-simple`) with Urdu calligraphic guards (`الله`/`اللہ`, `لا`, `صو`/`صم`/`ضو`/`ضم`, `مو`/`می`, `شخ`/`سخ`, 2-letter word protection, *Ibarat Kaisay Likhain* `س`/`ش` rules).
   - Verifies every insertion with a HarfBuzz safe-insertion check (rejects `.notdef` tofu such as Gulzar's missing `U+0640`, rejects shrinking deltas such as Beaconhouse's `-158`).
   - Works out of the box on **Amiri**, **Noto Naskh Arabic**, **Jameel Noori Kasheeda**, and any GSUB/tatweel-capable font.
3. **Tier 3 — Artifact-free calligraphic Bezier fallback**
   - Pure-geometry outline stretching with exact local stroke-thickness preservation (gentle ~4.2% bow, swell capped at ≤20% of the font's own stroke width — zero black blobs), asymmetric Nastaliq exit peak, connector-glyph filtering for character-based fonts (**Beaconhouse Nastaliq**), Arabic-only ligature guards, and proportional line-level slack allocation.
   - Works on **Beaconhouse Nastaliq**, **Noto Nastaliq Urdu**, **Mehr Nastaliq Web**, and **Jameel Noori Nastaleeq Regular**.

Built-in `unicode-bidi` support keeps mixed lines (e.g. `صفحہ 25 پر SafhaSaz کا کشیدہ انجن دیکھیں`) in exact visual order without reversing digits or stretching Latin text.

## Usage (SafhaSaz / Rust Library)

```rust
use kashida_bezier::{
    justify_line_v2, FontCapabilityCache, JustifyOptions,
};

let font_bytes = std::fs::read("BeaconhouseNastaliq-Regular.ttf")?;
let cache = FontCapabilityCache::new();
let _cap = cache.get_or_probe("beaconhouse", &font_bytes);

let result = justify_line_v2(
    "نشست حرمت شرم کفر",
    420.0, // target line width in px
    48.0,  // font size in px
    &font_bytes,
    &JustifyOptions::default(),
).unwrap();

// result.strategy: OpenTypeJalt | OpenTypeSwsh | NativeTatweel | SyntheticBezier | WordSpacing | None
// result.glyphs: positioned SVG vector outlines ready for Canvas/SVG
// result.extra_word_spacing_px: 0.0 whenever Kashida covers the line
// result.text_with_tatweel: Some(String) when NativeTatweel was applied
```

The v1.x API (`shape_rtl`, `apply_vector_kashida`, `apply_vector_kashida_with_config`, `justify_line_vector_kashida`, `KashidaConfig`, `qat`, `tables`) remains exported for seamless backwards compatibility.

## Tested Fonts (Runtime Probe Matrix)

| Font | Strategy Selected | Notes |
|---|---|---|
| **Gulzar** (SIL OFL) | `opentype_jalt` | Hand-drawn `jalt` alternates (`+813..+1000` units); avoids `.notdef` false positive on `U+0640` |
| **Amiri** (SIL OFL) | `native_tatweel` | Contextual GSUB kashida glyphs (`+190` avg units/tatweel) |
| **Noto Naskh Arabic** (SIL OFL) | `native_tatweel` | Clean `uni0640` elongation (`+210` units/tatweel) |
| **Beaconhouse Nastaliq** (SIL OFL) | `synthetic_bezier` | Connector glyphs filtered; exact slack flush (`space_fb = 0.00px`) |
| **Mehr Nastaliq Web v2.0** (CC BY-SA 4.0) | `synthetic_bezier` | `U+0640` has `adv=0` in v2.0; clean Bezier fallback |
| **Noto Nastaliq Urdu** (SIL OFL) | `synthetic_bezier` | `U+0640` is zero-width; clean Bezier fallback |

## Build, Test & Preview

```sh
cargo test
cargo run --release --bin kashida-preview -- /path/to/font.ttf preview.html
```

## License

Dual-licensed under `MIT OR Apache-2.0`. No proprietary fonts are bundled or reverse-engineered.
