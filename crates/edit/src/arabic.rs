//! Arabic written with one glyph per character: each letter is replaced by its contextual
//! presentation form (Unicode's Arabic Presentation Forms-A and -B), chosen from the letters it
//! joins, with lam and alef taken as their ligature. A generated font then draws each form as it
//! draws any other character, and its `/ToUnicode` gives the letters back ([`letters_of`]), so copy,
//! search and a later edit read the text as typed.

/// A letter's presentation forms: isolated, final, initial and medial (`None` for a letter that
/// joins only the letter before it).
type Forms = (char, char, char, Option<(char, char)>);

const LETTERS: &[Forms] = &[
    ('\u{0621}', '\u{FE80}', '\u{FE80}', None),
    ('\u{0622}', '\u{FE81}', '\u{FE82}', None),
    ('\u{0623}', '\u{FE83}', '\u{FE84}', None),
    ('\u{0624}', '\u{FE85}', '\u{FE86}', None),
    ('\u{0625}', '\u{FE87}', '\u{FE88}', None),
    ('\u{0626}', '\u{FE89}', '\u{FE8A}', Some(('\u{FE8B}', '\u{FE8C}'))),
    ('\u{0627}', '\u{FE8D}', '\u{FE8E}', None),
    ('\u{0628}', '\u{FE8F}', '\u{FE90}', Some(('\u{FE91}', '\u{FE92}'))),
    ('\u{0629}', '\u{FE93}', '\u{FE94}', None),
    ('\u{062A}', '\u{FE95}', '\u{FE96}', Some(('\u{FE97}', '\u{FE98}'))),
    ('\u{062B}', '\u{FE99}', '\u{FE9A}', Some(('\u{FE9B}', '\u{FE9C}'))),
    ('\u{062C}', '\u{FE9D}', '\u{FE9E}', Some(('\u{FE9F}', '\u{FEA0}'))),
    ('\u{062D}', '\u{FEA1}', '\u{FEA2}', Some(('\u{FEA3}', '\u{FEA4}'))),
    ('\u{062E}', '\u{FEA5}', '\u{FEA6}', Some(('\u{FEA7}', '\u{FEA8}'))),
    ('\u{062F}', '\u{FEA9}', '\u{FEAA}', None),
    ('\u{0630}', '\u{FEAB}', '\u{FEAC}', None),
    ('\u{0631}', '\u{FEAD}', '\u{FEAE}', None),
    ('\u{0632}', '\u{FEAF}', '\u{FEB0}', None),
    ('\u{0633}', '\u{FEB1}', '\u{FEB2}', Some(('\u{FEB3}', '\u{FEB4}'))),
    ('\u{0634}', '\u{FEB5}', '\u{FEB6}', Some(('\u{FEB7}', '\u{FEB8}'))),
    ('\u{0635}', '\u{FEB9}', '\u{FEBA}', Some(('\u{FEBB}', '\u{FEBC}'))),
    ('\u{0636}', '\u{FEBD}', '\u{FEBE}', Some(('\u{FEBF}', '\u{FEC0}'))),
    ('\u{0637}', '\u{FEC1}', '\u{FEC2}', Some(('\u{FEC3}', '\u{FEC4}'))),
    ('\u{0638}', '\u{FEC5}', '\u{FEC6}', Some(('\u{FEC7}', '\u{FEC8}'))),
    ('\u{0639}', '\u{FEC9}', '\u{FECA}', Some(('\u{FECB}', '\u{FECC}'))),
    ('\u{063A}', '\u{FECD}', '\u{FECE}', Some(('\u{FECF}', '\u{FED0}'))),
    ('\u{0641}', '\u{FED1}', '\u{FED2}', Some(('\u{FED3}', '\u{FED4}'))),
    ('\u{0642}', '\u{FED5}', '\u{FED6}', Some(('\u{FED7}', '\u{FED8}'))),
    ('\u{0643}', '\u{FED9}', '\u{FEDA}', Some(('\u{FEDB}', '\u{FEDC}'))),
    ('\u{0644}', '\u{FEDD}', '\u{FEDE}', Some(('\u{FEDF}', '\u{FEE0}'))),
    ('\u{0645}', '\u{FEE1}', '\u{FEE2}', Some(('\u{FEE3}', '\u{FEE4}'))),
    ('\u{0646}', '\u{FEE5}', '\u{FEE6}', Some(('\u{FEE7}', '\u{FEE8}'))),
    ('\u{0647}', '\u{FEE9}', '\u{FEEA}', Some(('\u{FEEB}', '\u{FEEC}'))),
    ('\u{0648}', '\u{FEED}', '\u{FEEE}', None),
    ('\u{0649}', '\u{FEEF}', '\u{FEF0}', None),
    ('\u{064A}', '\u{FEF1}', '\u{FEF2}', Some(('\u{FEF3}', '\u{FEF4}'))),
    ('\u{067E}', '\u{FB56}', '\u{FB57}', Some(('\u{FB58}', '\u{FB59}'))),
    ('\u{0686}', '\u{FB7A}', '\u{FB7B}', Some(('\u{FB7C}', '\u{FB7D}'))),
    ('\u{0698}', '\u{FB8A}', '\u{FB8B}', None),
    ('\u{06A9}', '\u{FB8E}', '\u{FB8F}', Some(('\u{FB90}', '\u{FB91}'))),
    ('\u{06AF}', '\u{FB92}', '\u{FB93}', Some(('\u{FB94}', '\u{FB95}'))),
    ('\u{06CC}', '\u{FBFC}', '\u{FBFD}', Some(('\u{FBFE}', '\u{FBFF}'))),
];

/// Lam followed by each alef, and the ligature's isolated and final forms.
const LAM_ALEF: &[(char, char, char)] = &[
    ('\u{0622}', '\u{FEF5}', '\u{FEF6}'),
    ('\u{0623}', '\u{FEF7}', '\u{FEF8}'),
    ('\u{0625}', '\u{FEF9}', '\u{FEFA}'),
    ('\u{0627}', '\u{FEFB}', '\u{FEFC}'),
];

const LAM: char = '\u{0644}';
const TATWEEL: char = '\u{0640}';

/// An Arabic letter, mark or presentation form: text a Latin or Japanese fallback face can't draw.
pub(crate) fn is_arabic(c: char) -> bool {
    matches!(u32::from(c), 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

/// A vowel sign or other mark drawn over or under its letter, which a one-glyph-per-character font
/// can't place.
pub(crate) fn is_arabic_mark(c: char) -> bool {
    matches!(u32::from(c), 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7..=0x06E8 | 0x06EA..=0x06ED)
}

fn forms(c: char) -> Option<&'static Forms> {
    LETTERS.iter().find(|f| f.0 == c)
}

fn joins_next(c: char) -> bool {
    c == TATWEEL || forms(c).is_some_and(|f| f.3.is_some())
}

fn joins_previous(c: char) -> bool {
    c == TATWEEL || forms(c).is_some_and(|f| f.0 != '\u{0621}')
}

/// `text` in typing order with each Arabic letter replaced by the form it takes beside its
/// neighbours, and lam before alef by their ligature. Everything else is kept.
pub(crate) fn shape(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let previous_joins = i > 0 && joins_next(chars[i - 1]);
        if c == LAM
            && let Some((_, isolated, last)) = chars.get(i + 1).and_then(|n| LAM_ALEF.iter().find(|l| l.0 == *n))
        {
            out.push(if previous_joins { *last } else { *isolated });
            i += 2;
            continue;
        }
        let Some((_, isolated, last, joining)) = forms(c) else {
            out.push(c);
            i += 1;
            continue;
        };
        let previous_joins = previous_joins && joins_previous(c);
        let next_joins = joining.is_some() && chars.get(i + 1).is_some_and(|n| joins_previous(*n));
        out.push(match (previous_joins, next_joins, joining) {
            (true, true, Some((_, middle))) => *middle,
            (false, true, Some((first, _))) => *first,
            (true, _, _) => *last,
            _ => *isolated,
        });
        i += 1;
    }
    out
}

/// The letters a presentation form [`shape`] writes stands for, for a font's `/ToUnicode`; `None`
/// for any other character. A ligature's letters are given in drawing order, alef before lam, as
/// the glyphs around it are: readers put a right-to-left line back in typing order as a whole.
pub(crate) fn letters_of(form: char) -> Option<String> {
    if let Some((alef, _, _)) = LAM_ALEF.iter().find(|l| l.1 == form || l.2 == form) {
        return Some([*alef, LAM].into_iter().collect());
    }
    LETTERS
        .iter()
        .find(|(_, isolated, last, joining)| *isolated == form || *last == form || joining.is_some_and(|(a, b)| a == form || b == form))
        .map(|f| f.0.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_take_their_joined_forms_and_read_back_as_typed() {
        let typed = "محمد سلام 25";
        let shaped = shape(typed);
        assert_eq!(shaped.chars().count(), typed.chars().count() - 1, "lam and alef become one ligature");
        assert!(!shaped.contains('م') && shaped.contains("25"));
        let back: String = shaped.chars().map(|c| letters_of(c).map_or_else(|| c.to_string(), |l| l.chars().rev().collect())).collect();
        assert_eq!(back, typed);
        let m: Vec<char> = shape("مم").chars().collect();
        assert_ne!(m[0], m[1], "a joining letter changes shape from the start of a word to its end");
        assert_eq!(shape("دم").chars().nth(1), shape("م").chars().next(), "after a letter that joins only backward, the next starts afresh");
    }

    #[test]
    fn the_bundled_arabic_face_draws_every_form() {
        if pdfcraft_fonts::document_arabic_font().is_none() {
            return;
        }
        let all = LETTERS
            .iter()
            .flat_map(|(_, i, f, j)| [Some(*i), Some(*f), j.map(|j| j.0), j.map(|j| j.1)])
            .flatten()
            .chain(LAM_ALEF.iter().flat_map(|l| [l.1, l.2]));
        let missing: Vec<String> = all.filter(|c| !pdfcraft_fonts::arabic_has(*c)).map(|c| format!("U+{:04X}", u32::from(c))).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
