use kashida_bezier::{
    find_line_kashida_sites, insert_tatweels_at_offsets, justify_line_v2,
    probe_font_capability_from_bytes, probe_kashida_capable, shape_bidi_line,
    strip_bare_tatweels, AppliedStrategy, FontCapabilityCache, JustifyOptions, KashidaScriptStyle,
    KashidaStrategy,
};
use rustybuzz::Face;
use std::fs;
use std::path::Path;

fn load_if_present(filename: &str) -> Option<Vec<u8>> {
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("KASHIDA_TEST_FONTS_DIR") {
        candidates.push(Path::new(&dir).join(filename));
    }
    candidates.push(Path::new("tests/fonts").join(filename));
    candidates.push(Path::new("fonts").join(filename));
    candidates.into_iter().find_map(|p| fs::read(p).ok())
}

#[test]
fn raqim_nastaliq_sites_respect_sacred_and_forbidden_rules() {
    // Sacred words and 2-letter words must produce zero insertion sites.
    assert!(find_line_kashida_sites("الله اللہ للہ للہ", KashidaScriptStyle::Nastaliq).is_empty());
    assert!(find_line_kashida_sites("کے ہے کی جو نے کو", KashidaScriptStyle::Nastaliq).is_empty());

    // Forbidden Nastaliq pairs (شخ / صم / مو / لا).
    for word in ["صمیم", "موافق", "لاہور", "شخص"] {
        let sites = find_line_kashida_sites(word, KashidaScriptStyle::Nastaliq);
        for s in sites {
            assert!(!(s.ch == 'ل' && s.next_ch == Some('ا')));
            assert!(!(s.ch == 'ص' && matches!(s.next_ch, Some('و' | 'م'))));
            assert!(!(s.ch == 'م' && matches!(s.next_ch, Some('و' | 'ی'))));
            assert!(!(matches!(s.ch, 'س' | 'ش') && s.next_ch == Some('خ')));
        }
    }

    // Valid multi-letter Urdu words yield prioritized sites.
    let sites = find_line_kashida_sites("نشست حرمت نسبت پاکستان", KashidaScriptStyle::Nastaliq);
    assert!(!sites.is_empty(), "expected valid Nastaliq kashida sites");

    // Insert & strip bare tatweel round-trip must preserve original text identically.
    let first = &sites[0];
    let stretched = insert_tatweels_at_offsets("نشست حرمت نسبت پاکستان", &[(first.insert_after_byte, 2)]);
    assert!(stretched.contains("\u{0640}\u{0640}"));
    assert_eq!(strip_bare_tatweels(&stretched), "نشست حرمت نسبت پاکستان");
}

#[test]
fn font_capability_probe_rejects_gulzar_notdef_and_detects_jalt() {
    let Some(bytes) = load_if_present("Gulzar-Regular.ttf") else {
        return;
    };
    let cap = probe_font_capability_from_bytes(&bytes).expect("probe Gulzar");
    assert!(!cap.has_tatweel_glyph, "Gulzar lacks U+0640 glyph");
    assert!(!cap.supports_tatweel, "must NOT flag .notdef tofu as native tatweel");
    assert!(!probe_kashida_capable(&bytes));
    assert!(cap.supports_jalt, "Gulzar exposes working OpenType jalt");
    assert_eq!(cap.strategy, KashidaStrategy::OpenTypeJalt);

    let res = justify_line_v2("نشست حرمت شرم کفر", 360.0, 48.0, &bytes, &JustifyOptions::default())
        .expect("justify Gulzar");
    assert_eq!(res.strategy, AppliedStrategy::OpenTypeJalt);
    assert!(res.final_width_units > res.natural_width_units);
    assert!(res.stretched_count >= 1);
}

#[test]
fn amiri_and_noto_naskh_use_native_tatweel_with_safe_insert() {
    for path in [
        "Amiri-Regular.ttf",
        "NotoNaskhArabic.ttf",
    ] {
        let Some(bytes) = load_if_present(path) else {
            continue;
        };
        let cap = probe_font_capability_from_bytes(&bytes).expect("probe native tatweel font");
        assert!(cap.has_tatweel_glyph, "{path} has real U+0640");
        assert!(cap.supports_tatweel, "{path} supports native tatweel");
        assert_eq!(cap.strategy, KashidaStrategy::NativeTatweel);
        assert!(cap.tatweel_delta_units > 100.0);

        let res = justify_line_v2(
            "نشست حرمت شرم کفر",
            470.0,
            48.0,
            &bytes,
            &JustifyOptions::default(),
        )
        .expect("justify native tatweel");
        assert_eq!(res.strategy, AppliedStrategy::NativeTatweel);
        assert!(res.text_with_tatweel.as_deref().unwrap().contains('\u{0640}'));
        assert!(res.final_width_units > res.natural_width_units);
    }
}

#[test]
fn beaconhouse_mehr_and_noto_nastaliq_justify_cleanly_via_bezier() {
    for path in [
        "BeaconhouseNastaliq-Regular.ttf",
        "MehrNastaliqWeb.ttf",
        "NotoNastaliqUrdu.ttf",
    ] {
        let Some(bytes) = load_if_present(path) else {
            continue;
        };
        let cache = FontCapabilityCache::new();
        let cap = cache.get_or_probe("test", &bytes).expect("cached probe");
        assert!(!cap.supports_tatweel, "{path} must not report native tatweel");
        assert_eq!(cap.strategy, KashidaStrategy::SyntheticBezier);

        let face = Face::from_slice(&bytes, 0).unwrap();
        let line = "نشست حرمت شرم کفر";
        let (nat_g, _) = shape_bidi_line(&face, line);
        let nat_w: i32 = nat_g.iter().map(|g| g.x_advance).sum();
        let target_px = (nat_w as f32 * 1.24) * (48.0 / cap.units_per_em as f32);

        let res = justify_line_v2(line, target_px, 48.0, &bytes, &JustifyOptions::default())
            .expect("justify synthetic bezier");
        assert_eq!(res.strategy, AppliedStrategy::SyntheticBezier);
        assert!(res.stretched_count >= 2);
        let target_units = (nat_w as f32 * 1.24).round() as i32;
        assert!(
            (res.final_width_units - target_units).abs() <= cap.units_per_em as i32 / 10,
            "{path}: expected close flush to {target_units}, got {}",
            res.final_width_units
        );
        assert_eq!(res.extra_word_spacing_px, 0.0, "{path}: no double justification");
    }
}

#[test]
fn mixed_bidi_never_stretches_latin_or_reverses_digits() {
    let line = "صفحہ 25 پر SafhaSaz کا کشیدہ انجن دیکھیں";
    for path in [
        "BeaconhouseNastaliq-Regular.ttf",
        "Gulzar-Regular.ttf",
        "Amiri-Regular.ttf",
    ] {
        let Some(bytes) = load_if_present(path) else {
            continue;
        };
        let face = Face::from_slice(&bytes, 0).unwrap();
        let (nat_g, nat_i) = shape_bidi_line(&face, line);
        let nat_w: i32 = nat_g.iter().map(|g| g.x_advance).sum();
        let upem = face.units_per_em() as f32;
        let target_px = (nat_w as f32 * 1.15) * (48.0 / upem);

        // Ensure '2' precedes '5' visually in LTR number run.
        let idx_2 = nat_i.iter().position(|i| i.cluster == 9).expect("digit 2");
        let idx_5 = nat_i.iter().position(|i| i.cluster == 10).expect("digit 5");
        assert!(idx_2 < idx_5, "{path}: digits must remain LTR (25, not 52)");

        let res = justify_line_v2(line, target_px, 48.0, &bytes, &JustifyOptions::default())
            .expect("justify bidi");
        // Verify no Latin glyph ('S'..'z' in "SafhaSaz" bytes 17..25) was stretched in place.
        if res.strategy == AppliedStrategy::SyntheticBezier {
            for (g_nat, (g_res, info)) in nat_g.iter().zip(res.glyphs.iter().zip(nat_i.iter())) {
                if (17..25).contains(&(info.cluster as usize)) {
                    assert_eq!(
                        g_nat.x_advance, g_res.x_advance,
                        "{path}: Latin glyph at cluster {} must not be stretched",
                        info.cluster
                    );
                }
            }
        }
    }
}
