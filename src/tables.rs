//! Urdu corpus bigram priority weights and `س`/`ش` *Kashish* vs. *Dandanah*
//! disambiguation rules.
//!
//! - Corpus statistics extracted from 57,551 clean Urdu word tokens across:
//!   - *Dilli Ki Aakhri Shama* (Mirza Farhatullah Baig)
//!   - *Ibarat Kaisay Likhain* (Rashid Hasan Khan)
//! - `س`/`ش` *Kashish* rules grounded in *Ibarat Kaisay Likhain* (pp. 47–48)
//!   and *Fan-e-Khushnawisi* (Nasrullah Mehr, p. 27).

/// Total clean Urdu word tokens analyzed to derive [`CORPUS_BIGRAM_BONUSES`].
pub const CORPUS_TOKEN_COUNT: usize = 57_551;

/// Normalized priority bonuses (`0.0..=6.0`) for frequent, Kashida-safe connected
/// Urdu letter pairs observed in the 57,551-token prose/orthography corpus.
///
/// Forbidden pairs (`لا`, `ص+و`, `ص+م`, `ض+و`, `ض+م`, `م+و`, `م+ی`, `ش+خ`) are
/// intentionally excluded or blocked elsewhere before scoring.
pub const CORPUS_BIGRAM_BONUSES: &[(&str, f64)] = &[
    // Very high frequency safe Urdu joins
    ("سا", 5.5), ("کا", 5.2), ("نا", 5.0), ("ما", 4.8), ("با", 4.6),
    ("جا", 4.4), ("تا", 4.2), ("ہا", 3.9), ("پا", 3.6), ("گا", 3.5),
    ("شا", 3.5), ("لف", 4.0), ("مر", 3.8), ("کر", 4.1), ("بر", 3.6),
    // Seen/Sheen high-frequency safe combos
    ("سک", 4.4), ("سب", 4.1), ("ست", 4.0), ("سن", 3.9), ("سر", 3.8),
    ("شر", 3.7), ("سم", 3.5), ("شن", 3.4), ("سل", 3.3), ("شع", 3.2),
    ("کس", 3.9), ("مس", 3.8), ("ہس", 3.1), ("لس", 3.1), ("مش", 3.2),
    ("نس", 3.2), ("جس", 3.1), ("نش", 3.0), ("بس", 2.9), ("کش", 3.0),
    // Common medial/final safe connectors
    ("نک", 3.8), ("کن", 3.7), ("لک", 3.6), ("مک", 3.5), ("مل", 3.5),
    ("کک", 3.2), ("کھ", 3.4), ("تھ", 3.4), ("بھ", 3.2), ("کہ", 3.1),
];

/// Returns `true` for Urdu "tooth" (*dandanah*) letters (`ب پ ت ٹ ث ن ی ئ ي`).
///
/// Used by Rashid Hasan Khan's rule (*Ibarat Kaisay Likhain*, pp. 47–48):
/// when `س`/`ش` sits next to a tooth letter, preferring *kashish* prevents
/// tooth clutter and misreading (`سنتا`, `یاسین`, `نسبت`, `مسئلہ`, `پیسنا`, `تیس`).
#[inline]
pub fn is_tooth_letter(ch: char) -> bool {
    matches!(ch, 'ب' | 'پ' | 'ت' | 'ٹ' | 'ث' | 'ن' | 'ی' | 'ئ' | 'ي')
}

/// Returns `true` when replacing `س`/`ش` with a *kashish* curve before `next_ch`
/// is discouraged/invalid in traditional Urdu Nastaliq (`شخ` per *Fan-e-Khushnawisi*, p. 27,
/// where the *kashish* would absorb the following letter's tooth awkwardly).
#[inline]
pub fn is_invalid_seen_kashida_pair(ch: char, next_ch: Option<char>) -> bool {
    matches!((ch, next_ch), ('ش', Some('خ')) | ('س', Some('خ')))
}

/// Return a gentle corpus-frequency priority bonus (`0.0..=5.5`) for a connected
/// Urdu letter pair `(a, b)`.
#[inline]
pub fn bigram_corpus_bonus(a: char, b: char) -> f64 {
    let mut buf = [0u8; 8];
    let a_len = a.encode_utf8(&mut buf[..4]).len();
    let b_len = b.encode_utf8(&mut buf[a_len..a_len + 4]).len();
    let pair = match std::str::from_utf8(&buf[..a_len + b_len]) {
        Ok(s) => s,
        Err(_) => return 0.0,
    };
    CORPUS_BIGRAM_BONUSES
        .iter()
        .find(|&&(k, _)| k == pair)
        .map(|&(_, v)| v)
        .unwrap_or(0.0)
}

/// Compute the *Ibarat Kaisay Likhain* (pp. 47–48) priority adjustment for a
/// `س`/`ش` *kashish* candidate inside `word`:
///
/// - When **both `س` and `ش`** occur in the same word: prefer *kashish* on **`ش`**
///   (`+12.0`) and keep **`س`** as *dandanah* (`-6.0`), e.g. `شمس`.
/// - When adjacent to any **tooth letter** (`ب/پ/ت/ٹ/ث/ن/ی/ئ`): boost **`+10.0`**
///   to avoid tooth crowding (`سنتا`, `یاسین`, `نسبت`, `مسئلہ`, `پیسنا`, `تیس`).
/// - When **double `س` or double `ش`** occur in the same word (`کشش`): boost
///   **`+6.0`** to visually differentiate the repeated letterforms.
#[inline]
pub fn seen_kashish_priority_adj(
    word: &str,
    ch: char,
    prev_ch: Option<char>,
    next_ch: Option<char>,
) -> f64 {
    if !matches!(ch, 'س' | 'ش') {
        return 0.0;
    }
    let has_seen = word.contains('س');
    let has_sheen = word.contains('ش');
    let mut adj = 0.0;

    if has_seen && has_sheen {
        if ch == 'ش' {
            adj += 12.0;
        } else {
            adj -= 6.0;
        }
    } else if word.chars().filter(|&c| c == ch).count() >= 2 {
        adj += 6.0;
    }

    if next_ch.map_or(false, is_tooth_letter) || prev_ch.map_or(false, is_tooth_letter) {
        adj += 10.0;
    }

    adj
}

/// Classical *Zamana-e-Tahriri* (M. M. Sabri, pp. 27–34) kasheeda drill-table pairs
/// covering `ب`/`ط`/`ع`/`ف`/`ک`/`م` joins (both Urdu `ک` and Arabic `ك` variants).
///
/// Used as a **raise-only** site-priority bonus (never lowers an existing site's score).
pub const CLASSICAL_DRILL_PAIRS: &[(&str, &str)] = &[
    // ب joins
    ("ب", "ا"), ("ب", "ب"), ("ب", "ت"), ("ب", "ث"), ("ب", "س"), ("ب", "ص"),
    ("ب", "ط"), ("ب", "ف"), ("ب", "ق"), ("ب", "ک"), ("ب", "ك"), ("ب", "ل"),
    ("ب", "م"), ("ب", "ن"),
    // ط joins
    ("ط", "ا"), ("ط", "ب"), ("ط", "ت"), ("ط", "ف"), ("ط", "ک"), ("ط", "ك"),
    ("ط", "ل"), ("ط", "م"),
    // ع joins
    ("ع", "ا"), ("ع", "ب"), ("ع", "ت"), ("ع", "س"), ("ع", "ف"), ("ع", "ک"),
    ("ع", "ك"), ("ع", "ل"), ("ع", "م"),
    // ف joins
    ("ف", "ا"), ("ف", "ب"), ("ف", "ت"), ("ف", "س"), ("ف", "ف"), ("ف", "ک"),
    ("ف", "ك"), ("ف", "ل"), ("ف", "م"),
    // ک / ك joins (Urdu + Arabic parity)
    ("ک", "ا"), ("ک", "ب"), ("ک", "ت"), ("ک", "ف"), ("ک", "ک"), ("ک", "ل"), ("ک", "م"),
    ("ك", "ا"), ("ك", "ب"), ("ك", "ت"), ("ك", "ف"), ("ك", "ك"), ("ك", "ل"), ("ك", "م"),
    // م joins
    ("م", "ا"), ("م", "ب"), ("م", "ت"), ("م", "س"), ("م", "ف"), ("م", "ک"),
    ("م", "ك"), ("م", "ل"), ("م", "م"),
];

/// Returns `true` if `(a, b)` appears in [`CLASSICAL_DRILL_PAIRS`].
#[inline]
pub fn is_classical_drill_pair(a: char, b: char) -> bool {
    let mut ab = [0u8; 4];
    let mut bb = [0u8; 4];
    let a_s = a.encode_utf8(&mut ab);
    let b_s = b.encode_utf8(&mut bb);
    CLASSICAL_DRILL_PAIRS
        .iter()
        .any(|&(pa, pb)| pa == a_s && pb == b_s)
}

/// Raise-only priority bonus (`+2.5` or `0.0`) for *Zamana-e-Tahriri* drill pairs.
#[inline]
pub fn classical_drill_bonus(a: char, b: char) -> f64 {
    if is_classical_drill_pair(a, b) {
        2.5
    } else {
        0.0
    }
}
