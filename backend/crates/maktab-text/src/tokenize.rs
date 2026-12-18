//! Tokenizer yang mempertahankan offset byte ke teks asli.
//!
//! Sebuah "kata" adalah rangkaian karakter alfanumerik (termasuk huruf Arab,
//! bentuk presentasi, angka Arab-Indik), tanda kombinasi (harakat), tatwil,
//! serta ZWJ/ZWNJ di dalam kata. Semua karakter lain (spasi, tanda baca Arab
//! ، ؛ ؟, tanda kurung, dsb.) adalah pemisah.

use crate::arabic::{TATWEEL, is_diacritic};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawToken {
    /// Offset byte awal dalam teks asli (inklusif).
    pub start: usize,
    /// Offset byte akhir dalam teks asli (eksklusif).
    pub end: usize,
}

impl RawToken {
    pub fn as_str<'a>(&self, text: &'a str) -> &'a str {
        &text[self.start..self.end]
    }
}

#[inline]
pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
        || is_diacritic(c)
        || c == TATWEEL
        || c == '\u{200C}'
        || c == '\u{200D}'
        || unicode_normalization::char::is_combining_mark(c)
}

/// Pecah teks menjadi token kata tanpa mengubah teks.
pub fn tokenize(text: &str) -> Vec<RawToken> {
    let mut out = Vec::with_capacity(text.len() / 6 + 1);
    tokenize_into(text, &mut out);
    out
}

pub fn tokenize_into(text: &str, out: &mut Vec<RawToken>) {
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices() {
        let w = is_word_char(c);
        match (w, start) {
            (true, None) => {
                // Tanda kombinasi tanpa huruf dasar tidak memulai kata.
                if c.is_alphanumeric() && !is_diacritic(c) && !unicode_normalization::char::is_combining_mark(c) {
                    start = Some(i);
                }
            }
            (false, Some(s)) => {
                out.push(RawToken { start: s, end: i });
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push(RawToken { start: s, end: text.len() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(t: &str) -> Vec<&str> {
        tokenize(t).iter().map(|x| x.as_str(t)).collect()
    }

    #[test]
    fn arabic_with_harakat_and_punct() {
        let t = "قَالَ الإِمَامُ النَّوَوِيُّ: الصَّلَاةُ، وَالزَّكَاةُ؛ (صحيح)؟";
        assert_eq!(
            words(t),
            vec!["قَالَ", "الإِمَامُ", "النَّوَوِيُّ", "الصَّلَاةُ", "وَالزَّكَاةُ", "صحيح"]
        );
    }

    #[test]
    fn tatweel_inside_word() {
        assert_eq!(words("الصــلاة"), vec!["الصــلاة"]);
    }

    #[test]
    fn mixed_language() {
        assert_eq!(
            words("Pendidikan Islam (التربية الإسلامية) 2024-١٤٤٥"),
            vec!["Pendidikan", "Islam", "التربية", "الإسلامية", "2024", "١٤٤٥"]
        );
    }

    #[test]
    fn offsets_point_into_original() {
        let t = "  أَنَّ  ";
        let toks = tokenize(t);
        assert_eq!(toks.len(), 1);
        assert_eq!(&t[toks[0].start..toks[0].end], "أَنَّ");
    }

    #[test]
    fn orphan_mark_is_not_a_word() {
        assert!(tokenize("\u{064E} ").is_empty());
    }
}
