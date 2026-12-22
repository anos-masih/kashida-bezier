# kashida-bezier

[https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue]
[https://img.shields.io/badge/rust-2021-orange]
[https://img.shields.io/badge/version-0.3.0-green]

Pure-Rust vector Bezier Kashida elongation engine for Urdu, Arabic,
and Persian TTF/OTF fonts. Zero font patching, no proprietary fonts bundled.

Built alongside SafhaSaz: https://github.com/anos-masih/safhasaz

## Why?

Most Nastaliq fonts (Noto Nastaliq Urdu, Nafees Nastaleeq, Jameel Noori)
lack OpenType `swsh`, `cswh`, `jalt`, and `kash` features and ignore `U+0640`.
`kashida-bezier` elongates shaped glyph Bezier outlines directly at runtime.

## How It Works

1. Finds the main connected stroke and protects inner counters (`ف ق ص ض`).
2. Selects vertical cut lines with exactly 2 shallow crossings.
3. Splits curves via de Casteljau subdivision and shifts right geometry +
   `x_advance` by `+stretch_dx`.
4. Centers embedded dots and zero-advance mark glyphs over stretched bowls.

## Benchmarks (`NotoNastaliqUrdu-Regular.ttf`, 1000 upem)

| Word | 0.0 width | 0.4 width / time | 0.8 width / time |
|---|---|---|---|
| کوائف | 2490 | 2850 / 124 us | 3210 / 95 us |
| سلام | 1765 | 2035 / 114 us | 2305 / 53 us |
| پاکستان | 2737 | 3134 / 323 us | 3532 / 299 us |
| انصاف | 2803 | 3466 / 249 us | 4130 / 240 us |

## Usage

In `Cargo.toml`:

    kashida-bezier = { git = "https://github.com/anos-masih/kashida-bezier", tag = "v0.3.0" }
    rustybuzz = "0.20"
    ttf-parser = "0.25"

## Preview & Tests

    cargo test
    cargo run --release --bin kashida-preview -- /path/to/font.ttf preview.html

## License

Dual-licensed under MIT (`LICENSE-MIT`) OR Apache-2.0 (`LICENSE-APACHE`).
