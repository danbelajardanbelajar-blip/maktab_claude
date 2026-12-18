//! Tabel karakter Arab yang dipakai oleh normalisasi dan tokenizer.

/// Tatwil / kashida (U+0640).
pub const TATWEEL: char = '\u{0640}';

/// Harakat, tanwin, syaddah, sukun, alif khanjariyah, serta tanda-tanda
/// mushaf dan Arabic Extended-A yang bersifat diakritik (bukan huruf).
pub fn is_diacritic(c: char) -> bool {
    matches!(c,
        '\u{0610}'..='\u{061A}'   // tanda honorifik & mushaf kecil
        | '\u{064B}'..='\u{065F}' // fathatain .. wavy hamza below (harakat, tanwin, syaddah, sukun)
        | '\u{0670}'              // alif khanjariyah (superscript alef)
        | '\u{06D6}'..='\u{06DC}' // tanda waqf mushaf
        | '\u{06DF}'..='\u{06E4}'
        | '\u{06E7}'..='\u{06E8}'
        | '\u{06EA}'..='\u{06ED}'
        | '\u{08CA}'..='\u{08E1}' // Arabic Extended-A marks
        | '\u{08E3}'..='\u{08FF}'
    )
}

/// Karakter Arab (blok Arabic, Supplement, Extended-A/B, Presentation Forms).
pub fn is_arabic_char(c: char) -> bool {
    matches!(c,
        '\u{0600}'..='\u{06FF}'
        | '\u{0750}'..='\u{077F}'
        | '\u{0870}'..='\u{08FF}'
        | '\u{FB50}'..='\u{FDFF}'
        | '\u{FE70}'..='\u{FEFF}'
    )
}

/// Huruf Arab "dasar" (bukan diakritik, bukan tanda baca, bukan angka).
pub fn is_arabic_letter(c: char) -> bool {
    is_arabic_char(c) && c.is_alphabetic() && !is_diacritic(c)
}

/// Angka Arab-Indik (U+0660..) dan Persia (U+06F0..) ke angka Latin.
pub fn fold_digit(c: char) -> Option<char> {
    match c {
        '\u{0660}'..='\u{0669}' => char::from_u32(c as u32 - 0x0660 + '0' as u32),
        '\u{06F0}'..='\u{06F9}' => char::from_u32(c as u32 - 0x06F0 + '0' as u32),
        _ => None,
    }
}

/// Proporsi huruf Arab dalam teks (0.0–1.0), untuk deteksi arah teks.
pub fn arabic_ratio(text: &str) -> f32 {
    let mut letters = 0u32;
    let mut arabic = 0u32;
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        letters += 1;
        if is_arabic_char(c) {
            arabic += 1;
        }
    }
    if letters == 0 { 0.0 } else { arabic as f32 / letters as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diacritics_detected() {
        for c in ['\u{064E}', '\u{0650}', '\u{064F}', '\u{064B}', '\u{064D}', '\u{064C}', '\u{0652}', '\u{0651}', '\u{0670}'] {
            assert!(is_diacritic(c), "{:04X}", c as u32);
        }
        assert!(!is_diacritic('ب'));
        assert!(!is_diacritic(TATWEEL));
    }

    #[test]
    fn digits_fold() {
        assert_eq!(fold_digit('٣'), Some('3'));
        assert_eq!(fold_digit('۷'), Some('7'));
        assert_eq!(fold_digit('a'), None);
    }

    #[test]
    fn ratio() {
        assert!(arabic_ratio("الصلاة") > 0.99);
        assert!(arabic_ratio("pendidikan") < 0.01);
    }
}
