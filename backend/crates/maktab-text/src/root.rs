//! Ekstraksi akar kata Arab berbasis pola (wazan) — **EKSPERIMENTAL**.
//!
//! Pendekatan: buang klitik/afiks umum, lalu cocokkan kata dengan tabel
//! wazan (فاعل، مفعول، تفعيل، استفعال، ...) di mana huruf ف/ع/ل adalah slot
//! akar. Pendekatan ini tidak memakai kamus akar sehingga:
//! - akurat untuk kata turunan beraturan (كتب، كاتب، كتاب، مكتوب، مكتبة),
//! - dapat keliru untuk kata berhuruf lemah (أجوف/ناقص), kata pinjaman,
//!   dan kata yang huruf akarnya kebetulan sama dengan huruf tambahan pola.
//!
//! Karena itu mode akar dipisahkan dari pencarian biasa dan diberi label
//! eksperimental di antarmuka. Lihat docs/ARABIC_NORMALIZATION.md.

use crate::arabic::is_arabic_letter;

/// Wazan, diurutkan dari yang paling spesifik (huruf tetap terbanyak).
const PATTERNS: &[&str] = &[
    // 7 huruf
    "استفعال",
    // 6 huruf
    "مستفعل", "استفعل", "افتعال", "انفعال", "مفاعيل", "تفاعيل",
    // 5 huruf
    "مفعول", "تفعيل", "مفاعل", "تفاعل", "افتعل", "انفعل", "مفتعل", "منفعل", "فاعول",
    "فعالي", "مفعال", "فواعل", "افعال", "فعايل", "متفعل", "تفعلل",
    // 4 huruf
    "فاعل", "فعال", "فعول", "فعيل", "مفعل", "افعل", "تفعل", "يفعل", "نفعل", "فعلى",
];

const PROCLITICS: &[&str] = &["وال", "فال", "بال", "كال", "لل", "ال", "و", "ف", "ب", "ك", "ل", "س"];
const ENCLITICS: &[&str] = &[
    "كما", "هما", "تما", "تموه", "هم", "هن", "كم", "كن", "نا", "ها", "ات", "ان", "ون", "ين", "وا", "ية", "يه",
    "تم", "تن", "ه", "ة", "ي", "ك", "ت",
];

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

fn match_pattern(word: &[char]) -> Option<String> {
    for p in PATTERNS {
        let pc = chars(p);
        if pc.len() != word.len() {
            continue;
        }
        let mut root = String::new();
        let mut ok = true;
        for (pch, wch) in pc.iter().zip(word) {
            match pch {
                'ف' | 'ع' | 'ل' => root.push(*wch),
                fixed if fixed == wch => {}
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        if ok && root.chars().count() == 3 {
            return Some(root);
        }
    }
    None
}

/// Biaya pembuangan afiks: klitik yang hampir pasti afiks (ال، ة) murah,
/// huruf tunggal yang juga sering menjadi huruf akar (ك، ب، ل، ف، و، س) mahal.
fn proclitic_cost(p: &str) -> u32 {
    if p.chars().count() >= 2 { 0 } else { 2 }
}

fn enclitic_cost(e: &str) -> u32 {
    match e {
        "ة" | "ه" => 0,
        _ if e.chars().count() >= 2 => 1,
        _ => 2,
    }
}

/// Kandidat bentuk kata setelah pembuangan afiks beserta biayanya.
fn candidates(word: &str) -> Vec<(Vec<char>, u32)> {
    let mut stems: Vec<(String, u32)> = vec![(word.to_owned(), 0)];
    for p in PROCLITICS {
        if let Some(r) = word.strip_prefix(p) {
            if r.chars().count() >= 3 {
                stems.push((r.to_owned(), proclitic_cost(p)));
            }
        }
    }
    let base = stems.clone();
    for (s, c) in &base {
        for e in ENCLITICS {
            if let Some(r) = s.strip_suffix(e) {
                if r.chars().count() >= 3 {
                    stems.push((r.to_owned(), c + enclitic_cost(e)));
                }
            }
        }
    }
    stems.into_iter().map(|(s, c)| (chars(&s), c)).collect()
}

/// Kembalikan akar triliteral (perkiraan) untuk kata yang sudah dinormalisasi
/// `loose`, atau `None` jika tidak dapat ditentukan.
///
/// Semua kandidat (bentuk setelah pembuangan afiks × wazan) dinilai; biaya
/// terendah menang, seri dipecah dengan bentuk terpendek.
pub fn extract_root(word: &str) -> Option<String> {
    if word.chars().count() < 3 || !word.chars().all(is_arabic_letter) {
        return None;
    }
    let mut best: Option<(u32, usize, String)> = None;
    for (cand, cost) in candidates(word) {
        let (root, cost) = if cand.len() == 3 {
            (cand.iter().collect::<String>(), cost + 1)
        } else if let Some(r) = match_pattern(&cand) {
            (r, cost)
        } else {
            continue;
        };
        let key = (cost, cand.len());
        if best.as_ref().is_none_or(|(c, l, _)| key < (*c, *l)) {
            best = Some((key.0, key.1, root));
        }
    }
    best.map(|(_, _, r)| r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NormalizeOptions, normalize_token};

    fn r(w: &str) -> Option<String> {
        extract_root(&normalize_token(w, &NormalizeOptions::loose()))
    }

    #[test]
    fn ktb_family() {
        for w in ["كتب", "كتاب", "كاتب", "مكتوب", "مكتبة", "الكتاب", "والكتاب", "كتابة", "مكاتب"] {
            assert_eq!(r(w).as_deref(), Some("كتب"), "{w}");
        }
    }

    #[test]
    fn other_regular_roots() {
        assert_eq!(r("استغفار").as_deref(), Some("غفر"));
        assert_eq!(r("مستغفر").as_deref(), Some("غفر"));
        assert_eq!(r("تعليم").as_deref(), Some("علم"));
        assert_eq!(r("معلوم").as_deref(), Some("علم"));
        assert_eq!(r("اجتماع").as_deref(), Some("جمع"));
        assert_eq!(r("الجامع").as_deref(), Some("جمع"));
    }

    #[test]
    fn unknown_or_latin() {
        assert_eq!(r("islam"), None);
        assert_eq!(r("في"), None);
    }
}
