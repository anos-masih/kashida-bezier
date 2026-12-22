# kashida-bezier (v0.5.1)

Pure-geometry, vector Bezier Kashida elongation engine for **any** Urdu, Arabic, or Persian TTF/OTF font — **no proprietary fonts bundled, no font patching**.

Repository: <https://github.com/anos-masih/kashida-bezier>

## What's New in v0.5.1

- **Right-overhang guard (`has_right_overhang`)**: Protects connected Bari Yeh combos (ہے، کے، لیے، پیسے، کرتے) so preceding letters never detach from the tail.

## What's New in v0.5.0

- **Compile fixes (zero manual edits required)**:
  - `src/shaper.rs`: Explicitly casts `units_per_em as u16`, `ascender as i16`, and `descender as i16` for `rustybuzz 0.20` + `ttf-parser 0.25`.
  - `src/bin/preview.rs`: Uses `r##"..."##` raw string delimiters everywhere `#` hex colors appear.
- **Seamless `kashida-e-seen` endpoint & thickness matching (`س`/`ش`)**: Probes real vertical stroke slices near the glyph's left exit and right entry joins and sweeps along the authentic top-right -> bottom-left Nastaliq diagonal.
- **Diacritic & punctuation safety**: Preserves Urdu combining marks (`zabar`, `zer`/izafat, `pesh`, `tashdeed`, `khada zabar`) and splits words cleanly across spaces, newlines, ZWNJ, and Urdu punctuation (`،`, `۔`, `؟`, `؛`).
- **Refined subtle *qalam* bowl dips**: Tightened `bridge_curved_span` curvature (`0.032` / `0.026`) so stretched final bowls (`کوائف`, `انصاف`) never sag even at `strength = 0.8`.

## API (SafhaSaz-compatible)

```rust
use kashida_bezier::{apply_vector_kashida, shape_rtl};
use rustybuzz::Face;

let font_bytes = std::fs::read("path/to/NotoNastaliqUrdu-Regular.ttf")?;
let face = Face::from_slice(&font_bytes, 0).expect("valid font");

let text = "خُداوند کا شکر کرو کیونکہ وہ بھلا ہے۔";
let (mut glyphs, infos) = shape_rtl(&face, text);
let stretched = apply_vector_kashida(&face, &mut glyphs, &infos, text, 0.8);
```

## Build, Test & Preview

```sh
cargo test
cargo run --release --bin kashida-preview -- /path/to/NotoNastaliqUrdu-Regular.ttf kashida_v050_preview.html
```

## License

Dual-licensed under `MIT OR Apache-2.0`.
