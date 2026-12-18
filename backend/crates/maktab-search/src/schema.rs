//! Skema indeks. Unit indeks = segmen teks (halaman × lapisan teks).
//!
//! Teks asli disimpan (terkompresi) di document store Tantivy hanya sebagai
//! salinan untuk pembuatan cuplikan cepat; sumber kebenaran tetap PostgreSQL
//! dan indeks dapat dibangun ulang sepenuhnya dari database.

use crate::analyzer::Analysis;
use tantivy::schema::{
    FAST, Field, IndexRecordOption, NumericOptions, STORED, STRING, Schema, TextFieldIndexing, TextOptions,
};

/// Versi format skema. Naikkan bila skema/analyzer berubah sehingga indeks
/// lama tidak lagi kompatibel (memicu pembangunan ulang terkelola).
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug)]
pub struct Fields {
    pub seg_id: Field,
    pub page_id: Field,
    pub edition_id: Field,
    pub book_id: Field,
    pub volume_id: Field,
    pub volume_no: Field,
    pub page_seq: Field,
    pub chapter_ids: Field,
    pub author_ids: Field,
    pub category_ids: Field,
    pub collection_ids: Field,
    pub language_id: Field,
    pub madhhab_id: Field,
    pub publisher_id: Field,
    pub muhaqqiq_ids: Field,
    pub death_h: Field,
    pub century_h: Field,
    pub pub_year: Field,
    pub verified: Field,
    pub access: Field,
    pub layer: Field,
    pub added_at: Field,
    pub title_sort: Field,
    pub author_sort: Field,

    pub body_exact: Field,
    pub body_norm: Field,
    pub body_rev: Field,
    pub body_stem: Field,
    pub body_root: Field,
    pub foot_exact: Field,
    pub foot_norm: Field,
    pub head_norm: Field,
    pub title_norm: Field,
    pub bridge_norm: Field,

    pub body: Field,
    pub foot: Field,

    /// Profil ramping: hanya field ternormalisasi yang diisi (tanpa field
    /// eksak/akhiran/stem/akar dan tanpa salinan teks). Dipakai untuk koleksi
    /// sangat besar yang teksnya dibaca langsung dari sumber.
    pub lean: bool,
    /// Profil ramping yang diperluas: ikut mengisi field harakat persis,
    /// bentuk dasar (stem), dan akar kata (tetap tanpa salinan teks).
    pub extended: bool,
}

fn text(mode: Analysis, positions: bool) -> TextOptions {
    let opt = if positions { IndexRecordOption::WithFreqsAndPositions } else { IndexRecordOption::WithFreqs };
    TextOptions::default()
        .set_indexing_options(TextFieldIndexing::default().set_tokenizer(mode.tokenizer_name()).set_index_option(opt))
}

pub fn build_schema() -> (Schema, Fields) {
    let mut b = Schema::builder();
    let id = || NumericOptions::default().set_indexed().set_fast().set_stored();
    let filt = || NumericOptions::default().set_indexed().set_fast();
    let f = Fields {
        seg_id: b.add_u64_field("seg_id", id()),
        page_id: b.add_u64_field("page_id", id()),
        edition_id: b.add_u64_field("edition_id", id()),
        book_id: b.add_u64_field("book_id", id()),
        volume_id: b.add_u64_field("volume_id", filt()),
        volume_no: b.add_u64_field("volume_no", NumericOptions::default().set_fast().set_stored()),
        page_seq: b.add_u64_field("page_seq", NumericOptions::default().set_fast().set_stored()),
        chapter_ids: b.add_u64_field("chapter_ids", filt()),
        author_ids: b.add_u64_field("author_ids", filt()),
        category_ids: b.add_u64_field("category_ids", filt()),
        collection_ids: b.add_u64_field("collection_ids", filt()),
        language_id: b.add_u64_field("language_id", filt()),
        madhhab_id: b.add_u64_field("madhhab_id", filt()),
        publisher_id: b.add_u64_field("publisher_id", filt()),
        muhaqqiq_ids: b.add_u64_field("muhaqqiq_ids", filt()),
        death_h: b.add_u64_field("death_h", filt()),
        century_h: b.add_u64_field("century_h", filt()),
        pub_year: b.add_u64_field("pub_year", filt()),
        verified: b.add_u64_field("verified", filt()),
        access: b.add_u64_field("access", filt()),
        layer: b.add_u64_field("layer", filt().set_stored()),
        added_at: b.add_u64_field("added_at", NumericOptions::default().set_fast()),
        title_sort: b.add_text_field("title_sort", STRING | FAST),
        author_sort: b.add_text_field("author_sort", STRING | FAST),

        body_exact: b.add_text_field("body_exact", text(Analysis::Exact, true)),
        body_norm: b.add_text_field("body_norm", text(Analysis::Norm, true)),
        body_rev: b.add_text_field("body_rev", text(Analysis::Rev, false)),
        body_stem: b.add_text_field("body_stem", text(Analysis::Stem, true)),
        body_root: b.add_text_field("body_root", text(Analysis::Root, true)),
        foot_exact: b.add_text_field("foot_exact", text(Analysis::Exact, true)),
        foot_norm: b.add_text_field("foot_norm", text(Analysis::Norm, true)),
        head_norm: b.add_text_field("head_norm", text(Analysis::Norm, true)),
        title_norm: b.add_text_field("title_norm", text(Analysis::Norm, true)),
        bridge_norm: b.add_text_field("bridge_norm", text(Analysis::Norm, true)),

        body: b.add_text_field("body", STORED),
        foot: b.add_text_field("foot", STORED),
        lean: false,
        extended: false,
    };
    (b.build(), f)
}

/// Lapisan teks dalam struktur kitab syarah.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    Body = 0,
    Matn = 1,
    Sharh = 2,
    Hashiya = 3,
}

impl Layer {
    pub fn from_u64(v: u64) -> Layer {
        match v {
            1 => Layer::Matn,
            2 => Layer::Sharh,
            3 => Layer::Hashiya,
            _ => Layer::Body,
        }
    }
    pub fn parse(s: &str) -> Option<Layer> {
        Some(match s {
            "body" => Layer::Body,
            "matn" => Layer::Matn,
            "sharh" => Layer::Sharh,
            "hashiya" => Layer::Hashiya,
            _ => return None,
        })
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Layer::Body => "body",
            Layer::Matn => "matn",
            Layer::Sharh => "sharh",
            Layer::Hashiya => "hashiya",
        }
    }
}
