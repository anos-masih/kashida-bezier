//! `raqim-kashida` integration and Urdu/Nastaliq Kashida site selection (`v2.0.0`).
//!
//! Replaces ad-hoc character tier lists for native-tatweel insertion with Khaled Hosny's
//! Knuth-Liang-inspired `raqim-kashida` pattern sets (`arabic-nastaliq`, `arabic-naskh`,
//! `arabic-simple`), layered with Urdu-specific calligraphic guards:
//! - Sacred words (`الله`, `اللہ`, `لله`, `للہ`) are never stretched.
//! - Mandatory/tight forbidden pairs (`لا`/`لآ`/`لأ`/`لإ`, `ص+و`, `ص+م`, `ض+و`, `ض+م`,
//!   `م+و`, `م+ی`, `ش+خ`, `س+خ`) are blocked.
//! - *Ibarat Kaisay Likhain* rules prioritize `ش` over `س` in the same word (`شمس`),
//!   boost *kashish* next to tooth letters (`سنتا`, `نسبت`, `یاسین`), and distinguish
//!   repeated `س`/`ش` (`کشش`).

use crate::kashida::{
    accepts_kashida_after, accepts_kashida_before, is_forbidden_kashida_pair, is_sacred_word,
    is_transparent_mark, is_word_break,
};
use crate::tables::{bigram_corpus_bonus, classical_drill_bonus, is_invalid_seen_kashida_pair, seen_kashish_priority_adj};
use raqim_kashida::{builtin_pattern_set, find_kashida_points};

/// Built-in `raqim-kashida` calligraphic pattern style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KashidaScriptStyle {
    /// Classical Nastaliq rules (`arabic-nastaliq`, Afifi part 9 — default for Urdu).
    #[default]
    Nastaliq,
    /// Classical Arabic Naskh rules (`arabic-naskh`, Benatia/Elyaakoubi/Lazrek 2006).
    Naskh,
    /// Simple general Arabic rules (`arabic-simple`).
    Simple,
}

impl KashidaScriptStyle {
    pub fn pattern_name(&self) -> &'static str {
        match self {
            KashidaScriptStyle::Nastaliq => "arabic-nastaliq",
            KashidaScriptStyle::Naskh => "arabic-naskh",
            KashidaScriptStyle::Simple => "arabic-simple",
        }
    }
}

/// A validated word span inside a line of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordSpan<'a> {
    pub word_id: usize,
    pub byte_start: usize,
    pub byte_end: usize,
    pub text: &'a str,
    pub base_char_count: usize,
}

/// A validated inter-letter Kashida insertion site (after `insert_after_byte`).
#[derive(Debug, Clone, PartialEq)]
pub struct KashidaSite {
    /// UTF-8 byte offset where `U+0640` should be inserted (immediately *after* the
    /// grapheme cluster containing `ch`, including its combining marks).
    pub insert_after_byte: usize,
    /// Byte offset of the base character `ch` itself.
    pub base_byte_offset: usize,
    /// Grapheme cluster index within the word (matching `raqim-kashida`).
    pub grapheme_index: u32,
    /// Logical word index inside the line.
    pub word_id: usize,
    /// Raw priority from `raqim-kashida` (`0..=9`).
    pub raqim_priority: u8,
    /// Effective score combining `raqim-kashida` priority with Urdu Nastaliq refinements.
    pub score: f64,
    /// Maximum recommended consecutive tatweel count at this site.
    pub max_stretch: usize,
    /// Base character immediately before the insertion point.
    pub ch: char,
    /// Base character immediately after the insertion point (if any).
    pub next_ch: Option<char>,
}

/// Split `text` into contiguous non-punctuation word spans.
pub fn split_word_spans(text: &str) -> Vec<WordSpan<'_>> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut word_id = 0usize;

    for (idx, ch) in text.char_indices() {
        if is_word_break(ch) {
            if let Some(s) = start.take() {
                let slice = &text[s..idx];
                let base_char_count = slice.chars().filter(|&c| !is_transparent_mark(c)).count();
                out.push(WordSpan {
                    word_id,
                    byte_start: s,
                    byte_end: idx,
                    text: slice,
                    base_char_count,
                });
                word_id += 1;
            }
        } else if start.is_none() {
            start = Some(idx);
        }
    }
    if let Some(s) = start {
        let slice = &text[s..];
        let base_char_count = slice.chars().filter(|&c| !is_transparent_mark(c)).count();
        out.push(WordSpan {
            word_id,
            byte_start: s,
            byte_end: text.len(),
            text: slice,
            base_char_count,
        });
    }
    out
}

/// Partition `word` into Arabic/Urdu base+marks grapheme ranges `(start, end, base_char)`.
/// Matches `raqim-kashida`'s UAX #29 clustering for Urdu, Arabic, and Persian text.
fn word_grapheme_ranges(word: &str) -> Vec<(usize, usize, char)> {
    let mut ranges: Vec<(usize, usize, char)> = Vec::new();
    for (byte_idx, ch) in word.char_indices() {
        let is_ext = is_transparent_mark(ch) || ch == '\u{200D}' || ch == '\u{200C}' || ch == '\u{FE0F}';
        if is_ext {
            if let Some(last) = ranges.last_mut() {
                last.1 = byte_idx + ch.len_utf8();
                continue;
            }
        }
        ranges.push((byte_idx, byte_idx + ch.len_utf8(), ch));
    }
    ranges
}

/// Find validated Kashida insertion sites across `text` using `raqim-kashida` plus
/// Urdu/Nastaliq calligraphic rules.
///
/// Returns sites sorted by descending `score` (and stable word/position tie-break).
pub fn find_line_kashida_sites(text: &str, style: KashidaScriptStyle) -> Vec<KashidaSite> {
    let Some(set) = builtin_pattern_set(style.pattern_name()) else {
        return Vec::new();
    };
    let mut sites = Vec::new();

    for span in split_word_spans(text) {
        // Protect 2-letter words and sacred words (`الله` / `اللہ`).
        if span.base_char_count <= 2 || is_sacred_word(span.text) {
            continue;
        }
        let ranges = word_grapheme_ranges(span.text);
        if ranges.len() < 2 {
            continue;
        }
        let (cleaned, points) = find_kashida_points(span.text, set, false);
        // Guard against unexpected grapheme drift if text already had bare tatweels.
        if cleaned != span.text {
            continue;
        }
        let clean_word: String = span
            .text
            .chars()
            .filter(|&c| !is_transparent_mark(c))
            .collect();

        for pt in points {
            let g_idx = pt.index as usize;
            let Some(&(rel_start, rel_end, ch)) = ranges.get(g_idx) else {
                continue;
            };
            let prev_ch = g_idx.checked_sub(1).and_then(|k| ranges.get(k)).map(|r| r.2);
            let next_ch = ranges.get(g_idx + 1).map(|r| r.2);

            // Never insert after an existing tatweel, across non-joining letters, or before/after forbidden pairs.
            if ch == '\u{0640}' || next_ch == Some('\u{0640}') {
                continue;
            }
            if !accepts_kashida_after(ch) || !next_ch.map_or(false, accepts_kashida_before) {
                continue;
            }
            if is_forbidden_kashida_pair(ch, next_ch) {
                continue;
            }
            if style == KashidaScriptStyle::Nastaliq && is_invalid_seen_kashida_pair(ch, next_ch) {
                continue;
            }
            // In Nastaliq, never break tight word-final Bari Yeh / Noon Ghunna / Choti Yeh joins.
            if style == KashidaScriptStyle::Nastaliq
                && matches!(next_ch, Some('ں' | 'ے' | 'ۓ'))
            {
                continue;
            }

            let mut score = pt.priority as f64 * 10.0;
            if style == KashidaScriptStyle::Nastaliq {
                score += seen_kashish_priority_adj(&clean_word, ch, prev_ch, next_ch) * 0.5;
                if let Some(n) = next_ch {
                    score += bigram_corpus_bonus(ch, n);
                    score += classical_drill_bonus(ch, n);
                }
            }

            let max_stretch = if matches!(ch, 'س' | 'ش') {
                5
            } else if pt.priority >= 8 {
                4
            } else {
                3
            };

            sites.push(KashidaSite {
                insert_after_byte: span.byte_start + rel_end,
                base_byte_offset: span.byte_start + rel_start,
                grapheme_index: pt.index,
                word_id: span.word_id,
                raqim_priority: pt.priority,
                score,
                max_stretch,
                ch,
                next_ch,
            });
        }
    }

    sites.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.word_id.cmp(&b.word_id))
            .then_with(|| b.insert_after_byte.cmp(&a.insert_after_byte))
    });
    sites
}

/// Strip all bare `U+0640` (tatweel) characters that are not carrying a combining mark.
pub fn strip_bare_tatweels(text: &str) -> String {
    if !text.contains('\u{0640}') {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for i in 0..chars.len() {
        if chars[i] == '\u{0640}' {
            let carries_mark = chars
                .get(i + 1)
                .map(|&n| is_transparent_mark(n))
                .unwrap_or(false);
            if !carries_mark {
                continue;
            }
        }
        out.push(chars[i]);
    }
    out
}

/// Insert `count` copies of `U+0640` at each `(insert_after_byte, count)` position.
/// Safely processes offsets in descending order so byte indices never shift.
pub fn insert_tatweels_at_offsets(text: &str, insertions: &[(usize, usize)]) -> String {
    if insertions.is_empty() {
        return text.to_string();
    }
    let mut sorted: Vec<(usize, usize)> = insertions
        .iter()
        .copied()
        .filter(|&(off, cnt)| cnt > 0 && off <= text.len() && text.is_char_boundary(off))
        .collect();
    sorted.sort_by(|a, b| b.0.cmp(&a.0));

    let extra: usize = sorted.iter().map(|&(_, c)| c * '\u{0640}'.len_utf8()).sum();
    let mut out = String::with_capacity(text.len() + extra);
    out.push_str(text);
    for (off, cnt) in sorted {
        let tat = "\u{0640}".repeat(cnt);
        out.insert_str(off, &tat);
    }
    out
}
