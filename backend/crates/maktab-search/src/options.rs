//! Opsi pencarian yang dapat dipilih pengguna.

use crate::schema::Layer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
#[serde(rename_all = "snake_case")]
pub enum MatchMode {
    /// Persis sesuai teks asli (peka harakat dan bentuk huruf).
    Exact,
    /// Abaikan harakat & tatwil; penyatuan huruf sesuai `folds`.
    #[default]
    Normalized,
    /// Bentuk dasar (light stemming).
    Stem,
    /// Akar kata (eksperimental).
    Root,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
#[serde(default)]
pub struct LetterFolds {
    pub alif: bool,
    pub alif_maqsura: bool,
    pub waw_hamza: bool,
    pub ya_hamza: bool,
    pub ta_marbuta: bool,
}

impl LetterFolds {
    pub fn any(&self) -> bool {
        self.alif || self.alif_maqsura || self.waw_hamza || self.ya_hamza || self.ta_marbuta
    }
    pub fn all() -> Self {
        Self { alif: true, alif_maqsura: true, waw_hamza: true, ya_hamza: true, ta_marbuta: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(default)]
pub struct SearchOptions {
    pub mode: MatchMode,
    pub folds: LetterFolds,
    /// Mode exact: abaikan tatwil walaupun harakat diperhatikan.
    pub ignore_tatweel: bool,
    /// Cocokkan kata yang tersambung dengan و ف ب ك ل (mis. والصلاة, بالصلاة).
    pub attached_clitics: bool,
    /// Cocokkan seluruh kata. Jika `false`, setiap kata dicari sebagai bagian kata.
    pub whole_word: bool,
    /// Toleransi salah ketik untuk setiap kata (hasil ditandai sebagai fuzzy).
    pub fuzzy: bool,
    pub in_body: bool,
    pub in_footnotes: bool,
    pub in_headings: bool,
    /// Izinkan frasa/NEAR yang melintasi batas halaman.
    pub cross_page: bool,
    /// Kosong = semua lapisan.
    pub layers: Vec<Layer>,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            mode: MatchMode::Normalized,
            folds: LetterFolds::default(),
            ignore_tatweel: true,
            attached_clitics: false,
            whole_word: true,
            fuzzy: false,
            in_body: true,
            in_footnotes: true,
            in_headings: false,
            cross_page: false,
            layers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
pub struct U64Range {
    pub min: Option<u64>,
    pub max: Option<u64>,
}

impl U64Range {
    pub fn is_empty(&self) -> bool {
        self.min.is_none() && self.max.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
#[serde(default)]
pub struct Filters {
    pub book_ids: Vec<u64>,
    pub edition_ids: Vec<u64>,
    pub volume_ids: Vec<u64>,
    pub chapter_ids: Vec<u64>,
    pub author_ids: Vec<u64>,
    pub category_ids: Vec<u64>,
    pub collection_ids: Vec<u64>,
    pub language_ids: Vec<u64>,
    pub madhhab_ids: Vec<u64>,
    pub publisher_ids: Vec<u64>,
    pub muhaqqiq_ids: Vec<u64>,
    pub century_h: Vec<u64>,
    pub verified: Vec<u64>,
    pub death_h: U64Range,
    pub pub_year: U64Range,
    pub page_seq: U64Range,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
#[serde(rename_all = "snake_case")]
pub enum SortBy {
    #[default]
    Relevance,
    Title,
    Author,
    DeathYear,
    PubYear,
    /// Urutan dalam buku: jilid lalu halaman.
    Position,
    Newest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    #[default]
    Asc,
    Desc,
}
