//! Analyzer MAKTAB untuk Tantivy.
//!
//! Satu fungsi [`analyze`] dipakai baik oleh indexer maupun highlighter
//! sehingga posisi dan bentuk token selalu konsisten.

use maktab_text::normalize::normalize_token_parts;
use maktab_text::{NormalizeOptions, root::extract_root, stem::light_stem, tokenize};
use tantivy::tokenizer::{Token, TokenStream, Tokenizer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Analysis {
    /// Peka harakat & bentuk huruf (hanya NFKC + huruf kecil).
    Exact,
    /// Tanpa harakat/tatwil, tanpa penyatuan huruf.
    Norm,
    /// Seperti `Norm` tetapi karakter dibalik (indeks akhiran).
    Rev,
    /// Light stem di atas normalisasi longgar.
    Stem,
    /// Akar triliteral eksperimental (fallback: stem).
    Root,
}

impl Analysis {
    pub const fn tokenizer_name(self) -> &'static str {
        match self {
            Analysis::Exact => "mk_exact",
            Analysis::Norm => "mk_norm",
            Analysis::Rev => "mk_rev",
            Analysis::Stem => "mk_stem",
            Analysis::Root => "mk_root",
        }
    }

    pub const ALL: [Analysis; 5] = [Analysis::Exact, Analysis::Norm, Analysis::Rev, Analysis::Stem, Analysis::Root];
}

/// Token hasil analisis: offset byte ke teks asli, posisi, bentuk indeks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyzedToken {
    pub start: usize,
    pub end: usize,
    pub position: usize,
    pub term: String,
}

/// Ubah satu kata (bentuk sudah dipotong tokenizer) menjadi term indeks.
pub fn analyze_word(word: &str, mode: Analysis) -> Vec<String> {
    match mode {
        Analysis::Exact => normalize_token_parts(word, &NormalizeOptions::exact()),
        Analysis::Norm => normalize_token_parts(word, &NormalizeOptions::standard()),
        Analysis::Rev => normalize_token_parts(word, &NormalizeOptions::standard())
            .into_iter()
            .map(|s| s.chars().rev().collect())
            .collect(),
        Analysis::Stem => normalize_token_parts(word, &NormalizeOptions::loose())
            .into_iter()
            .map(|s| light_stem(&s))
            .collect(),
        Analysis::Root => normalize_token_parts(word, &NormalizeOptions::loose())
            .into_iter()
            .map(|s| extract_root(&s).unwrap_or_else(|| light_stem(&s)))
            .collect(),
    }
}

pub fn analyze(text: &str, mode: Analysis) -> Vec<AnalyzedToken> {
    let mut out = Vec::new();
    let mut position = 0usize;
    for raw in tokenize(text) {
        for term in analyze_word(&text[raw.start..raw.end], mode) {
            out.push(AnalyzedToken { start: raw.start, end: raw.end, position, term });
            position += 1;
        }
    }
    out
}

#[derive(Clone)]
pub struct MaktabTokenizer {
    mode: Analysis,
}

impl MaktabTokenizer {
    pub fn new(mode: Analysis) -> Self {
        Self { mode }
    }
}

pub struct MaktabTokenStream {
    tokens: std::vec::IntoIter<AnalyzedToken>,
    current: Token,
}

impl Tokenizer for MaktabTokenizer {
    type TokenStream<'a> = MaktabTokenStream;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> Self::TokenStream<'a> {
        MaktabTokenStream { tokens: analyze(text, self.mode).into_iter(), current: Token::default() }
    }
}

impl TokenStream for MaktabTokenStream {
    fn advance(&mut self) -> bool {
        match self.tokens.next() {
            Some(t) => {
                self.current = Token {
                    offset_from: t.start,
                    offset_to: t.end,
                    position: t.position,
                    text: t.term,
                    position_length: 1,
                };
                true
            }
            None => false,
        }
    }

    fn token(&self) -> &Token {
        &self.current
    }

    fn token_mut(&mut self) -> &mut Token {
        &mut self.current
    }
}

pub fn register_tokenizers(index: &tantivy::Index) {
    for mode in Analysis::ALL {
        index.tokenizers().register(mode.tokenizer_name(), MaktabTokenizer::new(mode));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_and_offsets() {
        let t = "قَالَ الإِمَامُ ﷺ";
        let toks = analyze(t, Analysis::Norm);
        assert_eq!(toks[0].term, "قال");
        assert_eq!(&t[toks[1].start..toks[1].end], "الإِمَامُ");
        // ligatur ﷺ terurai menjadi beberapa posisi dengan offset yang sama
        let lig: Vec<_> = toks.iter().filter(|x| &t[x.start..x.end] == "ﷺ").collect();
        assert!(lig.len() >= 3);
        assert!(lig.windows(2).all(|w| w[1].position == w[0].position + 1));
    }

    #[test]
    fn rev_and_root() {
        assert_eq!(analyze_word("التعليم", Analysis::Rev), vec!["ميلعتلا"]);
        assert_eq!(analyze_word("مَكْتَبَةٌ", Analysis::Root), vec!["كتب"]);
    }
}
