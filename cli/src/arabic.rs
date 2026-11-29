//! Arabic text for terminals that do not shape or reorder right-to-left text.
//!
//! `visual()` joins letters (contextual forms, lam-alef ligatures) and then
//! reorders the line with the Unicode bidi algorithm, so the result displays
//! correctly in a plain left-to-right terminal.

use unicode_bidi::BidiInfo;

/// `[isolated, final, initial, medial]`, 0 = form does not exist.
const FORMS: &[(char, [u32; 4])] = &[
    ('\u{0621}', [0xFE80, 0, 0, 0]),
    ('\u{0622}', [0xFE81, 0xFE82, 0, 0]),
    ('\u{0623}', [0xFE83, 0xFE84, 0, 0]),
    ('\u{0624}', [0xFE85, 0xFE86, 0, 0]),
    ('\u{0625}', [0xFE87, 0xFE88, 0, 0]),
    ('\u{0626}', [0xFE89, 0xFE8A, 0xFE8B, 0xFE8C]),
    ('\u{0627}', [0xFE8D, 0xFE8E, 0, 0]),
    ('\u{0628}', [0xFE8F, 0xFE90, 0xFE91, 0xFE92]),
    ('\u{0629}', [0xFE93, 0xFE94, 0, 0]),
    ('\u{062A}', [0xFE95, 0xFE96, 0xFE97, 0xFE98]),
    ('\u{062B}', [0xFE99, 0xFE9A, 0xFE9B, 0xFE9C]),
    ('\u{062C}', [0xFE9D, 0xFE9E, 0xFE9F, 0xFEA0]),
    ('\u{062D}', [0xFEA1, 0xFEA2, 0xFEA3, 0xFEA4]),
    ('\u{062E}', [0xFEA5, 0xFEA6, 0xFEA7, 0xFEA8]),
    ('\u{062F}', [0xFEA9, 0xFEAA, 0, 0]),
    ('\u{0630}', [0xFEAB, 0xFEAC, 0, 0]),
    ('\u{0631}', [0xFEAD, 0xFEAE, 0, 0]),
    ('\u{0632}', [0xFEAF, 0xFEB0, 0, 0]),
    ('\u{0633}', [0xFEB1, 0xFEB2, 0xFEB3, 0xFEB4]),
    ('\u{0634}', [0xFEB5, 0xFEB6, 0xFEB7, 0xFEB8]),
    ('\u{0635}', [0xFEB9, 0xFEBA, 0xFEBB, 0xFEBC]),
    ('\u{0636}', [0xFEBD, 0xFEBE, 0xFEBF, 0xFEC0]),
    ('\u{0637}', [0xFEC1, 0xFEC2, 0xFEC3, 0xFEC4]),
    ('\u{0638}', [0xFEC5, 0xFEC6, 0xFEC7, 0xFEC8]),
    ('\u{0639}', [0xFEC9, 0xFECA, 0xFECB, 0xFECC]),
    ('\u{063A}', [0xFECD, 0xFECE, 0xFECF, 0xFED0]),
    ('\u{0641}', [0xFED1, 0xFED2, 0xFED3, 0xFED4]),
    ('\u{0642}', [0xFED5, 0xFED6, 0xFED7, 0xFED8]),
    ('\u{0643}', [0xFED9, 0xFEDA, 0xFEDB, 0xFEDC]),
    ('\u{0644}', [0xFEDD, 0xFEDE, 0xFEDF, 0xFEE0]),
    ('\u{0645}', [0xFEE1, 0xFEE2, 0xFEE3, 0xFEE4]),
    ('\u{0646}', [0xFEE5, 0xFEE6, 0xFEE7, 0xFEE8]),
    ('\u{0647}', [0xFEE9, 0xFEEA, 0xFEEB, 0xFEEC]),
    ('\u{0648}', [0xFEED, 0xFEEE, 0, 0]),
    ('\u{0649}', [0xFEEF, 0xFEF0, 0, 0]),
    ('\u{064A}', [0xFEF1, 0xFEF2, 0xFEF3, 0xFEF4]),
];

const TATWEEL: char = '\u{0640}';
const LAM: char = '\u{0644}';

fn forms(c: char) -> Option<[u32; 4]> {
    FORMS.iter().find(|(k, _)| *k == c).map(|(_, f)| *f)
}

/// Vowel marks: they do not interrupt joining.
fn is_transparent(c: char) -> bool {
    matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}')
}

/// Connects to the letter that follows it.
fn joins_next(c: char) -> bool {
    c == TATWEEL || forms(c).is_some_and(|f| f[2] != 0)
}

/// Accepts a connection from the letter that precedes it.
fn joins_prev(c: char) -> bool {
    c == TATWEEL || forms(c).is_some_and(|f| f[1] != 0)
}

pub fn contains_arabic(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
    })
}

/// Replaces Arabic letters with their contextual presentation forms (logical order).
pub fn shape(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len() * 2);
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        let Some(f) = forms(c) else {
            out.push(c);
            i += 1;
            continue;
        };

        let prev = chars[..i].iter().rev().find(|c| !is_transparent(**c)).copied();
        let next_index = chars[i + 1..]
            .iter()
            .position(|c| !is_transparent(*c))
            .map(|p| i + 1 + p);
        let prev_joins = f[1] != 0 && prev.is_some_and(joins_next);

        // Lam + alef ligature.
        if c == LAM {
            if let Some(j) = next_index {
                let ligature = match chars[j] {
                    '\u{0622}' => Some((0xFEF5, 0xFEF6)),
                    '\u{0623}' => Some((0xFEF7, 0xFEF8)),
                    '\u{0625}' => Some((0xFEF9, 0xFEFA)),
                    '\u{0627}' => Some((0xFEFB, 0xFEFC)),
                    _ => None,
                };
                if let Some((isolated, fin)) = ligature {
                    let code = if prev_joins { fin } else { isolated };
                    out.push(char::from_u32(code).unwrap_or(c));
                    out.extend(&chars[i + 1..j]); // vowel marks between the two letters
                    i = j + 1;
                    continue;
                }
            }
        }

        let next_joins =
            f[2] != 0 && next_index.is_some_and(|j| joins_prev(chars[j]));

        let code = match (prev_joins, next_joins) {
            (true, true) => f[3],
            (true, false) => f[1],
            (false, true) => f[2],
            (false, false) => f[0],
        };
        out.push(char::from_u32(code).unwrap_or(c));
        i += 1;
    }
    out
}

/// Reorders `text` (logical order) into the order it should be drawn left to right.
pub fn reorder(text: &str) -> String {
    let info = BidiInfo::new(text, None);
    let mut out = String::with_capacity(text.len());
    for paragraph in &info.paragraphs {
        out.push_str(&info.reorder_line(paragraph, paragraph.range.clone()));
    }
    out
}

/// Shaped and reordered text for a terminal without Arabic support.
pub fn visual(text: &str) -> String {
    if contains_arabic(text) {
        reorder(&shape(text))
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lam_alef_ligature() {
        assert_eq!(shape("\u{0644}\u{0627}"), "\u{FEFB}");
        // preceded by a joining letter: final form
        assert_eq!(shape("\u{0628}\u{0644}\u{0627}"), "\u{FE91}\u{FEFC}");
    }

    #[test]
    fn contextual_forms() {
        // beh beh: initial + final
        assert_eq!(shape("\u{0628}\u{0628}"), "\u{FE91}\u{FE90}");
        // lone alef: isolated
        assert_eq!(shape("\u{0627}"), "\u{FE8D}");
        // beh meem alef: initial, medial, final(alef)
        assert_eq!(shape("\u{0628}\u{0645}\u{0627}"), "\u{FE91}\u{FEE4}\u{FE8E}");
    }

    #[test]
    fn latin_text_is_untouched() {
        assert_eq!(visual("Mahelma 01"), "Mahelma 01");
    }

    #[test]
    fn rtl_run_is_reversed_for_display() {
        // two isolated letters: visual order is the reverse of logical order
        assert_eq!(reorder("\u{FE8D}\u{FE80}"), "\u{FE80}\u{FE8D}");
    }
}
