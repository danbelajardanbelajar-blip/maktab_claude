//! Normalisasi token yang dapat dikonfigurasi.
//!
//! Lapisan representasi (lihat docs/ARABIC_NORMALIZATION.md):
//! 1. Teks asli — tidak disentuh, disimpan di PostgreSQL.
//! 2. Unicode normalized (NFKC) — bentuk presentasi & ligatur diurai, urutan
//!    harakat kanonik. Dipakai field `exact`.
//! 3. Diacritic-insensitive — tanpa harakat, tatwil, alif wasla. Dipakai
//!    field `norm`.
//! 4. Letter-normalized — penyatuan huruf opsional (alif, ya, hamzah, ta
//!    marbuthah) yang diterapkan saat query lewat ekspansi regex, sehingga
//!    setiap kotak centang dapat dipilih secara independen.
//! 5. Token (tokenizer), 6. stem ringan, 7. akar (eksperimental).

use crate::arabic::{TATWEEL, fold_digit, is_diacritic};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NormalizeOptions {
    /// Uraikan bentuk presentasi/ligatur (NFKC) dan kecilkan huruf Latin.
    pub unicode: bool,
    /// Abaikan harakat, tanwin, syaddah, sukun, alif khanjariyah.
    pub strip_diacritics: bool,
    /// Abaikan tatwil (kashida).
    pub strip_tatweel: bool,
    /// Samakan أ إ آ ٱ → ا
    pub fold_alif: bool,
    /// Samakan ى → ي
    pub fold_alif_maqsura: bool,
    /// Samakan ؤ → و
    pub fold_waw_hamza: bool,
    /// Samakan ئ → ي
    pub fold_ya_hamza: bool,
    /// Samakan ة → ه
    pub fold_ta_marbuta: bool,
    /// Angka Arab-Indik/Persia → angka Latin.
    pub fold_digits: bool,
    /// Samakan varian Persia (ی ک) → (ي ك). Selalu aman untuk teks Arab.
    pub fold_persian_letters: bool,
}

impl Default for NormalizeOptions {
    fn default() -> Self {
        Self::standard()
    }
}

impl NormalizeOptions {
    /// Representasi field `exact`: hanya normalisasi Unicode + huruf kecil.
    pub const fn exact() -> Self {
        Self {
            unicode: true,
            strip_diacritics: false,
            strip_tatweel: false,
            fold_alif: false,
            fold_alif_maqsura: false,
            fold_waw_hamza: false,
            fold_ya_hamza: false,
            fold_ta_marbuta: false,
            fold_digits: false,
            fold_persian_letters: false,
        }
    }

    /// Representasi field `norm`: tanpa harakat/tatwil, tanpa penyatuan huruf.
    pub const fn standard() -> Self {
        Self {
            unicode: true,
            strip_diacritics: true,
            strip_tatweel: true,
            fold_alif: false,
            fold_alif_maqsura: false,
            fold_waw_hamza: false,
            fold_ya_hamza: false,
            fold_ta_marbuta: false,
            fold_digits: true,
            fold_persian_letters: true,
        }
    }

    /// Semua penyatuan huruf aktif (dipakai field `stem`/`root` dan autocomplete).
    pub const fn loose() -> Self {
        Self {
            fold_alif: true,
            fold_alif_maqsura: true,
            fold_waw_hamza: true,
            fold_ya_hamza: true,
            fold_ta_marbuta: true,
            ..Self::standard()
        }
    }

    pub fn any_letter_fold(&self) -> bool {
        self.fold_alif || self.fold_alif_maqsura || self.fold_waw_hamza || self.fold_ya_hamza || self.fold_ta_marbuta
    }
}

/// Normalisasi satu karakter yang sudah melalui NFKC. Mengembalikan `None`
/// jika karakter harus dibuang.
#[inline]
fn map_char(c: char, o: &NormalizeOptions) -> Option<char> {
    if o.strip_diacritics && is_diacritic(c) {
        return None;
    }
    if o.strip_tatweel && c == TATWEEL {
        return None;
    }
    if o.fold_digits {
        if let Some(d) = fold_digit(c) {
            return Some(d);
        }
    }
    let c = match c {
        // Alif wasla diperlakukan sebagai alif + tanda wasla (diakritik).
        '\u{0671}' if o.strip_diacritics || o.fold_alif => 'ا',
        'أ' | 'إ' | 'آ' | '\u{0672}' | '\u{0673}' if o.fold_alif => 'ا',
        'ى' if o.fold_alif_maqsura => 'ي',
        'ؤ' if o.fold_waw_hamza => 'و',
        'ئ' if o.fold_ya_hamza => 'ي',
        'ة' if o.fold_ta_marbuta => 'ه',
        '\u{06CC}' if o.fold_persian_letters => 'ي', // Farsi yeh
        '\u{06A9}' if o.fold_persian_letters => 'ك', // keheh
        '\u{200C}' | '\u{200D}' => return None,      // ZWNJ / ZWJ
        other => other,
    };
    Some(c)
}

/// Normalisasi sebuah token (bukan teks utuh). Hasil NFKC dapat memuat spasi
/// (mis. ligatur ﷺ); pemanggil yang memerlukan token tunggal sebaiknya
/// memakai [`normalize_token_parts`].
pub fn normalize_token(token: &str, o: &NormalizeOptions) -> String {
    let mut out = String::with_capacity(token.len());
    if o.unicode {
        for c in token.nfkc() {
            if let Some(m) = map_char(c, o) {
                out.extend(m.to_lowercase());
            }
        }
    } else {
        for c in token.chars() {
            if let Some(m) = map_char(c, o) {
                out.push(m);
            }
        }
    }
    out
}

/// Seperti [`normalize_token`], tetapi memecah hasil yang mengandung
/// pemisah kata (akibat dekomposisi ligatur) menjadi beberapa bagian.
pub fn normalize_token_parts(token: &str, o: &NormalizeOptions) -> Vec<String> {
    let n = normalize_token(token, o);
    if n.chars().any(|c| !is_word_char_normalized(c)) {
        n.split(|c: char| !is_word_char_normalized(c))
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    } else if n.is_empty() {
        Vec::new()
    } else {
        vec![n]
    }
}

fn is_word_char_normalized(c: char) -> bool {
    c.is_alphanumeric() || is_diacritic(c) || c == TATWEEL || unicode_normalization::char::is_combining_mark(c)
}

/// Normalisasi untuk teks pendek seperti judul/nama (untuk autocomplete dan
/// slug pencarian metadata). Menyatukan semua varian huruf.
pub fn normalize_label(text: &str) -> String {
    let o = NormalizeOptions::loose();
    crate::tokenize::tokenize(text)
        .iter()
        .flat_map(|t| normalize_token_parts(&text[t.start..t.end], &o))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_harakat() {
        let o = NormalizeOptions::standard();
        assert_eq!(normalize_token("الصَّلَاةُ", &o), "الصلاة");
        assert_eq!(normalize_token("مُحَمَّدٌ", &o), "محمد");
        assert_eq!(normalize_token("كِتَابًا", &o), "كتابا");
        assert_eq!(normalize_token("هٰذَا", &o), "هذا"); // alif khanjariyah
    }

    #[test]
    fn strips_tatweel() {
        let o = NormalizeOptions::standard();
        assert_eq!(normalize_token("الصــلاة", &o), "الصلاة");
    }

    #[test]
    fn exact_keeps_harakat_but_orders_them() {
        let o = NormalizeOptions::exact();
        // syaddah+fathah dan fathah+syaddah harus menjadi bentuk kanonik yang sama
        let a = normalize_token("الص\u{0651}\u{064E}لاة", &o); // syaddah lalu fathah
        let b = normalize_token("الص\u{064E}\u{0651}لاة", &o); // fathah lalu syaddah
        assert_eq!(a, b);
        assert!(a.contains('\u{0651}'));
    }

    #[test]
    fn letter_folds_are_optional() {
        let std = NormalizeOptions::standard();
        assert_eq!(normalize_token("إسلام", &std), "إسلام");
        assert_eq!(normalize_token("ٱلْحَمْدُ", &std), "الحمد"); // wasla
        let mut o = std;
        o.fold_alif = true;
        assert_eq!(normalize_token("إسلام", &o), "اسلام");
        assert_eq!(normalize_token("آمن", &o), "امن");
        let l = NormalizeOptions::loose();
        assert_eq!(normalize_token("مسألة", &l), "مسالة".replace('ة', "ه"));
        assert_eq!(normalize_token("على", &l), "علي");
        assert_eq!(normalize_token("مسؤول", &l), "مسوول");
        assert_eq!(normalize_token("رئيس", &l), "رييس");
    }

    #[test]
    fn presentation_forms_and_ligatures() {
        let o = NormalizeOptions::standard();
        // ﻻ (FEFB) = لا
        assert_eq!(normalize_token("\u{FEFB}", &o), "لا");
        // ﷲ (FDF2) = الله
        assert_eq!(normalize_token("\u{FDF2}", &o), "الله");
        // ﷺ terurai menjadi beberapa kata
        let parts = normalize_token_parts("\u{FDFA}", &o);
        assert!(parts.len() >= 3, "{parts:?}");
    }

    #[test]
    fn digits() {
        let o = NormalizeOptions::standard();
        assert_eq!(normalize_token("١٢٣", &o), "123");
        assert_eq!(normalize_token("۴۵", &o), "45");
        assert_eq!(normalize_token("١٢٣", &NormalizeOptions::exact()), "١٢٣");
    }

    #[test]
    fn latin_lowercase() {
        assert_eq!(normalize_token("Pendidikan", &NormalizeOptions::standard()), "pendidikan");
        assert_eq!(normalize_token("ﬁqh", &NormalizeOptions::standard()), "fiqh");
    }

    #[test]
    fn label() {
        assert_eq!(normalize_label("المَجْمُوعُ شَرْحُ المُهَذَّب"), "المجموع شرح المهذب");
    }
}
