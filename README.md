# kashida-bezier (v1.0.0)

Pure-geometry, vector Bezier Kashida elongation engine for **any** Urdu, Arabic, or Persian TTF/OTF font — **no proprietary fonts bundled, no font patching**.

Repository: <https://github.com/anos-masih/kashida-bezier>

## What's New in v1.0.0

- **Line-level Kashida justification (`justify_line_vector_kashida`)**: Allocates `slack_units` proportionally across each non-last justified line instead of applying one uniform global `strength`. Returns `(total_added_advance_units, stretched_glyph_count)` so renderers (e.g. SafhaSaz `CanvasRichEditor.tsx`) only fall back to word-spacing when `stretched_glyph_count == 0`.
- **Explicit `ں` (Noon Ghunna) exclusion & boosted `ے`/`ۓ` priority**: Never stretches `ں`; prioritizes safe word-final `ے`/`ۓ` (`108.0`) while keeping multi-mark `لیے`/`پیسے` protected.
- **Built on `v0.9.4` multi-font ligature safety**: Preserves `compute_cluster_spans()`, `is_stable_cut_run()`, `stretch_contours_curved_ex()`, thin-to-thick qalam arcs, and Gutub & Al-Nazer Table 1 rules across **Noto Nastaliq Urdu**, **Jameel Noori Nastaleeq Regular**, and **Gulzar**.

## SafhaSaz Line-Level Integration

```rust
let config = KashidaConfig::default();
// 1. Shape & wrap lines naturally (no kashida yet).
// 2. For each non-last justified line with remaining slack_units:
let (added, stretched) = kashida_bezier::justify_line_vector_kashida(
    &face,
    &mut line_glyphs,
    &line_infos,
    line_text,
    slack_units,
    &config,
);
// 3. Disable space-justification fallback whenever `stretched > 0`.
```

## Build, Test & Preview

```sh
cargo test
cargo run --release --bin kashida-preview -- /path/to/NotoNastaliqUrdu-Regular.ttf kashida_v100_preview.html
```

## License

Dual-licensed under `MIT OR Apache-2.0`.
