# Changelog

All notable changes to `kashida-bezier` are documented here.

## [v0.5.2] - 2026-12-24
### Fixed
- Scoped right-overhang protection strictly to final Bari Yeh (`ے` / `ۓ`) so diagonal Nastaliq cascades (`شکر`, `پرستار`, `پرستش`, `سچائی`) stretch properly in `Noto Nastaliq Urdu` while keeping `ہے`, `کے`, `لیے`, `پیسے`, `کرتے` intact.

## [v0.5.1] - 2026-12-22
### Added
- Right-overhang guard protecting connected final Bari Yeh (`ے` / `ۓ`) combos.
- Unit test covering `YehBarreeFin` overhang detection.
### Fixed
- Explicit `units_per_em as u16` / `i16` casts for `rustybuzz 0.20` + `ttf-parser 0.25`.
- Raw string delimiters (`r##"..."##`) in `src/bin/preview.rs`.

## [v0.5.0] - 2026-12-22
### Changed
- Seamless `kashida-e-seen` endpoint and stroke-thickness matching along Nastaliq diagonal.
- Tightened `bridge_curved_span` curvature (`0.032` / `0.026`) for cleaner bowls at high strength.
### Fixed
- Diacritic, ZWNJ, and Urdu punctuation (`،`, `۔`, `؟`, `؛`) word-splitting safety.

## [v0.4.0] - 2026-12-22
### Added
- Contextual `JoiningForm` classification (`Isolated`, `Initial`, `Medial`, `Final`).
- `build_kashida_curve` smooth sweep for initial/medial `س`/`ش`.
- `max_stretches_per_word` limit (default `1`).

## [v0.3.0] - 2026-12-22
### Added
- Initial public release of `kashida-bezier` (MIT OR Apache-2.0).
- Pure-geometry vector Bezier Kashida engine with SVG preview binary.
