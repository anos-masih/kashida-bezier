# Changelog

## [3.2.0] — 2027-01-01

### Added
- **`JustifyOptions::force_strategy: Option<KashidaStrategy>`**: Explicit caller-side override to force `NativeTatweel`, `OpenTypeJalt`, `OpenTypeSwsh`, or `SyntheticBezier` when supported by the probed font capability.
- **`text_with_tatweel` return field**: Returns the `U+0640`-inserted text whenever `AppliedStrategy::NativeTatweel` is selected so downstream editors and PDF/export pipelines can reuse or inspect the exact shaped string.

### Changed
- Preserved clean **word-wise** kashida rules (removed artificial line-wide 2-word cap) for natural Urdu/Nastaliq justification across multi-word lines.
- Cleaned release packaging (excluded build `target/` artifacts; `Cargo.toml` version bumped to `3.2.0`).

### Verified
- Live-tested inside **SafhaSaz** (`~/harfsaz`) against **SafhaSaz Nastaliq** (`OFL-1.1`, 110 custom kashida glyphs: `seen=64`, `bowl=27`, `diag=19`) across:
  - 100-word Urdu regression corpus (all 18 short/non-joiner protected words remained on `WordSpacing` with zero abnormal stretching: `دودھ`, `روز`, `آرزو`, `آزاد`, `ورد`, `درد`, `گرد`, `مرد`, `دیر`, `آہ`, `آرام`, `آرائش`, `اردو`, `انار`, `آدم`, `دل`, `دم`, `اب`).
  - 60-word aerab, diagonal compound, and punctuation stress corpus (`مُحَبَّت`, `تَسْبِیح`, `تخصیص`, `نستعلیقیت`, `جامعیت`, `کتابت`, `ضبط`, `پاکستان۔`, `(مستقل)`, `"قلم"`).


## v3.1.0 — Real Splice Tangents & v3 Calibration by Default

### Changed
- `KashidaConfig::default()` now enables `v3_mode: true` with `FontKashidaProfile::default()` (measured *qat*, 6-*qat* *kashish*, proportional dot remap, and `site_quality()` scoring enabled out of the box).
- Added `KashidaConfig::legacy_v2()` to preserve exact v2.3.0 uncalibrated behavior.

### Added
- **Real contour edge tangents (B1):** `build_kashida_curve_with_profile()` now samples top/bottom contour edge slopes near the splice columns (clamped to `±0.14`) and passes them into `bridge_single_cubic_crescent()` instead of `zero_tan`, smoothing diagonal joins (`ک/گ`, steep sweeps).
- Wired `site_quality()` into `apply_vector_kashida_internal()` when `v3_mode` is enabled.
- Added `test_v3_1_default_enables_v3_and_legacy_v2_disables` regression test.

---

## [3.0.0] — 2026-12-29

Clean-room algorithmic & calligraphic upgrade consolidating the **v3.0 Engineering Spec** and *Zamana-e-Tahriri* (M. M. Sabri, Urdu Star Lahore) classical *qat* rules — zero font patching, zero proprietary outlines or tables bundled.

### Added
- **`src/probe.rs` — `FontKashidaProfile` & `probe_profile()`**: Runtime clean-room scalar calibration measuring vertical stroke thickness, estimated baseline slope, explicit *qalam* nib bevel angle (`71.2°` default matching `atan(1/0.34)`), swell gain, and max-stretch ratio. Defaults match v2.3.0 constants exactly.
- **`src/qat.rs` — Classical *Zamana-e-Tahriri* *qat* scaling**:
  - `measure_qat(stroke_thickness, upem)`: derives `1 qat = 2 × stroke_thickness`, clamped to `[upem/24, upem/7]`.
  - `KASHISH_QAT = 6.0` (p. 14: 6-*qat* `س`/`ش` *kashish* joining a 5-*qat* `ب` sweep).
  - `eye_dot_clearance(qat, upem)`: 1-*qat* clearance clamped to `[0.055, 0.12]em` (p. 17).
  - `DEFAULT_NIB_BEVEL_RATIO`, `DEFAULT_NIB_ANGLE_DEG`, `nib_bevel_ratio_from_angle()`.
- **`src/tables.rs` — `CLASSICAL_DRILL_PAIRS`**: Practice-table joins (pp. 27–34, `ب/ط/ع/ف/ک/م` with both Urdu `ک` and Arabic `ك` parity) exposed via `is_classical_drill_pair()` and raise-only `classical_drill_bonus()`.
- **`src/geometry.rs` — QA & Monotonic Dot Helpers**:
  - `remap_dot_x_proportional()`: strictly monotonic horizontal reparametrization replacing non-monotonic midpoint recentering (`0.5·(min+max+Δ)`), translation-only to preserve slanted dot shape.
  - `bboxes_intersect()`: axis-aligned collision invariant test.
  - `tangent_angle_error_deg()` & `max_splice_angle_error_deg()`: G1 directional continuity measurement (`<= 3°` QA target).
  - `contour_has_inflection()`: contour-wide zero-inflection check.
- **`src/kashida.rs`**:
  - `KashidaConfig::v3_mode`, `profile`, `v3_default()`, `with_profile()` (opt-in; `KashidaConfig::default()` preserves v2.3.0 behavior).
  - `site_quality()`: unified scoring with *nuqta*-load penalty and vertical-stack ban (`NEG_INFINITY`).
  - `build_kashida_curve_with_profile()`: explicit font-derived nib bevel ratio and calibrated swell gain.
  - `justify_line_vector_kashida_v3()`: marginal-gain allocator preferring fewer, stronger stretches (*InPage* discipline).
- **`src/justify.rs`**: Tier 3 automatically dispatches to `justify_line_vector_kashida_v3` when `options.bezier_config.v3_mode` is enabled.
- **`src/sites.rs`**: Integrates raise-only `classical_drill_bonus` into Nastaliq site scoring.
- **`tests/v3_quality.rs`**: New QA test battery covering qat clamping, 6-qat kashish, eye-dot clearance, nib angle parity, Urdu/Arabic drill pairs, zero-inflection, swell ratio `<= 1.45×`, monotonic dot mapping, nuqta collision, G1 `3°` tolerance, and `site_quality` vertical-stack ban.

### Preserved Invariants
- `لا` / `لآ` / `لأ` / `لإ` no-stretch guard (p. 22).
- Sacred word guard (`الله`, `اللہ`, `لله`, `للہ`).
- Stretched `ب` boat-shape compatibility (p. 10).
- Translation-only dot shifting preserving slanted calligraphic shape (p. 5).

## [2.3.0] - 2026-12-28
### Fixed (Zero-Inflection Single-Convex Crescents & Sleek Jameel *Qalam* Proportions)
- **Exact algebraic zero-inflection guarantee (`src/geometry.rs`)**: Added `segment_signed_curvature`, `cubic_has_inflection` (exact Bernstein quadratic identity on `B'(t) × B''(t)`), and `segment_has_curvature_flip`. Rewrote `bridge_single_cubic_crescent` to forbid negative control offsets, gently clamp extreme native shoulder slopes (`[0.48·s_ideal, min(1.65·s_ideal, 0.36)]`), tighten handle bounds (`[0.24L, 0.38L]`), enforce the exact single-convexity cone, and verify zero curvature sign flips across horizontal, descending, and ascending diagonal spans (eliminates S-waves in `اسلام`, `جمہوریت`, `حریب`, `حسین`, and `جملہ`).
- **Controlled sleek reed-pen swell (`src/geometry.rs`)**: Calibrated `stretch_contours_curved_ex` directly against Jameel Noori Nastaleeq Kasheeda ground truth (`1001436460.png`): `base_bow` reduced `0.092 → 0.032 * span` (cap `0.090 → 0.036 * upem`), `max_swell` reduced `0.48 → 0.14 * stroke_h` (cap `0.042 → 0.014 * upem`, `0.052 → 0.018 * span`), matching floating dot `top_amp`, and diagonal bow attenuation `1 / (1 + 1.6·slope²)`.
- **Tauter 4-cubic `kashida-e-seen` with crisp slanted nib cap (`src/kashida.rs`, `build_kashida_curve`)**: Built both `top_seg` and `bot_seg` via `bridge_single_cubic_crescent` in each edge's own chord frame (eliminating tapered-edge S-bends into `ل`/`م`/`ر`), reduced `bow_top` (`0.048 → 0.026 * span`) and `belly_extra` (`0.44 → 0.16 * l_thick`), refined `r_cap` (`0.50 / 0.90 * l_thick`), and sharpened the `Initial` right *qalam* nib entry cap bevel while keeping exactly 4 pure cubic segments.
- **Zero-inflection & multi-font TTF/OTF tests (`tests/integration.rs`, `tests/v2_pipeline.rs`)**: Added `zero_inflection_and_controlled_swell_across_angles_and_seen` and `multi_font_zero_inflection_and_otf_support` (verified across 12 free/OFL fonts including `NotoNastaliqUrdu.ttf`, `NotoNastaliqUrdu-Regular.otf`, `BeaconhouseNastaliq-Regular.ttf`, `AwamiNastaliq-Regular.ttf`, `Gulzar-Regular.ttf`, `Amiri-Regular.ttf`, `NotoNaskhArabic.ttf`, and `NotoNaskhArabic-Regular.otf`, covering 1,496 synthetic cubic edges with 0 inflections).

### Preserved
- Full backward compatibility for public APIs, Tier-1 (`jalt`/`swsh`, e.g. Gulzar), Tier-2 (`native_tatweel`, e.g. Amiri/Mirza/NotoNaskhArabic), O(N) per-word probing in `src/justify.rs`, zero new dependencies, zero hardcoded paths, and zero bundled fonts.

## [2.2.0] - 2026-12-28
### Improved (Unified Single-Cubic Crescent & 4-Cubic *Qalam* Ribbon)
- **Single unified cubic Bezier bridges (`src/geometry.rs`, `bridge_single_cubic_crescent`)**: Replaced multi-segment stitched 2-cubic bridges in `stretch_contours_curved_ex` with **one** continuous C∞-smooth cubic Bezier per edge (zero midpoint knots, zero seams, zero double-bumps). Works in a chord-aligned orthonormal frame `(T, N)` so both shallow horizontal basins and sweeping diagonal spans with mismatched entry/exit heights curve naturally without snapping flat.
- **Exact G1 shoulder lock & flat-stub relaxation (`src/geometry.rs`)**: `stretch_contours_curved_ex` now relaxes short ultra-flat segments flanking `cut_x` so the unified cubic locks onto the native font's sloped Nastaliq shoulder (exact G1 ray lock with tuned handle lengths), skips degenerate zero-length CFF/CFF2 OTF stubs, guarantees strict chord-axis monotonicity (zero loops/self-intersections), and restores authentic Nastaliq crescent proportions (`base_bow = 0.092 * span`, `max_swell = 0.48 * stroke_h`).
- **4-cubic `kashida-e-seen` *qalam* ribbon (`src/kashida.rs`, `build_kashida_curve`)**: Replaced the 42-segment Catmull-Rom mesh with **exactly 4 pure cubic segments** (1 unified upper contour + 1 smooth slanted *qalam* nib right cap + 1 unified lower contour + 1 smooth left join cap) in a chord-aligned frame with natural slanted reed-pen belly swell peaking left-of-center (`t ≈ 0.43`).
- **Regression test (`tests/integration.rs`)**: Added `single_cubic_crescent_is_g1_smooth_monotone_and_handles_diagonals` verifying G1 tangent continuity, chord-axis monotonicity (horizontal, descending, and ascending diagonals), single-cubic-per-edge output on curved bowls, and 4-cubic `build_kashida_curve` contours.

### Preserved
- Full backward compatibility for `justify_line_with_face`, `justify_line_v2`, `FontKashidaCapability`, `bridge_double_cubic_tangent`, `bridge_double_cubic_asymmetric`, Tier-1 (`jalt`/`swsh`), Tier-2 (`native_tatweel`), and O(N) per-word OpenType probing in `src/justify.rs`.

## [2.1.0] - 2026-12-28
### Improved (Tier-3 `synthetic_bezier` Aesthetics & Site Balance)
- **G1 tangent-continuous bridges (`src/geometry.rs`, `bridge_double_cubic_tangent`)**: `stretch_contours_curved_ex` now preserves clamped incoming/outgoing stroke derivatives across `cut_x` and couples matched top/bottom bridge slopes around their shared centerline slope (eliminating stepped elbows, horizontal ledges, and pinched ink), with a refined `0.056` bow (`0.066 * upem` cap) and `0.24 * stroke_h` belly swell tracked by floating nuqtas.
- **Refined `build_kashida_curve` (`src/kashida.rs`)**: Replaced hardcoded probe clamps with `upem`-scaled probes, lowered the forced `l_thick` floor (`0.055` → `0.028 * upem`) to match fine-nib Nastaliq fonts without stepped ledges, matched `Medial` right-edge stroke thickness (`0.92×` cap), added a vertical-tooth probe guard, subtle seam-feathering join overlap, and linearly extrapolated Catmull-Rom endpoint tangents.
- **Tighter cut stability & balanced line stretching (`src/kashida.rs`)**: Added continuous thickness-variance and slope-consistency scoring (`cut_stability_penalty`) with mild center bias in `find_best_cut`, word-length proportional stretch weighting (gentler on short 3-letter words), and a graceful per-line stretched-word cap in `justify_line_vector_kashida` (expands automatically when needed so lines still flush cleanly).
- **Joining-rule compliance (`src/kashida.rs`, `src/sites.rs`)**: Added Arabic Heh (`ه`, `U+0647`) and Alef Maksura (`ى`, `U+0649`) to `joining_type()` as dual-joining per Arabic/Urdu letter rules (protecting word-final/isolated `ى` alongside `ی`/`ي`), and explicitly enforced `accepts_kashida_after`/`accepts_kashida_before` in `find_line_kashida_sites`.

### Preserved
- Strictly O(N) per-word OpenType feature probing in `src/justify.rs`.
- Full backward compatibility for `justify_line_with_face`, `justify_line_v2`, `FontKashidaCapability`, `bridge_double_cubic_asymmetric`, Tier-1 (`jalt`/`swsh`), and Tier-2 (`native_tatweel`).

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
