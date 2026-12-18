//! Model antara hasil parsing berkas import.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ParsedFootnote {
    pub marker: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ParsedHeading {
    pub level: u8,
    pub title: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ParsedLayer {
    /// "matn" | "sharh" | "hashiya"
    pub layer: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ParsedPage {
    /// Label halaman asli ("12", "١٢", "ح"); `None` = halaman tanpa nomor.
    pub label: Option<String>,
    pub pdf_page: Option<i32>,
    pub text: String,
    pub footnotes: Vec<ParsedFootnote>,
    /// Judul bab yang dimulai pada halaman ini, berurutan.
    pub headings: Vec<ParsedHeading>,
    pub layers: Vec<ParsedLayer>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ParsedVolume {
    pub number: i32,
    pub label: Option<String>,
    pub pages: Vec<ParsedPage>,
}

/// Metadata yang dapat berasal dari berkas (JSON/JSONL/EPUB) atau formulir.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportMeta {
    pub title: Option<String>,
    pub alt_titles: Vec<String>,
    pub short_title: Option<String>,
    pub transliteration: Option<String>,
    pub popular_name: Option<String>,
    pub authors: Vec<String>,
    pub author_death_h: Option<i32>,
    pub language: Option<String>,
    pub category: Option<String>,
    pub madhhab: Option<String>,
    pub field: Option<String>,
    pub description: Option<String>,
    pub edition_label: Option<String>,
    pub publisher: Option<String>,
    pub place: Option<String>,
    pub year_h: Option<i32>,
    pub year_ce: Option<i32>,
    pub printing: Option<String>,
    pub muhaqqiq: Vec<String>,
    pub translators: Vec<String>,
    pub editors: Vec<String>,
    pub rights: Option<String>,
    pub digital_source: Option<String>,
    /// draft | published
    pub status: Option<String>,
    pub access_level: Option<i16>,
    /// Bila diisi, edisi baru ditambahkan ke buku yang sudah ada.
    pub existing_book_id: Option<i64>,
    pub verification: Option<String>,
}

impl ImportMeta {
    /// Isi kolom kosong dari `other` (metadata formulir mengalahkan berkas).
    pub fn fill_from(&mut self, other: &ImportMeta) {
        macro_rules! opt {
            ($($f:ident),*) => { $( if other.$f.is_some() { self.$f = other.$f.clone(); } )* };
        }
        macro_rules! vec_ {
            ($($f:ident),*) => { $( if !other.$f.is_empty() { self.$f = other.$f.clone(); } )* };
        }
        opt!(title, short_title, transliteration, popular_name, author_death_h, language, category, madhhab, field,
             description, edition_label, publisher, place, year_h, year_ce, printing, rights, digital_source, status,
             access_level, existing_book_id, verification);
        vec_!(alt_titles, authors, muhaqqiq, translators, editors);
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ParsedBook {
    pub meta: ImportMeta,
    pub volumes: Vec<ParsedVolume>,
    pub warnings: Vec<String>,
}

impl ParsedBook {
    pub fn page_count(&self) -> usize {
        self.volumes.iter().map(|v| v.pages.len()).sum()
    }
    pub fn footnote_count(&self) -> usize {
        self.volumes.iter().flat_map(|v| &v.pages).map(|p| p.footnotes.len()).sum()
    }
    pub fn heading_count(&self) -> usize {
        self.volumes.iter().flat_map(|v| &v.pages).map(|p| p.headings.len()).sum()
    }
    pub fn char_count(&self) -> usize {
        self.volumes.iter().flat_map(|v| &v.pages).map(|p| p.text.chars().count()).sum()
    }
    pub fn has_layers(&self) -> bool {
        self.volumes.iter().flat_map(|v| &v.pages).any(|p| !p.layers.is_empty())
    }
}

/// Opsi parsing yang dapat diatur di wizard.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ParseOptions {
    /// Jumlah kata per halaman digital bila berkas tidak memiliki penanda halaman.
    pub auto_page_words: usize,
    /// Format dipaksa (abaikan deteksi otomatis).
    pub format: Option<String>,
    /// Pemetaan SQLite.
    pub sqlite: Option<SqliteMapping>,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self { auto_page_words: 350, format: None, sqlite: None }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SqliteMapping {
    pub table: String,
    pub text_column: String,
    pub volume_column: Option<String>,
    pub page_column: Option<String>,
    pub footnote_column: Option<String>,
    pub heading_column: Option<String>,
    pub order_by: Option<String>,
}
