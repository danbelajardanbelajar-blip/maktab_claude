//! Highlight akurat pada teks asli.
//!
//! Highlighter menganalisis ulang teks asli dengan analyzer yang sama
//! dengan indeks, mencocokkan token ternormalisasi dengan AST query, lalu
//! memetakan kecocokan kembali ke rentang byte teks asli. Karena batas
//! token selalu batas kata, harakat tidak pernah terpotong dari hurufnya.

use crate::analyzer::{AnalyzedToken, analyze};
use crate::build::{Builder, Pat};
use crate::options::{MatchMode, SearchOptions};
use crate::query::{Node, TermSpec, Wildcard};
use crate::schema::Fields;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Fragment {
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hl: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snippet {
    pub fragments: Vec<Fragment>,
    pub truncated_start: bool,
    pub truncated_end: bool,
}

enum WordM {
    Eq(String),
    Re(regex::Regex),
    Fuzzy(String, usize),
}

impl WordM {
    fn is_match(&self, s: &str) -> bool {
        match self {
            WordM::Eq(w) => w == s,
            WordM::Re(r) => r.is_match(s),
            WordM::Fuzzy(w, d) => w == s || damerau(w, s) <= *d,
        }
    }
}

enum M {
    /// Urutan kata (kata tunggal, ligatur, atau frasa) dengan slop.
    Seq(Vec<WordM>, u32),
    Near(WordM, WordM, u32, bool),
    Any(Vec<M>),
}

pub struct Highlighter {
    matcher: M,
    mode: crate::analyzer::Analysis,
}

fn to_word_m(p: Pat) -> WordM {
    match p {
        Pat::Lit(s) => WordM::Eq(s),
        Pat::Regex(r) => regex::Regex::new(&format!("^(?:{r})$")).map(WordM::Re).unwrap_or(WordM::Eq(String::new())),
    }
}

impl Highlighter {
    pub fn new(node: &Node, opts: &SearchOptions, fields: &Fields) -> Self {
        let b = Builder { fields, opts, rev: None, searcher: None };
        Self { matcher: compile(node, &b, opts), mode: b.analysis() }
    }

    /// Rentang byte kecocokan (terurut, digabung) dan jumlah kemunculan.
    pub fn find(&self, text: &str) -> (Vec<(usize, usize)>, usize) {
        let toks = analyze(text, self.mode);
        let mut spans = Vec::new();
        let count = run(&self.matcher, &toks, &mut spans);
        spans.sort_unstable();
        let mut merged: Vec<(usize, usize)> = Vec::with_capacity(spans.len());
        for (s, e) in spans {
            match merged.last_mut() {
                Some(last) if s <= last.1 => last.1 = last.1.max(e),
                _ => merged.push((s, e)),
            }
        }
        (merged, count)
    }

    /// Seluruh teks dipecah menjadi fragmen (untuk tampilan pembaca).
    pub fn full(&self, text: &str) -> (Vec<Fragment>, usize) {
        let (spans, count) = self.find(text);
        (fragments(text, 0, text.len(), &spans), count)
    }

    /// Cuplikan sekitar kluster kecocokan terpadat.
    pub fn snippet(&self, text: &str, context_words: usize) -> Option<(Snippet, usize)> {
        let (spans, count) = self.find(text);
        if spans.is_empty() {
            return None;
        }
        Some((snippet_around(text, &spans, context_words), count))
    }
}

fn compile(n: &Node, b: &Builder<'_>, opts: &SearchOptions) -> M {
    let fuzzy_ok = matches!(opts.mode, MatchMode::Normalized | MatchMode::Exact);
    let term = |t: &TermSpec| -> M {
        let pats = b.word_patterns(&t.text, &t.wildcard);
        let fuzzy = (t.fuzzy || opts.fuzzy) && t.wildcard == Wildcard::None && fuzzy_ok && pats.len() == 1;
        let words: Vec<WordM> = pats
            .into_iter()
            .map(|p| match (&p, fuzzy) {
                (Pat::Lit(s), true) if s.chars().count() >= 3 => {
                    let d = if s.chars().count() <= 5 { 1 } else { 2 };
                    WordM::Fuzzy(s.clone(), d)
                }
                _ => to_word_m(p),
            })
            .collect();
        M::Seq(words, 0)
    };
    match n {
        Node::Term(t) => term(t),
        Node::Phrase { words, slop } => {
            let ws = words.iter().flat_map(|w| b.word_patterns(w, &Wildcard::None)).map(to_word_m).collect();
            M::Seq(ws, *slop)
        }
        Node::Near { left, right, distance, ordered } => {
            let l = b.word_patterns(&left.text, &Wildcard::None).into_iter().next().map(to_word_m);
            let r = b.word_patterns(&right.text, &Wildcard::None).into_iter().next().map(to_word_m);
            match (l, r) {
                (Some(l), Some(r)) => M::Near(l, r, *distance, *ordered),
                _ => M::Any(vec![]),
            }
        }
        Node::And(v) | Node::Or(v) => M::Any(v.iter().filter(|x| !matches!(x, Node::Not(_))).map(|x| compile(x, b, opts)).collect()),
        Node::Not(_) => M::Any(vec![]),
    }
}

fn run(m: &M, toks: &[AnalyzedToken], spans: &mut Vec<(usize, usize)>) -> usize {
    match m {
        M::Any(v) => v.iter().map(|x| run(x, toks, spans)).sum(),
        M::Seq(words, slop) => {
            if words.is_empty() {
                return 0;
            }
            let mut count = 0;
            let mut i = 0;
            while i < toks.len() {
                if words[0].is_match(&toks[i].term) {
                    let mut path = vec![i];
                    let mut ok = true;
                    for w in &words[1..] {
                        let prev = *path.last().unwrap();
                        let limit = (prev + 2 + *slop as usize).min(toks.len());
                        match (prev + 1..limit).find(|&j| w.is_match(&toks[j].term)) {
                            Some(j) => path.push(j),
                            None => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok {
                        count += 1;
                        for j in &path {
                            spans.push((toks[*j].start, toks[*j].end));
                        }
                        i = *path.last().unwrap() + 1;
                        continue;
                    }
                }
                i += 1;
            }
            count
        }
        M::Near(a, b, d, ordered) => {
            let a_pos: Vec<usize> = (0..toks.len()).filter(|&i| a.is_match(&toks[i].term)).collect();
            let b_pos: Vec<usize> = (0..toks.len()).filter(|&i| b.is_match(&toks[i].term)).collect();
            let mut count = 0;
            for &i in &a_pos {
                for &j in &b_pos {
                    let gap_ok = if j > i {
                        j - i - 1 <= *d as usize
                    } else if !*ordered && i > j {
                        i - j - 1 <= *d as usize
                    } else {
                        false
                    };
                    if gap_ok {
                        count += 1;
                        spans.push((toks[i].start, toks[i].end));
                        spans.push((toks[j].start, toks[j].end));
                    }
                }
            }
            count
        }
    }
}

fn fragments(text: &str, from: usize, to: usize, spans: &[(usize, usize)]) -> Vec<Fragment> {
    let mut out = Vec::new();
    let mut cur = from;
    for &(s, e) in spans {
        if e <= from || s >= to {
            continue;
        }
        let s = s.max(from);
        let e = e.min(to);
        if s > cur {
            out.push(Fragment { text: text[cur..s].to_owned(), hl: false });
        }
        out.push(Fragment { text: text[s..e].to_owned(), hl: true });
        cur = e;
    }
    if cur < to {
        out.push(Fragment { text: text[cur..to].to_owned(), hl: false });
    }
    out
}

fn snippet_around(text: &str, spans: &[(usize, usize)], context_words: usize) -> Snippet {
    let words = maktab_text::tokenize(text);
    // Pilih jendela berisi kecocokan terbanyak (jendela 2×konteks kata).
    let word_idx = |byte: usize| words.partition_point(|w| w.end <= byte);
    let idxs: Vec<usize> = spans.iter().map(|s| word_idx(s.0)).collect();
    let win = context_words * 2;
    let (mut best_i, mut best_n) = (0, 0);
    let mut j = 0;
    for i in 0..idxs.len() {
        while j < idxs.len() && idxs[j] <= idxs[i] + win {
            j += 1;
        }
        if j - i > best_n {
            best_n = j - i;
            best_i = i;
        }
    }
    let first = idxs[best_i];
    let last = idxs[best_i + best_n - 1];
    let pad = win.saturating_sub(last - first) / 2;
    let w0 = first.saturating_sub(pad.max(4));
    let w1 = (last + pad.max(4)).min(words.len().saturating_sub(1));
    let from = if w0 == 0 { 0 } else { words[w0].start };
    let to = if w1 + 1 >= words.len() { text.len() } else { words[w1].end };
    Snippet {
        fragments: fragments(text, from, to, spans),
        truncated_start: from > 0,
        truncated_end: to < text.len(),
    }
}

/// Jarak Damerau-Levenshtein (transposisi berdekatan) pada code point.
pub fn damerau(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (n, m) = (a.len(), b.len());
    if n.abs_diff(m) > 2 {
        return n.abs_diff(m);
    }
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=m {
        d[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[n][m]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::LetterFolds;
    use crate::query::parse;
    use crate::schema::build_schema;

    fn hl(q: &str, opts: &SearchOptions, text: &str) -> (Vec<String>, usize) {
        let (_, f) = build_schema();
        let h = Highlighter::new(&parse(q).unwrap(), opts, &f);
        let (spans, n) = h.find(text);
        (spans.iter().map(|(s, e)| text[*s..*e].to_owned()).collect(), n)
    }

    const T: &str = "قَالَ الإِمَامُ النَّوَوِيُّ: تُسْتَحَبُّ صَلَاةُ الحَاجَةِ، وَأَمَّا الصَّلَاةُ المَكْتُوبَةُ فَوَاجِبَةٌ.";

    #[test]
    fn normalized_highlights_original_with_harakat() {
        let (s, n) = hl("الصلاة", &SearchOptions::default(), T);
        assert_eq!(s, vec!["الصَّلَاةُ"]);
        assert_eq!(n, 1);
    }

    #[test]
    fn phrase_highlights_only_sequence() {
        let (s, _) = hl("\"صلاة الحاجة\"", &SearchOptions::default(), T);
        assert_eq!(s, vec!["صَلَاةُ", "الحَاجَةِ"]);
        let (s, _) = hl("\"الحاجة صلاة\"", &SearchOptions::default(), T);
        assert!(s.is_empty());
    }

    #[test]
    fn exact_mode_requires_harakat() {
        let o = SearchOptions { mode: MatchMode::Exact, ..Default::default() };
        assert!(hl("الصلاة", &o, T).0.is_empty());
        assert_eq!(hl("الصَّلَاةُ", &o, T).0, vec!["الصَّلَاةُ"]);
    }

    #[test]
    fn folds_and_clitics() {
        let text = "قال الامام والصلاة واجبة";
        let o = SearchOptions { folds: LetterFolds { alif: true, ..Default::default() }, ..Default::default() };
        assert_eq!(hl("الإمام", &o, text).0, vec!["الامام"]);
        assert!(hl("الإمام", &SearchOptions::default(), text).0.is_empty());
        let o = SearchOptions { attached_clitics: true, ..Default::default() };
        assert_eq!(hl("الصلاة", &o, text).0, vec!["والصلاة"]);
    }

    #[test]
    fn near_ordered_and_unordered() {
        let text = "النية شرط في صحة الصلاة عند الجمهور";
        assert_eq!(hl("الصلاة NEAR/3 النية", &SearchOptions::default(), text).1, 1);
        assert_eq!(hl("الصلاة ONEAR/3 النية", &SearchOptions::default(), text).1, 0);
        assert_eq!(hl("النية ONEAR/3 الصلاة", &SearchOptions::default(), text).1, 1);
        assert_eq!(hl("النية NEAR/2 الصلاة", &SearchOptions::default(), text).1, 0);
    }

    #[test]
    fn snippet_does_not_break_words() {
        let (_, f) = build_schema();
        let h = Highlighter::new(&parse("الحاجة").unwrap(), &SearchOptions::default(), &f);
        let (sn, _) = h.snippet(T, 3).unwrap();
        let joined: String = sn.fragments.iter().map(|x| x.text.as_str()).collect();
        assert!(T.contains(&joined));
        assert!(sn.fragments.iter().any(|x| x.hl && x.text == "الحَاجَةِ"));
    }

    #[test]
    fn damerau_distance() {
        assert_eq!(damerau("الصلاة", "الصلات"), 1);
        assert_eq!(damerau("abcd", "abdc"), 1);
    }
}
