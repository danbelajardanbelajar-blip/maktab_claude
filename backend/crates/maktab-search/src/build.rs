//! Penerjemah AST query → `tantivy::Query`.

use crate::analyzer::{Analysis, analyze_word};
use crate::options::{Filters, LetterFolds, MatchMode, SearchOptions, U64Range};
use crate::query::{Node, TermSpec, Wildcard};
use crate::schema::{Fields, Layer};
use std::ops::Bound;
use tantivy::Term;
use tantivy::query::{
    BooleanQuery, BoostQuery, FuzzyTermQuery, Occur, PhraseQuery, Query, RangeQuery, RegexPhraseQuery, RegexQuery,
    TermQuery, TermSetQuery,
};
use tantivy::schema::{Field, IndexRecordOption};

/// Batas jumlah ekspansi term untuk regex/wildcard di dalam frasa.
const MAX_PHRASE_EXPANSIONS: u32 = 4096;

#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error("Pola tidak valid: {0}")]
    Pattern(String),
    #[error("{0}")]
    Unsupported(String),
}

/// Satu "kata" query setelah dianalisis menjadi pola untuk satu field.
#[derive(Debug, Clone)]
pub enum Pat {
    Lit(String),
    Regex(String),
}

impl Pat {
    fn as_regex(&self) -> String {
        match self {
            Pat::Lit(s) => regex_syntax_escape(s),
            Pat::Regex(r) => r.clone(),
        }
    }
}

fn regex_syntax_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if "\\.+*?()|[]{}^$#&-~".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Kelas karakter ekuivalen menurut penyatuan huruf yang dipilih.
fn char_class(c: char, f: &LetterFolds) -> Option<&'static str> {
    const ALIF: &str = "اأإآ";
    match c {
        'ا' | 'أ' | 'إ' | 'آ' if f.alif => Some(ALIF),
        'ي' | 'ى' | 'ئ' => match (f.alif_maqsura, f.ya_hamza, c) {
            (true, true, _) => Some("يىئ"),
            (true, false, 'ي' | 'ى') => Some("يى"),
            (false, true, 'ي' | 'ئ') => Some("يئ"),
            _ => None,
        },
        'و' | 'ؤ' if f.waw_hamza => Some("وؤ"),
        'ة' | 'ه' if f.ta_marbuta => Some("ةه"),
        _ => None,
    }
}

/// Pecah kata menjadi daftar potongan regex per karakter.
fn char_pieces(word: &str, folds: &LetterFolds) -> Vec<String> {
    word.chars()
        .map(|c| match char_class(c, folds) {
            Some(cls) => format!("[{cls}]"),
            None => regex_syntax_escape(&c.to_string()),
        })
        .collect()
}

pub struct Builder<'a> {
    pub fields: &'a Fields,
    pub opts: &'a SearchOptions,
    /// Kamus kata terbalik (indeks ramping) untuk akhiran cepat.
    pub rev: Option<&'a crate::revterms::RevTerms>,
    /// Bila ada: pola berhingga (penyatuan huruf, klitik) diperluas menjadi
    /// term nyata yang diberi skor BM25, bukan regex berskor konstan.
    pub searcher: Option<&'a tantivy::Searcher>,
}

/// Batas term hasil perluasan pola berhingga sebelum kembali ke regex.
const MAX_SCORED_EXPANSIONS: usize = 256;

/// Batas ekspansi akhiran lewat kamus terbalik.
pub const MAX_SUFFIX_EXPANSIONS: usize = 50_000;

impl Builder<'_> {
    /// Tolak kombinasi yang tidak dapat dipenuhi indeks, alih-alih diam-diam
    /// mencari di tempat lain:
    /// - indeks ramping hanya mendukung mode Normal;
    /// - stem & akar hanya diindeks untuk isi halaman;
    /// - judul bab hanya diindeks untuk mode Normal.
    pub fn check_supported(&self) -> Result<(), BuildError> {
        if self.fields.lean && !self.fields.extended && self.opts.mode != MatchMode::Normalized {
            let name = match self.opts.mode {
                MatchMode::Exact => "Harakat persis",
                MatchMode::Stem => "Bentuk kata (stem)",
                MatchMode::Root => "Akar kata",
                MatchMode::Normalized => "Normal",
            };
            return Err(BuildError::Unsupported(format!(
                "Mode \"{name}\" belum tersedia untuk koleksi ini. Gunakan mode Normal."
            )));
        }
        let o = self.opts;
        // Tanpa cakupan sama sekali = isi halaman (lihat `text_fields`).
        let elsewhere = o.in_footnotes || o.in_headings;
        match o.mode {
            MatchMode::Stem | MatchMode::Root if !o.in_body && elsewhere => Err(BuildError::Unsupported(
                "Mode bentuk dasar dan akar kata hanya mencari di isi halaman, bukan catatan kaki atau judul bab. \
                 Sertakan isi halaman, atau gunakan mode Normal."
                    .into(),
            )),
            MatchMode::Exact if !o.in_body && !o.in_footnotes && o.in_headings => Err(BuildError::Unsupported(
                "Judul bab hanya dapat dicari dengan mode Normal.".into(),
            )),
            _ => Ok(()),
        }
    }

    pub fn analysis(&self) -> Analysis {
        match self.opts.mode {
            MatchMode::Exact => Analysis::Exact,
            MatchMode::Normalized => Analysis::Norm,
            MatchMode::Stem => Analysis::Stem,
            MatchMode::Root => Analysis::Root,
        }
    }

    /// Field yang dicari untuk mode & cakupan saat ini.
    fn text_fields(&self, for_sequence: bool) -> Vec<Field> {
        let f = self.fields;
        let o = self.opts;
        let mut v = Vec::new();
        match o.mode {
            MatchMode::Exact => {
                if o.in_body {
                    v.push(f.body_exact);
                }
                if o.in_footnotes {
                    v.push(f.foot_exact);
                }
            }
            MatchMode::Normalized => {
                if o.in_body {
                    v.push(f.body_norm);
                }
                if o.in_footnotes {
                    v.push(f.foot_norm);
                }
                if o.in_headings {
                    v.push(f.head_norm);
                }
                if o.cross_page && for_sequence && o.in_body {
                    v.push(f.bridge_norm);
                }
            }
            MatchMode::Stem => v.push(f.body_stem),
            MatchMode::Root => v.push(f.body_root),
        }
        if v.is_empty() {
            v.push(match o.mode {
                MatchMode::Exact => f.body_exact,
                MatchMode::Normalized => f.body_norm,
                MatchMode::Stem => f.body_stem,
                MatchMode::Root => f.body_root,
            });
        }
        v
    }

    /// Analisis satu kata query menjadi satu atau beberapa pola berurutan
    /// (lebih dari satu bila kata berupa ligatur yang terurai).
    pub fn word_patterns(&self, word: &str, wildcard: &Wildcard) -> Vec<Pat> {
        let parts = analyze_word(word, self.analysis());
        let o = self.opts;
        let n = parts.len();
        parts
            .into_iter()
            .enumerate()
            .map(|(i, part)| {
                let first = i == 0;
                let last = i + 1 == n;
                let needs_regex = match o.mode {
                    MatchMode::Normalized => o.folds.any() || o.attached_clitics,
                    MatchMode::Exact => o.ignore_tatweel,
                    _ => false,
                };
                let wc_lead = first && matches!(wildcard, Wildcard::Suffix | Wildcard::Infix);
                let wc_trail = last && matches!(wildcard, Wildcard::Prefix | Wildcard::Infix);
                let partial = !o.whole_word && matches!(o.mode, MatchMode::Normalized | MatchMode::Exact);
                if !needs_regex && !wc_lead && !wc_trail && !partial {
                    return Pat::Lit(part);
                }
                let pieces = match o.mode {
                    MatchMode::Normalized => char_pieces(&part, &o.folds),
                    _ => part.chars().map(|c| regex_syntax_escape(&c.to_string())).collect(),
                };
                let sep = if o.mode == MatchMode::Exact && o.ignore_tatweel { "ـ*" } else { "" };
                let mut body = pieces.join(sep);
                if o.mode == MatchMode::Normalized && o.attached_clitics && first && !wc_lead && !partial {
                    body = clitic_regex(&part, &o.folds, &body);
                }
                let lead = if wc_lead || partial { ".*" } else { "" };
                let trail = if wc_trail || partial { ".*" } else { "" };
                Pat::Regex(format!("{lead}{body}{trail}"))
            })
            .collect()
    }

    fn term(&self, field: Field, s: &str) -> Term {
        Term::from_field_text(field, s)
    }

    fn pat_query(&self, field: Field, p: &Pat) -> Result<Box<dyn Query>, BuildError> {
        Ok(match p {
            Pat::Lit(s) => Box::new(TermQuery::new(self.term(field, s), IndexRecordOption::WithFreqs)),
            Pat::Regex(r) => {
                if let Some(q) = self.scored_expansion(field, r) {
                    return Ok(q);
                }
                Box::new(RegexQuery::from_pattern(r, field).map_err(|e| BuildError::Pattern(e.to_string()))?)
            }
        })
    }

    /// Pola tanpa `.*` (hanya kelas huruf/klitik) menghasilkan sedikit term:
    /// kumpulkan term nyata dari kamus setiap segmen lalu gabungkan sebagai
    /// `TermQuery` sehingga peringkat memakai BM25 seperti kata biasa.
    fn scored_expansion(&self, field: Field, pattern: &str) -> Option<Box<dyn Query>> {
        let searcher = self.searcher?;
        if pattern.contains(".*") {
            return None;
        }
        let re = tantivy_fst::Regex::new(pattern).ok()?;
        let mut terms: std::collections::BTreeSet<Vec<u8>> = std::collections::BTreeSet::new();
        for seg in searcher.segment_readers() {
            let inv = seg.inverted_index(field).ok()?;
            let mut stream = inv.terms().search(&re).into_stream().ok()?;
            while stream.advance() {
                terms.insert(stream.key().to_vec());
                if terms.len() > MAX_SCORED_EXPANSIONS {
                    return None;
                }
            }
        }
        let subs: Vec<(Occur, Box<dyn Query>)> = terms
            .into_iter()
            .filter_map(|t| String::from_utf8(t).ok())
            .map(|t| {
                let q: Box<dyn Query> = Box::new(TermQuery::new(Term::from_field_text(field, &t), IndexRecordOption::WithFreqs));
                (Occur::Should, q)
            })
            .collect();
        Some(Box::new(BooleanQuery::new(subs)))
    }

    /// Urutan pola (frasa) pada satu field dengan offset posisi eksplisit.
    fn seq_query(&self, field: Field, pats: &[(usize, Pat)], slop: u32) -> Result<Box<dyn Query>, BuildError> {
        if pats.len() == 1 && pats[0].0 == 0 {
            return self.pat_query(field, &pats[0].1);
        }
        if pats.iter().all(|(_, p)| matches!(p, Pat::Lit(_))) {
            let terms = pats
                .iter()
                .map(|(off, p)| match p {
                    Pat::Lit(s) => (*off, self.term(field, s)),
                    Pat::Regex(_) => unreachable!(),
                })
                .collect();
            Ok(Box::new(PhraseQuery::new_with_offset_and_slop(terms, slop)))
        } else {
            let terms = pats.iter().map(|(off, p)| (*off, p.as_regex())).collect();
            let mut q = RegexPhraseQuery::new_with_offset_and_slop(field, terms, slop);
            q.set_max_expansions(MAX_PHRASE_EXPANSIONS);
            Ok(Box::new(q))
        }
    }

    fn any_field<F>(&self, for_sequence: bool, mut f: F) -> Result<Box<dyn Query>, BuildError>
    where
        F: FnMut(Field) -> Result<Box<dyn Query>, BuildError>,
    {
        let fields = self.text_fields(for_sequence);
        if fields.len() == 1 {
            return f(fields[0]);
        }
        let subs = fields.into_iter().map(|fl| Ok((Occur::Should, f(fl)?))).collect::<Result<Vec<_>, BuildError>>()?;
        Ok(Box::new(BooleanQuery::new(subs)))
    }

    fn term_node(&self, t: &TermSpec) -> Result<Box<dyn Query>, BuildError> {
        if t.wildcard == Wildcard::Suffix && self.opts.mode == MatchMode::Normalized && self.opts.whole_word {
            return self.suffix_query(t);
        }
        // Infiks (*كلم*) dan pencocokan sebagian kata: lewat kamus kata terbalik
        // di memori (satu FST) daripada regex atas kamus term setiap segmen.
        let partial = t.wildcard == Wildcard::Infix || (!self.opts.whole_word && t.wildcard == Wildcard::None);
        if partial && self.opts.mode == MatchMode::Normalized && self.fields.lean {
            if let Some(q) = self.infix_query(t)? {
                return Ok(q);
            }
        }
        let pats = self.word_patterns(&t.text, &t.wildcard);
        if pats.is_empty() {
            return Err(BuildError::Unsupported(format!("Kata '{}' tidak dapat dicari", t.text)));
        }
        let fuzzy = (t.fuzzy || self.opts.fuzzy) && t.wildcard == Wildcard::None;
        let seq: Vec<(usize, Pat)> = pats.into_iter().enumerate().collect();
        let exact = self.any_field(seq.len() > 1, |fl| self.seq_query(fl, &seq, 0))?;
        if !fuzzy || seq.len() != 1 {
            return Ok(exact);
        }
        let Pat::Lit(word) = &seq[0].1 else { return Ok(exact) };
        let len = word.chars().count();
        if len < 3 {
            return Ok(exact);
        }
        let distance = if len <= 5 { 1 } else { 2 };
        let fz = self.any_field(false, |fl| {
            Ok(Box::new(FuzzyTermQuery::new(self.term(fl, word), distance, true)) as Box<dyn Query>)
        })?;
        Ok(Box::new(BooleanQuery::new(vec![
            (Occur::Should, Box::new(BoostQuery::new(exact, 2.0)) as Box<dyn Query>),
            (Occur::Should, fz),
        ])))
    }

    /// Akhiran: dicari pada field kata terbalik sebagai awalan (efisien).
    fn suffix_query(&self, t: &TermSpec) -> Result<Box<dyn Query>, BuildError> {
        let parts = analyze_word(&t.text, Analysis::Norm);
        let Some(last) = parts.last() else {
            return Err(BuildError::Unsupported("Kata kosong".into()));
        };
        let mut pieces = char_pieces(last, &self.opts.folds);
        pieces.reverse();
        if self.fields.lean {
            if let Some(rev) = self.rev {
                // Akhiran = awalan pada kamus terbalik → daftar term asli.
                let pattern = format!("{}.*", pieces.concat());
                let terms = rev.expand(&pattern, MAX_SUFFIX_EXPANSIONS).map_err(|n| {
                    BuildError::Unsupported(format!(
                        "Akhiran terlalu umum (lebih dari {n} bentuk kata). Tambahkan huruf atau kata lain."
                    ))
                })?;
                return self.any_field(false, |fl| {
                    Ok(Box::new(TermSetQuery::new(terms.iter().map(|t| Term::from_field_text(fl, t)))) as Box<dyn Query>)
                });
            }
            // Tanpa kamus terbalik: pola akhiran langsung pada kamus term (lambat).
            let pattern = format!(".*{}", char_pieces(last, &self.opts.folds).concat());
            return self.any_field(false, |fl| {
                Ok(Box::new(RegexQuery::from_pattern(&pattern, fl).map_err(|e| BuildError::Pattern(e.to_string()))?) as Box<dyn Query>)
            });
        }
        let pattern = format!("{}.*", pieces.concat());
        Ok(Box::new(RegexQuery::from_pattern(&pattern, self.fields.body_rev).map_err(|e| BuildError::Pattern(e.to_string()))?))
    }

    /// "Mengandung" = mengandung versi terbalik pada kamus terbalik.
    fn infix_query(&self, t: &TermSpec) -> Result<Option<Box<dyn Query>>, BuildError> {
        let Some(rev) = self.rev else { return Ok(None) };
        let parts = analyze_word(&t.text, Analysis::Norm);
        if parts.len() != 1 {
            return Ok(None);
        }
        let mut pieces = char_pieces(&parts[0], &self.opts.folds);
        pieces.reverse();
        let pattern = format!(".*{}.*", pieces.concat());
        let terms = rev.expand(&pattern, MAX_SUFFIX_EXPANSIONS).map_err(|n| {
            BuildError::Unsupported(format!("Potongan kata terlalu umum (lebih dari {n} bentuk kata). Tambahkan huruf."))
        })?;
        Ok(Some(self.any_field(false, |fl| {
            Ok(Box::new(TermSetQuery::new(terms.iter().map(|t| Term::from_field_text(fl, t)))) as Box<dyn Query>)
        })?))
    }

    fn words_to_seq(&self, words: &[String]) -> Vec<(usize, Pat)> {
        let mut out = Vec::new();
        let mut pos = 0;
        for w in words {
            for p in self.word_patterns(w, &Wildcard::None) {
                out.push((pos, p));
                pos += 1;
            }
        }
        out
    }

    fn phrase_node(&self, words: &[String], slop: u32) -> Result<Box<dyn Query>, BuildError> {
        let seq = self.words_to_seq(words);
        if seq.is_empty() {
            return Err(BuildError::Unsupported("Frasa kosong".into()));
        }
        self.any_field(true, |fl| self.seq_query(fl, &seq, slop))
    }

    /// NEAR/n: maksimal `n` kata di antara kedua kata.
    ///
    /// - Tak berurutan: `Phrase(a,b,slop n) ∪ Phrase(b,a,slop n)`. Slop Tantivy
    ///   menerima a…b dengan ≤ n kata di antara, dan b…a dengan ≤ n−2 kata;
    ///   gabungan kedua arah tepat = "≤ n kata di antara, urutan bebas".
    /// - Berurutan (ONEAR): gabungan frasa dengan offset eksplisit 1..n+1 agar
    ///   urutan terbalik tidak ikut cocok.
    fn near_node(&self, l: &TermSpec, r: &TermSpec, distance: u32, ordered: bool) -> Result<Box<dyn Query>, BuildError> {
        let lp = self.word_patterns(&l.text, &Wildcard::None);
        let rp = self.word_patterns(&r.text, &Wildcard::None);
        if lp.len() != 1 || rp.len() != 1 {
            return Err(BuildError::Unsupported("NEAR hanya mendukung kata tunggal".into()));
        }
        let (a, b) = (lp[0].clone(), rp[0].clone());
        self.any_field(true, |fl| {
            let mut subs: Vec<(Occur, Box<dyn Query>)> = Vec::new();
            if ordered {
                for gap in 0..=distance as usize {
                    subs.push((Occur::Should, self.seq_query(fl, &[(0, a.clone()), (gap + 1, b.clone())], 0)?));
                }
            } else {
                subs.push((Occur::Should, self.seq_query(fl, &[(0, a.clone()), (1, b.clone())], distance)?));
                subs.push((Occur::Should, self.seq_query(fl, &[(0, b.clone()), (1, a.clone())], distance)?));
            }
            Ok(Box::new(BooleanQuery::new(subs)) as Box<dyn Query>)
        })
    }

    pub fn node(&self, n: &Node) -> Result<Box<dyn Query>, BuildError> {
        match n {
            Node::Term(t) => self.term_node(t),
            Node::Phrase { words, slop } => self.phrase_node(words, *slop),
            Node::Near { left, right, distance, ordered } => self.near_node(left, right, *distance, *ordered),
            Node::And(items) => {
                let mut subs = Vec::with_capacity(items.len());
                for it in items {
                    match it {
                        Node::Not(inner) => subs.push((Occur::MustNot, self.node(inner)?)),
                        other => subs.push((Occur::Must, self.node(other)?)),
                    }
                }
                Ok(Box::new(BooleanQuery::new(subs)))
            }
            Node::Or(items) => {
                let subs = items.iter().map(|it| Ok((Occur::Should, self.node(it)?))).collect::<Result<Vec<_>, BuildError>>()?;
                Ok(Box::new(BooleanQuery::new(subs)))
            }
            Node::Not(_) => Err(BuildError::Unsupported("NOT harus digabung dengan kata lain".into())),
        }
    }

    /// Klausa peningkat skor (tidak mengubah himpunan hasil): kecocokan
    /// judul/pengarang, judul bab, dan kedekatan kata untuk query multi-kata.
    pub fn boosts(&self, n: &Node, allow_proximity: bool) -> Vec<Box<dyn Query>> {
        let mut terms = Vec::new();
        crate::query::positive_terms(n, &mut terms);
        let plain: Vec<String> = terms
            .iter()
            .filter(|t| t.wildcard == Wildcard::None)
            .flat_map(|t| analyze_word(&t.text, Analysis::Norm))
            .collect();
        let mut out: Vec<Box<dyn Query>> = Vec::new();
        for w in plain.iter().take(8) {
            out.push(Box::new(BoostQuery::new(
                Box::new(TermQuery::new(Term::from_field_text(self.fields.title_norm, w), IndexRecordOption::WithFreqs)),
                0.6,
            )));
            out.push(Box::new(BoostQuery::new(
                Box::new(TermQuery::new(Term::from_field_text(self.fields.head_norm, w), IndexRecordOption::WithFreqs)),
                0.4,
            )));
        }
        if let Node::And(items) = n {
            if allow_proximity && items.len() >= 2 && items.iter().all(|i| matches!(i, Node::Term(t) if t.wildcard == Wildcard::None)) && plain.len() >= 2 {
                let terms: Vec<Term> =
                    plain.iter().take(6).map(|w| Term::from_field_text(self.fields.body_norm, w)).collect();
                // Kata berdekatan (slop 4) dan kata persis berurutan (slop 0)
                // diberi bobot; urutan persis paling tinggi.
                let mut near = PhraseQuery::new(terms.clone());
                near.set_slop(4);
                out.push(Box::new(BoostQuery::new(Box::new(near), 1.5)));
                out.push(Box::new(BoostQuery::new(Box::new(PhraseQuery::new(terms)), 2.0)));
            }
        }
        out
    }
}

/// Regex klitik: (و|ف)? (ب|ك|ل)? + kata; untuk kata berawalan ال juga
/// bentuk لل (لِلصلاة).
fn clitic_regex(part: &str, folds: &LetterFolds, body: &str) -> String {
    let base = format!("([وف]?[بكل]?){body}");
    if let Some(rest) = part.strip_prefix("ال") {
        if !rest.is_empty() {
            let rest_re = char_pieces(rest, folds).concat();
            return format!("({base}|[وف]?لل{rest_re})");
        }
    }
    base
}

fn u64_set(field: Field, values: &[u64]) -> Option<Box<dyn Query>> {
    if values.is_empty() {
        return None;
    }
    Some(Box::new(TermSetQuery::new(values.iter().map(|v| Term::from_field_u64(field, *v)))))
}

fn u64_range(field: Field, r: &U64Range) -> Option<Box<dyn Query>> {
    if r.is_empty() {
        return None;
    }
    let lo = r.min.map_or(Bound::Unbounded, |v| Bound::Included(Term::from_field_u64(field, v)));
    let hi = r.max.map_or(Bound::Unbounded, |v| Bound::Included(Term::from_field_u64(field, v)));
    Some(Box::new(RangeQuery::new(lo, hi)))
}

/// Klausa filter (termasuk hak akses) sebagai daftar `Must`.
pub fn filter_clauses(f: &Fields, flt: &Filters, layers: &[Layer], access: &[u64]) -> Vec<Box<dyn Query>> {
    let mut v: Vec<Box<dyn Query>> = Vec::new();
    let sets: [(Field, &Vec<u64>); 13] = [
        (f.book_id, &flt.book_ids),
        (f.edition_id, &flt.edition_ids),
        (f.volume_id, &flt.volume_ids),
        (f.chapter_ids, &flt.chapter_ids),
        (f.author_ids, &flt.author_ids),
        (f.category_ids, &flt.category_ids),
        (f.collection_ids, &flt.collection_ids),
        (f.language_id, &flt.language_ids),
        (f.madhhab_id, &flt.madhhab_ids),
        (f.publisher_id, &flt.publisher_ids),
        (f.muhaqqiq_ids, &flt.muhaqqiq_ids),
        (f.century_h, &flt.century_h),
        (f.verified, &flt.verified),
    ];
    for (field, vals) in sets {
        if let Some(q) = u64_set(field, vals) {
            v.push(q);
        }
    }
    for (field, r) in [(f.death_h, &flt.death_h), (f.pub_year, &flt.pub_year), (f.page_seq, &flt.page_seq)] {
        if let Some(q) = u64_range(field, r) {
            v.push(q);
        }
    }
    if !layers.is_empty() {
        let l: Vec<u64> = layers.iter().map(|l| *l as u64).collect();
        v.push(u64_set(f.layer, &l).expect("non-empty"));
    }
    // Hak akses selalu diterapkan; daftar kosong berarti tidak ada akses.
    v.push(Box::new(TermSetQuery::new(access.iter().map(|a| Term::from_field_u64(f.access, *a)))));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_classes() {
        let f = LetterFolds { alif: true, ..Default::default() };
        assert_eq!(char_pieces("إسلام", &f).concat(), "[اأإآ]سل[اأإآ]م");
        let f = LetterFolds { alif_maqsura: true, ..Default::default() };
        assert_eq!(char_pieces("على", &f).concat(), "عل[يى]");
        let f = LetterFolds { ta_marbuta: true, ..Default::default() };
        assert_eq!(char_pieces("صلاة", &f).concat(), "صلا[ةه]");
    }

    #[test]
    fn clitics() {
        let r = clitic_regex("الصلاة", &LetterFolds::default(), "الصلاة");
        let re = regex::Regex::new(&format!("^{r}$")).unwrap();
        for w in ["الصلاة", "والصلاة", "بالصلاة", "للصلاة", "فللصلاة", "وبالصلاة"] {
            assert!(re.is_match(w), "{w}");
        }
        assert!(!re.is_match("صلاة"));
    }
}
