# Changelog

## [2.0.0] - 2026-12-26
### Added
- **3-tier automatic Kashida waterfall (`justify_line_v2`, `FontCapabilityCache`)**: Runtime capability probing picks OpenType `jalt`/`swsh` alternates (Tier 1, e.g. Gulzar), font-native `U+0640` tatweel via `raqim-kashida` (Tier 2, e.g. Amiri / Noto Naskh Arabic), or calligraphic Bezier fallback (Tier 3, e.g. Beaconhouse Nastaliq / Mehr Nastaliq Web / Noto Nastaliq Urdu).
- **Mixed BiDi line shaping (`unicode-bidi`)**: Keeps Latin text unstretched and digits in exact visual order on mixed Urdu/English lines.
- **Portable test/example font paths**: `tests/v2_pipeline.rs` and `examples/diag.rs` read fonts via `KASHIDA_TEST_FONTS_DIR` / `GULZAR_FONT` / `BEACONHOUSE_FONT` or local `fonts/` directory with graceful skip when absent.
- **HarfBuzz safe-insertion checks**: Rejects `.notdef` tofu glyphs and shrinking tatweel deltas before falling back to Tier 3 Bezier.

## [1.2.0] - 2026-12-26
### Changed
- **Single-spine *qalam* sweep (`src/kashida.rs`, `build_kashida_curve`)**: Replaced dual arbitrary Bezier tube edges with one continuous cubic crescent centerline `P(t)` swept smoothly by a bell-shaped *qalam* width profile peaking at `~1.18x` normal stroke weight (zero swollen blobs, zero kinks, matching `نِشَست` flow).
- **Whole-bowl C² sine-envelope bow (`src/geometry.rs`, `bow_contour_smooth`)**: Replaced abrupt local `cut_x` bridged dips with a clean flat bridge followed by one continuous C² downward bow across the entire bowl span `[min_x, max_x]`, eliminating vertical-cut elbows while keeping tall vertical stems untouched.

## [1.1.1] - 2026-12-26
### Fixed
- Real downside *Qat* belly curve matching *Rehnuma-e-Khushnawisi* p. 3 (`نِشَست`):
  - `src/geometry.rs` (`bridge_curved_span_tangent`): bumped sag from invisible `0.048` (capped `0.052`) to real `1.5/11 qat` ratio (`0.136`, capped `0.115 * upem`) with shallow top guide arc `(0.28, 0.22)` and deep downside belly `(1.52, 0.94)`.
  - `src/qat.rs` (`seen_curve_dip`): raised from `0.052` (capped `0.064`) to `BA_BELLY_DIP_RATIO` (`0.136`, capped `0.115 * upem`).
  - `src/kashida.rs` (`build_kashida_curve`): deeper downside crescent belly (`belly_extra = left_thick * 0.85`, bottom pull `1.48 / 0.90`, gentle top arc `0.34 / 0.22`).
- Updated `tests/integration.rs` dip assertions to match calibrated *Qat* belly curvature.

## [1.1.0] - 2026-12-25
### Added
- `src/qat.rs`: Traditional Urdu Nastaliq *Qat* (قط) calligraphic proportion constants (`NIB_ANGLE_DEG = 85.0`, `BA_BELLY_DIP_RATIO = 1.5/11.0`, `SEEN_DIAGONAL_QAT = 6.0`, `SEEN_SWEEP_QAT = 5.0`, `FEH_HEAD_CLEARANCE_QAT = 1.0`, `YEH_BARREE_QAT_TIERS = [7, 9, 11]`) and `CLASSIC_MURAKKABAT` lookup (`is_classic_murakkab`) grounded in *Rehnuma-e-Khushnawisi* (M. M. Sabri) and *Fan-e-Khushnawisi* (Nasrullah Mehr).
- `src/tables.rs`: Real Urdu corpus bigram priority weights (`CORPUS_BIGRAM_BONUSES`, derived from 57,551 clean Urdu word tokens extracted from *Dilli Ki Aakhri Shama* and *Ibarat Kaisay Likhain*).
- Authoritative `س`/`ش` *Kashish* vs. *Dandanah* disambiguation rules (*Ibarat Kaisay Likhain*, pp. 47–48; *Fan-e-Khushnawisi*, p. 27):
  - Blocks invalid `شخ`/`سخ` kashish replacement (`is_invalid_seen_kashida_pair`).
  - Prefers *kashish* on `ش` over `س` when both appear in the same word (`شمس`).
  - Boosts *kashish* priority adjacent to tooth letters (`ب پ ت ٹ ث ن ی ئ`) to prevent tooth clutter (`سنتا`, `یاسین`, `نسبت`, `مسئلہ`, `پیسنا`, `تیس`).
  - Boosts *kashish* differentiation on double `س`/`ش` words (`کشش`).
- Two new unit tests in `tests/integration.rs` covering `qat` ratios and `tables` disambiguation rules.
### Preserved
- All `v1.0.2` safety guards (`ے`/`ۓ`, `ں`, Final/Isolated `ی`/`ي`, 2-letter words, `ص+م`/`ض+م`, `ص`/`ض`+`و`, `م`+`و`/`ی`, `لا`/`اللہ`, whole-word ligature detection, `is_stable_cut_run`).
- `rustybuzz 0.20` explicit casts in `src/shaper.rs` and `r##"..."##` raw strings in `src/bin/preview.rs`.

## [1.0.2] - 2026-12-25
### Fixed
- **Exclude `ے` / `ۓ` (Bari Yeh)** alongside `ں` and Final/Isolated `ی`/`ي`: stops `YehBarreeFin` overhang cuts from breaking `کے`, `ہے`, `جائے`, `پیسے`, `رہتے`, and `کرتے` in `Noto Nastaliq Urdu`.
- **Protect 2-letter words unconditionally** (`کے`, `ہے`, `کی`, etc.).
- **Protect `ص+م` / `ض+م` tight diagonal joins** (fixes vertical gap in `صمیم`).

## [1.0.1] - 2026-12-25
### Fixed
- **Exclude word-final/isolated `ی`/`ي` (Choti Yeh)**: alongside `ں` (Noon Ghunna), Choti Yeh is now strictly skipped in `Final` and `Isolated` forms (`کی`, `درستی`, `سچائی`, `آزمائشی`, `سبھی`).
- **2-letter word guard (Tuts+ calligraphy rule)**: skips stretching 2-base-letter words unless the stretched glyph is word-final `ے`/`ۓ`.

## [1.0.0] - 2026-12-25
### Added (Line-Level Slack Justification & Nastaliq End-Letter Rules)
- **`justify_line_vector_kashida(face, glyphs, infos, text, slack_units, config) -> (i32, usize)`**: Line-level slack-filling API built directly on top of `v0.9.4`. Instead of applying one uniform `strength` globally, probes natural vs unit Kashida advance gain and allocates `slack_units` proportionally across the line's eligible words (so lines flush cleanly without double word-spacing justification).
- **Explicit `ں` (Noon Ghunna) exclusion**: Words ending in `ں` (`ہیں`, `میں` final, `لوگوں`, `خوشیوں`, `ستاروں`) are strictly never stretched even with custom `eligible_chars`.
- **Boosted `ے`/`ۓ` word-end priority (`108.0`)**: Single-glyph `YehBarreeFin` and isolated `YehBarreeSep` win first priority in their word when safe, while multi-mark `لیے`/`پیسے` remain strictly protected via `remote_mark_words`.

### Preserved (from v0.9.4)
- Whole-word ligature detection (`compute_cluster_spans`), flat-run cut stability (`is_stable_cut_run`), and cut-relative nuqta anchoring (`stretch_contours_curved_ex`) for `Jameel Noori Nastaleeq Regular`.
- Thin-to-thick qalam bowl arcs (`bridge_curved_span_tangent()` `0.048/0.052` upem) and `madd-e-seen` (`build_kashida_curve()`) contrast for `Gulzar` and `Noto Nastaliq Urdu`.
- Gutub & Al-Nazer Table 1 rules (`accepts_kashida_before`/`after`), `is_lam_alef_pair()`, `is_sacred_word()`, `is_forbidden_kashida_pair()`.
- Compile compatibility: explicit `face.units_per_em() as u16`, `ascender as i16`, `descender as i16` casts in `src/shaper.rs` and `r##"..."##` raw strings in `src/bin/preview.rs`.


## [0.9.4] - 2026-12-25
### Fixed (Multi-Font / Ligature Safety — Jameel Noori Nastaleeq Regular)
- **Whole-word ligature detection (`compute_cluster_spans`)**: detects when a single OpenType glyph covers multiple logical Urdu characters (standard in `Jameel Noori Nastaleeq Regular`).
- **Prevents `SeenCurve` word deletion on ligatures**: multi-character ligatures containing `س`/`ش` (e.g. `سلام`, `سفر`, `پاکستان`) are **no longer replaced** by a single `س` curve; they route strictly to verified `CurvedCut`.
- **Flat-run cut stability (`is_stable_cut_run`)**: probes `cut_x ± eps` to verify both sides stay single-stroke with matching thickness (`0.62–1.45×`), preventing cuts across diagonal stems/joints in dense Nastaliq ligatures.
- **Cut-relative nuqta anchoring (`stretch_contours_curved_ex`)**: inside multi-char ligatures, dots strictly left of `cut_x` stay anchored (`+0`), dots strictly right follow (`+stretch_dx`), and only dots over the cut zone center (`+0.5 * stretch_dx`).

## [0.9.3] - 2026-12-24
### Fixed
- **True curved Nastaliq qalam bowl arc** in `bridge_curved_span_tangent()` (`src/geometry.rs`): increased calligraphic sag from `0.012` upem (sub-pixel flat line at 24px) to `0.048/0.052` upem with asymmetric thin-to-thick swell (`bottom` bows `1.48×` toward left exit vs. `0.82×` on right entry; `top` stays gentle at `0.58× / 0.42×`).
- **Thin-to-thick `madd-e-seen` (`س`/`ش`) qalam sweep** in `build_kashida_curve()` (`src/kashida.rs`): raised left exit thickness floor (`0.072..0.128` upem) so high-contrast fonts like `Gulzar` no longer look hairline thin, kept right entry tapered (`0.42–0.62×` left exit), and increased `belly_extra` from `0.08×` to `0.44×` with visible `0.046/0.056` upem arc.

## [0.9.2] - 2026-12-24
### Fixed
- **Clamped G1 tangent blending** in `bridge_curved_span_tangent()` (`src/geometry.rs`): keeps gentle entry/exit continuity on sloped Nastaliq bowls without bringing back S-wave wobble (`max_tilt = min(dip * 0.45, upem * 0.006)`).
- **True bowl-midpoint nuqta centering** in both `stretch_contours_curved()` and `MarkShift::CurvedCut`: bowl dots (`ب`/`پ`/`ت`/`ٹ`/`ث`/`ن`) now truly re-center over `0.5 * (main_min_x + main_max_x + stretch_dx)` (clamped to `[0, stretch_dx]`) instead of blindly shifting by `0.5 * stretch_dx`.
- **Wired Gutub & Al-Nazer Table 1 rules**: `accepts_kashida_after()`, `accepts_kashida_before()`, and `INITIAL_SWEEP_CHARS` are now actively enforced inside `apply_vector_kashida_with_config()`.
- **Cleaner `madd-e-seen` seam & balanced InPage lengths**: refined `build_kashida_curve()` `cap_tip` (`0.14`) and `dip` (`0.028/0.030`), and tightened medial/initial stretch floor (`0.62 + 0.18 * width_ratio`).
- Removed dead `let _ = (&cs, upem)` stub in overhang detection loop.


All notable changes to `kashida-bezier` are documented here.

## [0.9.0] - 2026-12-24
### Fixed (Bold, Uniform Medial/Initial Connector Lengths — Jameel Noori Kasheeda / InPage Match)
- **Root cause fixed — decoupled medial/initial length from narrow `main_width`**: Previously `0.36 + 0.52 * width_ratio` made narrow medial letters (`تحصیلدار` `ی`, `تعلق` `ع`, `العارض` `ع`) half as long as final bowls, looking stubby and awkward.
  - **Medial / Initial connectors** (`JoiningForm::Medial | Initial`): `upem * (0.76 + 0.16 * width_ratio)` → bold, uniform `0.80`–`0.92 em` sweep regardless of narrow glyph head width.
  - **Final / Isolated flat bowls**: `upem * (0.64 + 0.30 * width_ratio)` → sleek, authoritative `0.85`–`0.94 em` sweep.
  - ***Madd-e-Seen* (`س`/`ش`)**: boosted `0.62` → `0.78 em` for authentic Jameel Noori Kasheeda / InPage `K-Always` rhythm.
- **Lowered narrow medial fallback threshold**: `0.30` → `0.22 * upem` so valid medial connectors are never skipped.

### Preserved
- **Universal TTF/OTF rules (Gutub & Al-Nazer Table 1 + Blink/Word spec)**: `accepts_kashida_before`, `accepts_kashida_after`, `is_lam_alef_pair` (`لا`/`لآ`/`لأ`/`لإ`), `is_sacred_word` (`الله`/`اللہ`/`لله`/`للہ`), `is_forbidden_kashida_pair` (`ص`/`ض`+`و`, `م`+`و`/`ی`).
- **4-tier calligraphic priority & zero-break `ے` handling**: Single-glyph `YehBarreeFin` (`کے`, `ہے`, `جائے`, `رہتے`, `کرتے`) and isolated `YehBarreeSep` (`میرے`) stretch cleanly; multi-mark `لیے`/`پیسے` stay locked via `remote_mark_words`.
- **Ultra-sleek dip & eye-aware nuqta centering**: `0.012 / 0.010` bowl dip, `0.038 / 0.042` *madd-e-seen* dip, loop dots `+stretch_dx`, bowl dots `+stretch_dx * 0.5`.
- **Compile compatibility**: Explicit `face.units_per_em() as u16`, `face.ascender() as i16`, `face.descender() as i16` casts in `src/shaper.rs` and `r##"..."##` raw strings in `src/bin/preview.rs`.

## [0.8.0] - 2026-12-24
- Added Gutub & Al-Nazer Table 1 applicability helpers, `is_lam_alef_pair()`, and `is_sacred_word()`.

## [0.7.0] - 2026-12-24
- Added 4-tier classical Nastaliq calligraphy priority, `is_forbidden_kashida_pair()`, and `remote_mark_words` guard for `لیے`/`پیسے`.

## [0.6.0]–[0.6.2]
- Calibrated InPage 3.0 `K-Always` curve dips, flat-bowl filtering (`FINAL_BOWL_CHARS`), zero-break `YehBarreeFin` self-stretch, and expanded medial/initial sweeps.
