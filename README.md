# kashida-bezier (v0.9.0)

Pure-geometry, vector Bezier Kashida elongation engine for **any** Urdu, Arabic, or Persian TTF/OTF font — **no proprietary fonts bundled, no font patching**.

Repository: <https://github.com/anos-masih/kashida-bezier>

## What's New in v0.9.0

- **Bold, uniform medial & initial connector lengths**: Fixed narrow stubby medial extensions by decoupling `JoiningForm::Medial | Initial` (`0.76 + 0.16 * width_ratio`) from tiny glyph widths, boosting final bowls (`0.64 + 0.30 * width_ratio`) and *madd-e-seen* (`0.78 em`) to match **Jameel Noori Nastaleeq Kasheeda / InPage 3.0 `K-Always`**.
- **Universal TTF/OTF rules**: Gutub & Al-Nazer Table 1 (`accepts_kashida_before`, `accepts_kashida_after`), `is_lam_alef_pair` (`لا`/`لآ`/`لأ`/`لإ`), `is_sacred_word` (`الله`/`اللہ`), `is_forbidden_kashida_pair` (`ص`/`ض`+`و`, `م`+`و`/`ی`).
- **4-tier calligraphic priority + zero-break `ے` handling**: Clean single-glyph `YehBarreeFin` self-stretch (`کے`, `ہے`, `جائے`, `رہتے`, `کرتے`, `میرے`) with multi-mark protection (`لیے`, `پیسے`), ultra-sleek dip (`0.012 / 0.010`), and eye-aware nuqta centering.

## Build, Test & Preview

```sh
cargo test
cargo run --release --bin kashida-preview -- /path/to/NotoNastaliqUrdu-Regular.ttf kashida_v090_preview.html
```

## License

Dual-licensed under `MIT OR Apache-2.0`.
