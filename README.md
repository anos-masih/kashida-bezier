# kashida-bezier (v0.4.0)

Pure-geometry, vector Bezier Kashida elongation engine for **any** Urdu, Arabic, or Persian TTF/OTF font — **no proprietary fonts bundled, no font patching**.

Repository: <https://github.com/anos-masih/kashida-bezier>

## What's New in v0.4.0

1. **`kashida-e-seen` curve replacement (`build_kashida_curve`)**: Replaces the 3 saw-tooth teeth (*dandane*) of initial/medial `س` and `ش` with **one** smooth, tapered sweeping cubic Bezier bowl and centers the 3-nuqta mark for `ش` above the curve apex. Final/isolated `س`/`ش` are excluded from naive tooth-slicing.
2. **Positional / contextual awareness (`JoiningForm`)**: Implements Unicode Arabic/Urdu joining-type analysis (`Isolated`, `Initial`, `Medial`, `Final`) across clusters so only true sweeping finals (`ف`, `ق`, `ب`, `پ`, `ت`, `ٹ`, `ث`, `ک`, `گ`, `ی`, `ے`) and safe medial sweeps get stretched.
3. **Curved tapered bridges (`bridge_curved_span`)**: Replaces flat horizontal line bridges at `cut_x` with shallow cubic Bezier dips that preserve subtle Nastaliq *qalam* thickness swell.
4. **Per-word priority & cap**: Adds `max_stretches_per_word: usize` (default `1`) to `KashidaConfig` with calligraphic priority scoring.
5. **Updated dependencies**: `rustybuzz = "0.20"`, `ttf-parser = "0.25"`.

## API (SafhaSaz-compatible)

```rust
use kashida_bezier::{apply_vector_kashida, shape_rtl};
use rustybuzz::Face;

let font_bytes = std::fs::read("path/to/NotoNastaliqUrdu-Regular.ttf")?;
let face = Face::from_slice(&font_bytes, 0).expect("valid font");

let text = "پرستش";
let (mut glyphs, infos) = shape_rtl(&face, text);
let stretched = apply_vector_kashida(&face, &mut glyphs, &infos, text, 0.8);
```

## Visual Preview CLI

Shapes `شکر`, `پرستار`, `پرستش`, `سچائی`, `کوائف`, `سلام`, `پاکستان`, and `انصاف` at `strength = 0.0, 0.4, 0.8`:

```sh
cargo run --release --bin kashida-preview -- /path/to/NotoNastaliqUrdu-Regular.ttf kashida_v040_preview.html
```

## Tests

```sh
cargo test
```

## License

Dual-licensed under `MIT OR Apache-2.0`.
