//! Parser bahasa query MAKTAB.
//!
//! Tata bahasa (lihat docs/SEARCH_ENGINE.md):
//! ```text
//! expr    := or
//! or      := and (("OR" | "|") and)*
//! and     := unary (("AND" | "&")? unary)*        -- AND implisit
//! unary   := ("NOT" | "-") unary | primary
//! primary := "(" expr ")" | phrase | near | term
//! phrase  := '"' kata+ '"' ("~" angka)?
//! near    := term ("NEAR/" n | "ONEAR/" n) term
//! term    := kata dengan opsional '*' di awal/akhir dan '~' (fuzzy)
//! ```
//! Parser menolak query yang terlalu kompleks untuk melindungi server.

use serde::Serialize;
use std::fmt;

pub const MAX_QUERY_CHARS: usize = 512;
pub const MAX_TERMS: usize = 32;
pub const MAX_DEPTH: usize = 8;
pub const MAX_NEAR: u32 = 20;
pub const MAX_PHRASE_SLOP: u32 = 20;
pub const MIN_WILDCARD_CHARS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Wildcard {
    None,
    /// `علم*`
    Prefix,
    /// `*التعليم`
    Suffix,
    /// `*فقه*`
    Infix,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TermSpec {
    pub text: String,
    pub wildcard: Wildcard,
    pub fuzzy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Node {
    Term(TermSpec),
    Phrase { words: Vec<String>, slop: u32 },
    Near { left: TermSpec, right: TermSpec, distance: u32, ordered: bool },
    And(Vec<Node>),
    Or(Vec<Node>),
    Not(Box<Node>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ParseError {
    pub message: String,
    /// Posisi karakter (code point) tempat kesalahan ditemukan.
    pub position: usize,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (posisi {})", self.message, self.position)
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Phrase(Vec<String>, u32),
    LParen,
    RParen,
    And,
    Or,
    Not,
    Minus,
    Near(u32, bool),
}

fn err(msg: impl Into<String>, pos: usize) -> ParseError {
    ParseError { message: msg.into(), position: pos }
}

fn is_word_char(c: char) -> bool {
    maktab_text::tokenize::is_word_char(c) || c == '*' || c == '~'
}

fn lex(input: &str) -> Result<Vec<(Tok, usize)>, ParseError> {
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || c == '،' || c == ',' || c == '؛' || c == ';' {
            i += 1;
            continue;
        }
        let start = i;
        match c {
            '(' => {
                out.push((Tok::LParen, start));
                i += 1;
            }
            ')' => {
                out.push((Tok::RParen, start));
                i += 1;
            }
            '"' | '“' | '”' | '«' | '»' => {
                i += 1;
                let begin = i;
                while i < chars.len() && !matches!(chars[i], '"' | '“' | '”' | '«' | '»') {
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(err("Tanda kutip tidak ditutup", start));
                }
                let inner: String = chars[begin..i].iter().collect();
                i += 1;
                let mut slop = 0;
                if i < chars.len() && chars[i] == '~' {
                    i += 1;
                    let ds = i;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                    let n: String = chars[ds..i].iter().collect();
                    slop = n.parse().map_err(|_| err("Angka setelah ~ tidak valid", ds))?;
                    if slop > MAX_PHRASE_SLOP {
                        return Err(err(format!("Jarak frasa maksimal {MAX_PHRASE_SLOP}"), ds));
                    }
                }
                let words: Vec<String> = maktab_text::tokenize(&inner)
                    .iter()
                    .map(|t| inner[t.start..t.end].to_owned())
                    .collect();
                if words.is_empty() {
                    return Err(err("Frasa kosong", start));
                }
                out.push((Tok::Phrase(words, slop), start));
            }
            '-' | '!'
                if i + 1 < chars.len()
                    && !chars[i + 1].is_whitespace()
                    && (i == 0 || chars[i - 1].is_whitespace() || chars[i - 1] == '(') =>
            {
                out.push((Tok::Minus, start));
                i += 1;
            }
            '|' => {
                out.push((Tok::Or, start));
                i += if chars.get(i + 1) == Some(&'|') { 2 } else { 1 };
            }
            '&' => {
                out.push((Tok::And, start));
                i += if chars.get(i + 1) == Some(&'&') { 2 } else { 1 };
            }
            '+' => {
                i += 1; // "+kata" = wajib; sama dengan AND implisit
            }
            _ if is_word_char(c) => {
                while i < chars.len() && (is_word_char(chars[i]) || chars[i] == '/') {
                    i += 1;
                }
                let w: String = chars[start..i].iter().collect();
                let upper = w.to_uppercase();
                let tok = match upper.as_str() {
                    "AND" | "DAN" => Tok::And,
                    "OR" | "ATAU" => Tok::Or,
                    "NOT" | "TANPA" => Tok::Not,
                    _ if upper.starts_with("NEAR/") || upper.starts_with("ONEAR/") => {
                        let ordered = upper.starts_with('O');
                        let n = &upper[if ordered { 6 } else { 5 }..];
                        let d: u32 = n.parse().map_err(|_| err("Jarak NEAR harus berupa angka, mis. NEAR/5", start))?;
                        if d > MAX_NEAR {
                            return Err(err(format!("Jarak NEAR maksimal {MAX_NEAR}"), start));
                        }
                        Tok::Near(d, ordered)
                    }
                    "NEAR" | "ONEAR" => Tok::Near(5, upper == "ONEAR"),
                    _ => {
                        if w.contains('/') {
                            return Err(err("Karakter '/' hanya untuk operator NEAR/n", start));
                        }
                        Tok::Word(w)
                    }
                };
                out.push((tok, start));
            }
            _ => {
                // tanda baca lain diabaikan (mis. titik, titik dua)
                i += 1;
            }
        }
    }
    Ok(out)
}

fn term_spec(raw: &str, pos: usize) -> Result<TermSpec, ParseError> {
    let mut s = raw;
    let mut fuzzy = false;
    if let Some(r) = s.strip_suffix('~') {
        fuzzy = true;
        s = r;
    }
    let lead = s.starts_with('*');
    let trail = s.ends_with('*') && s.len() > 1;
    let core = s.trim_matches('*');
    if core.contains('*') || core.contains('~') {
        return Err(err("Wildcard hanya boleh di awal atau akhir kata", pos));
    }
    if core.is_empty() {
        return Err(err("Kata kosong", pos));
    }
    let wildcard = match (lead, trail) {
        (false, false) => Wildcard::None,
        (false, true) => Wildcard::Prefix,
        (true, false) => Wildcard::Suffix,
        (true, true) => Wildcard::Infix,
    };
    if wildcard != Wildcard::None {
        let n = maktab_text::normalize_token(core, &maktab_text::NormalizeOptions::standard()).chars().count();
        let min = if wildcard == Wildcard::Infix { MIN_WILDCARD_CHARS + 1 } else { MIN_WILDCARD_CHARS };
        if n < min {
            return Err(err(format!("Wildcard membutuhkan minimal {min} huruf"), pos));
        }
        if fuzzy {
            return Err(err("Wildcard dan fuzzy (~) tidak dapat digabung", pos));
        }
    }
    Ok(TermSpec { text: core.to_owned(), wildcard, fuzzy })
}

struct Parser {
    toks: Vec<(Tok, usize)>,
    i: usize,
    end: usize,
    terms: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i).map(|t| &t.0)
    }
    fn pos(&self) -> usize {
        self.toks.get(self.i).map(|t| t.1).unwrap_or(self.end)
    }
    fn count_term(&mut self, n: usize) -> Result<(), ParseError> {
        self.terms += n;
        if self.terms > MAX_TERMS {
            return Err(err(format!("Query terlalu panjang (maksimal {MAX_TERMS} kata)"), self.pos()));
        }
        Ok(())
    }

    fn or(&mut self, depth: usize) -> Result<Node, ParseError> {
        if depth > MAX_DEPTH {
            return Err(err("Tanda kurung terlalu dalam", self.pos()));
        }
        let mut items = vec![self.and(depth)?];
        while self.peek() == Some(&Tok::Or) {
            self.i += 1;
            items.push(self.and(depth)?);
        }
        Ok(if items.len() == 1 { items.pop().unwrap() } else { Node::Or(items) })
    }

    fn and(&mut self, depth: usize) -> Result<Node, ParseError> {
        let mut items = vec![self.unary(depth)?];
        loop {
            match self.peek() {
                Some(Tok::And) => {
                    self.i += 1;
                    items.push(self.unary(depth)?);
                }
                Some(Tok::Word(_) | Tok::Phrase(..) | Tok::LParen | Tok::Not | Tok::Minus) => {
                    items.push(self.unary(depth)?);
                }
                _ => break,
            }
        }
        Ok(if items.len() == 1 { items.pop().unwrap() } else { Node::And(items) })
    }

    fn unary(&mut self, depth: usize) -> Result<Node, ParseError> {
        match self.peek() {
            Some(Tok::Not | Tok::Minus) => {
                self.i += 1;
                Ok(Node::Not(Box::new(self.unary(depth)?)))
            }
            _ => self.primary(depth),
        }
    }

    fn primary(&mut self, depth: usize) -> Result<Node, ParseError> {
        let pos = self.pos();
        match self.toks.get(self.i).cloned() {
            Some((Tok::LParen, _)) => {
                self.i += 1;
                let n = self.or(depth + 1)?;
                if self.peek() != Some(&Tok::RParen) {
                    return Err(err("Tanda kurung tidak ditutup", pos));
                }
                self.i += 1;
                Ok(n)
            }
            Some((Tok::Phrase(words, slop), _)) => {
                self.i += 1;
                self.count_term(words.len())?;
                if words.len() == 1 {
                    return Ok(Node::Term(TermSpec { text: words[0].clone(), wildcard: Wildcard::None, fuzzy: false }));
                }
                Ok(Node::Phrase { words, slop })
            }
            Some((Tok::Word(w), _)) => {
                self.i += 1;
                self.count_term(1)?;
                let left = term_spec(&w, pos)?;
                if let Some(Tok::Near(d, ordered)) = self.peek().cloned() {
                    self.i += 1;
                    let rpos = self.pos();
                    let Some((Tok::Word(r), _)) = self.toks.get(self.i).cloned() else {
                        return Err(err("NEAR harus diikuti sebuah kata", rpos));
                    };
                    self.i += 1;
                    self.count_term(1)?;
                    let right = term_spec(&r, rpos)?;
                    if left.wildcard != Wildcard::None || right.wildcard != Wildcard::None || left.fuzzy || right.fuzzy {
                        return Err(err("NEAR hanya mendukung kata biasa", pos));
                    }
                    return Ok(Node::Near { left, right, distance: d, ordered });
                }
                Ok(Node::Term(left))
            }
            Some((Tok::RParen, p)) => Err(err("Tanda kurung tutup tanpa pasangan", p)),
            Some((Tok::Near(..), p)) => Err(err("NEAR harus berada di antara dua kata", p)),
            Some((Tok::And | Tok::Or, p)) => Err(err("Operator tanpa operand", p)),
            Some((_, p)) => Err(err("Sintaks tidak valid", p)),
            None => Err(err("Query berakhir secara tak terduga", pos)),
        }
    }
}

/// Parse query pengguna menjadi AST.
pub fn parse(input: &str) -> Result<Node, ParseError> {
    let len = input.chars().count();
    if len > MAX_QUERY_CHARS {
        return Err(err(format!("Query terlalu panjang (maksimal {MAX_QUERY_CHARS} karakter)"), MAX_QUERY_CHARS));
    }
    let toks = lex(input)?;
    if toks.is_empty() {
        return Err(err("Query kosong", 0));
    }
    let mut p = Parser { toks, i: 0, end: len, terms: 0 };
    let node = p.or(0)?;
    if p.i < p.toks.len() {
        return Err(err("Token tak terduga", p.pos()));
    }
    if !has_positive(&node) {
        return Err(err("Query harus memuat minimal satu kata yang dicari (bukan hanya NOT)", 0));
    }
    Ok(node)
}

/// Apakah node memiliki klausa positif (bukan hanya negasi)?
pub fn has_positive(n: &Node) -> bool {
    match n {
        Node::Not(_) => false,
        Node::And(v) => v.iter().any(has_positive),
        Node::Or(v) => v.iter().all(has_positive),
        _ => true,
    }
}

/// Representasi kanonik untuk pratinjau query dan kunci cache.
pub fn to_canonical(n: &Node) -> String {
    fn t(s: &TermSpec) -> String {
        let core = match s.wildcard {
            Wildcard::None => s.text.clone(),
            Wildcard::Prefix => format!("{}*", s.text),
            Wildcard::Suffix => format!("*{}", s.text),
            Wildcard::Infix => format!("*{}*", s.text),
        };
        if s.fuzzy { format!("{core}~") } else { core }
    }
    match n {
        Node::Term(s) => t(s),
        Node::Phrase { words, slop } => {
            if *slop > 0 { format!("\"{}\"~{slop}", words.join(" ")) } else { format!("\"{}\"", words.join(" ")) }
        }
        Node::Near { left, right, distance, ordered } => {
            format!("{} {}NEAR/{distance} {}", t(left), if *ordered { "O" } else { "" }, t(right))
        }
        Node::And(v) => v.iter().map(|x| wrap(x)).collect::<Vec<_>>().join(" AND "),
        Node::Or(v) => v.iter().map(|x| wrap(x)).collect::<Vec<_>>().join(" OR "),
        Node::Not(x) => format!("NOT {}", wrap(x)),
    }
}

fn wrap(n: &Node) -> String {
    match n {
        Node::And(_) | Node::Or(_) => format!("({})", to_canonical(n)),
        _ => to_canonical(n),
    }
}

/// Kumpulkan semua term positif (untuk saran "did you mean" dan statistik).
pub fn positive_terms(n: &Node, out: &mut Vec<TermSpec>) {
    match n {
        Node::Term(t) => out.push(t.clone()),
        Node::Phrase { words, .. } => {
            out.extend(words.iter().map(|w| TermSpec { text: w.clone(), wildcard: Wildcard::None, fuzzy: false }))
        }
        Node::Near { left, right, .. } => {
            out.push(left.clone());
            out.push(right.clone());
        }
        Node::And(v) | Node::Or(v) => v.iter().for_each(|x| positive_terms(x, out)),
        Node::Not(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(q: &str) -> String {
        to_canonical(&parse(q).unwrap())
    }

    #[test]
    fn simple_and_implicit() {
        assert_eq!(c("pendidikan Islam"), "pendidikan AND Islam");
        assert_eq!(c("بيع العينة"), "بيع AND العينة");
    }

    #[test]
    fn boolean_ops() {
        assert_eq!(c("الصلاة AND النية"), "الصلاة AND النية");
        assert_eq!(c("البيع OR التجارة"), "البيع OR التجارة");
        assert_eq!(c("الصلاة NOT الجمعة"), "الصلاة AND NOT الجمعة");
        assert_eq!(c("(الطهارة OR الوضوء) AND الماء"), "(الطهارة OR الوضوء) AND الماء");
        assert_eq!(c("zakat -fitrah"), "zakat AND NOT fitrah");
    }

    #[test]
    fn phrases() {
        assert_eq!(c("\"تداخل النيات\""), "\"تداخل النيات\"");
        assert_eq!(c("«صلاة الحاجة»"), "\"صلاة الحاجة\"");
        assert_eq!(c("\"pendidikan Islam multikultural\"~2"), "\"pendidikan Islam multikultural\"~2");
    }

    #[test]
    fn near_and_wildcards() {
        assert_eq!(c("الصلاة NEAR/5 النية"), "الصلاة NEAR/5 النية");
        assert_eq!(c("الصلاة ONEAR/3 النية"), "الصلاة ONEAR/3 النية");
        assert_eq!(c("علم*"), "علم*");
        assert_eq!(c("*التعليم"), "*التعليم");
        assert_eq!(c("*فقه*"), "*فقه*");
        assert_eq!(c("zakah~"), "zakah~");
    }

    #[test]
    fn errors() {
        assert!(parse("").is_err());
        assert!(parse("(الصلاة").is_err());
        assert!(parse("\"الصلاة").is_err());
        assert!(parse("NOT الصلاة").is_err());
        assert!(parse("ع*").is_err());
        assert!(parse("AND").is_err());
        assert!(parse("الصلاة NEAR/99 النية").is_err());
        assert!(parse("a*b").is_err());
        let long = "كلمة ".repeat(40);
        assert!(parse(&long).is_err());
        let deep = format!("{}x{}", "(".repeat(12), ")".repeat(12));
        assert!(parse(&deep).is_err());
    }
}
