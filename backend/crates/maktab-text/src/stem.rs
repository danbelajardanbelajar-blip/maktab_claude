//! Light stemming Arab (varian light10, Larkey dkk.) untuk mode
//! "bentuk dasar". Input harus sudah dinormalisasi dengan
//! [`NormalizeOptions::loose`](crate::NormalizeOptions::loose).
//!
//! Light stemming **bukan** analisis morfologi: ia hanya membuang awalan
//! dan akhiran yang paling umum. Tujuannya meningkatkan recall
//! (والصلاة / بالصلاة / الصلاة → صلاه) tanpa mengklaim menemukan akar kata.
//! Untuk kata non-Arab, token dikembalikan apa adanya.

use crate::arabic::is_arabic_letter;

const PREFIXES: [&str; 6] = ["وال", "بال", "كال", "فال", "لل", "ال"];
const SUFFIXES: [&str; 9] = ["ها", "ان", "ات", "ون", "ين", "يه", "ية", "ه", "ي"];

fn char_len(s: &str) -> usize {
    s.chars().count()
}

pub fn light_stem(word: &str) -> String {
    if !word.chars().all(is_arabic_letter) {
        return word.to_owned();
    }
    let mut w: &str = word;
    if w.starts_with('و') && char_len(w) > 3 {
        w = &w['و'.len_utf8()..];
    }
    for p in PREFIXES {
        if let Some(rest) = w.strip_prefix(p) {
            if char_len(rest) >= 2 {
                w = rest;
                break;
            }
        }
    }
    loop {
        let mut changed = false;
        for s in SUFFIXES {
            if let Some(rest) = w.strip_suffix(s) {
                if char_len(rest) >= 2 && char_len(w) > 3 {
                    w = rest;
                    changed = true;
                    break;
                }
            }
        }
        if !changed {
            break;
        }
    }
    w.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NormalizeOptions, normalize_token};

    fn s(w: &str) -> String {
        light_stem(&normalize_token(w, &NormalizeOptions::loose()))
    }

    #[test]
    fn strips_clitics() {
        assert_eq!(s("الصلاة"), s("والصلاة"));
        assert_eq!(s("الصلاة"), s("بالصلاة"));
        assert_eq!(s("المسلمون"), s("المسلمين"));
        assert_eq!(s("كتابها"), "كتاب");
    }

    #[test]
    fn keeps_short_and_latin() {
        assert_eq!(s("من"), "من");
        assert_eq!(s("Islam"), "islam");
    }
}
