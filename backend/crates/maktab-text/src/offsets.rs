//! Konversi offset antara byte (UTF-8), code point, unit UTF-16, dan
//! grapheme cluster, serta pemotongan cuplikan yang aman.
//!
//! Backend menyimpan semua offset sebagai byte UTF-8. API mengirim fragmen
//! teks yang sudah dipotong (bukan offset) ke frontend sehingga tidak ada
//! kesalahan konversi di JavaScript (yang memakai UTF-16). Untuk konsumen
//! API yang membutuhkan offset numerik, sediakan konversi di sini.

use unicode_segmentation::UnicodeSegmentation;

/// Byte offset → indeks code point.
pub fn byte_to_char(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

/// Byte offset → indeks unit UTF-16 (seperti `String.prototype.length` JS).
pub fn byte_to_utf16(text: &str, byte: usize) -> usize {
    text[..byte].chars().map(char::len_utf16).sum()
}

/// Indeks unit UTF-16 → byte offset. Mengembalikan `None` jika berada di
/// tengah pasangan surrogate atau di luar teks.
pub fn utf16_to_byte(text: &str, u16_idx: usize) -> Option<usize> {
    let mut acc = 0usize;
    for (b, c) in text.char_indices() {
        if acc == u16_idx {
            return Some(b);
        }
        acc += c.len_utf16();
        if acc > u16_idx {
            return None;
        }
    }
    (acc == u16_idx).then_some(text.len())
}

/// Indeks code point → byte offset.
pub fn char_to_byte(text: &str, ch: usize) -> Option<usize> {
    if ch == text.chars().count() {
        return Some(text.len());
    }
    text.char_indices().nth(ch).map(|(b, _)| b)
}

/// Geser offset byte ke batas grapheme cluster terdekat ke kiri, sehingga
/// harakat tidak pernah terpisah dari huruf dasarnya.
pub fn floor_grapheme(text: &str, byte: usize) -> usize {
    let byte = byte.min(text.len());
    let mut last = 0;
    for (b, _) in text.grapheme_indices(true) {
        if b > byte {
            break;
        }
        last = b;
    }
    if byte == text.len() { text.len() } else { last }
}

/// Geser offset byte ke batas grapheme cluster terdekat ke kanan.
pub fn ceil_grapheme(text: &str, byte: usize) -> usize {
    let byte = byte.min(text.len());
    for (b, _) in text.grapheme_indices(true) {
        if b >= byte {
            return b;
        }
    }
    text.len()
}

/// Jumlah grapheme cluster (karakter yang dilihat pengguna).
pub fn grapheme_len(text: &str) -> usize {
    text.graphemes(true).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_with_harakat() {
        let t = "الصَّلَاةُ";
        // 6 huruf + 4 harakat = 10 code point, 20 byte, 10 unit UTF-16
        assert_eq!(t.len(), 20);
        assert_eq!(byte_to_char(t, t.len()), 10);
        assert_eq!(byte_to_utf16(t, t.len()), 10);
        assert_eq!(grapheme_len(t), 6);
    }

    #[test]
    fn surrogate_pairs() {
        let t = "a𝔸b"; // 𝔸 = 4 byte, 2 unit UTF-16
        assert_eq!(byte_to_utf16(t, 5), 3);
        assert_eq!(utf16_to_byte(t, 3), Some(5));
        assert_eq!(utf16_to_byte(t, 2), None); // tengah surrogate
        assert_eq!(char_to_byte(t, 2), Some(5));
    }

    #[test]
    fn roundtrip_all_boundaries() {
        let t = "قَالَ 𝔸 النَّوَوِيُّ ﷺ";
        for (b, _) in t.char_indices() {
            let u = byte_to_utf16(t, b);
            assert_eq!(utf16_to_byte(t, u), Some(b));
            let c = byte_to_char(t, b);
            assert_eq!(char_to_byte(t, c), Some(b));
        }
    }

    #[test]
    fn grapheme_snapping_keeps_harakat() {
        let t = "بَب";
        // byte 2 = awal fathah (tengah grapheme "بَ")
        assert_eq!(floor_grapheme(t, 2), 0);
        assert_eq!(ceil_grapheme(t, 2), 4);
    }
}
