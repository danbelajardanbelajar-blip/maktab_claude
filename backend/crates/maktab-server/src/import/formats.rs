//! Deteksi format & encoding, serta konversi berbagai format ke `ParsedBook`.
//!
//! Keamanan:
//! - Tidak ada kode dari berkas yang dieksekusi; HTML hanya diubah menjadi
//!   teks biasa (tag dibuang), tidak pernah dirender.
//! - XML diproses tanpa DTD/entitas eksternal (DOCTYPE ditolak) → aman XXE.
//! - Arsip ZIP (DOCX/EPUB) dibatasi jumlah entri dan ukuran hasil ekstraksi
//!   (perlindungan zip bomb); nama entri tidak pernah dipakai sebagai path
//!   berkas di disk (tidak ada path traversal).

use super::model::*;
use super::text::{parse_marked_text, parse_number};
use anyhow::{Context, bail};
use quick_xml::Reader;
use quick_xml::events::Event;
use std::collections::HashMap;
use std::io::{Cursor, Read};

pub const MAX_ZIP_ENTRIES: usize = 5000;
pub const MAX_ZIP_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_ZIP_ENTRY_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Txt,
    Markdown,
    Html,
    Xml,
    Json,
    Jsonl,
    Csv,
    Docx,
    Epub,
    Pdf,
    Sqlite,
}

impl Format {
    pub fn parse(s: &str) -> Option<Format> {
        Some(match s.to_ascii_lowercase().as_str() {
            "txt" | "text" => Format::Txt,
            "md" | "markdown" => Format::Markdown,
            "html" | "htm" | "xhtml" => Format::Html,
            "xml" | "tei" => Format::Xml,
            "json" => Format::Json,
            "jsonl" | "ndjson" => Format::Jsonl,
            "csv" | "tsv" => Format::Csv,
            "docx" => Format::Docx,
            "epub" => Format::Epub,
            "pdf" => Format::Pdf,
            "sqlite" | "db" | "sqlite3" => Format::Sqlite,
            _ => return None,
        })
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Format::Txt => "txt",
            Format::Markdown => "markdown",
            Format::Html => "html",
            Format::Xml => "xml",
            Format::Json => "json",
            Format::Jsonl => "jsonl",
            Format::Csv => "csv",
            Format::Docx => "docx",
            Format::Epub => "epub",
            Format::Pdf => "pdf",
            Format::Sqlite => "sqlite",
        }
    }
}

/// Deteksi format dari magic bytes, lalu ekstensi.
pub fn detect_format(filename: &str, bytes: &[u8]) -> Option<Format> {
    let ext = filename.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if bytes.starts_with(b"%PDF-") {
        return Some(Format::Pdf);
    }
    if bytes.starts_with(b"SQLite format 3\0") {
        return Some(Format::Sqlite);
    }
    if bytes.starts_with(b"PK\x03\x04") {
        if ext == "epub" || zip_has(bytes, "META-INF/container.xml") {
            return Some(Format::Epub);
        }
        if ext == "docx" || zip_has(bytes, "word/document.xml") {
            return Some(Format::Docx);
        }
        return None;
    }
    if let Some(f) = Format::parse(&ext) {
        return Some(f);
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_lowercase();
    let t = head.trim_start_matches('\u{feff}').trim_start();
    if t.starts_with("<!doctype html") || t.starts_with("<html") {
        Some(Format::Html)
    } else if t.starts_with("<?xml") || t.starts_with('<') {
        Some(Format::Xml)
    } else if t.starts_with('{') || t.starts_with('[') {
        Some(Format::Json)
    } else {
        Some(Format::Txt)
    }
}

fn zip_has(bytes: &[u8], name: &str) -> bool {
    zip::ZipArchive::new(Cursor::new(bytes)).map(|z| z.index_for_name(name).is_some()).unwrap_or(false)
}

/// Dekode byte ke UTF-8 (BOM → UTF-8 valid → tebakan chardetng, mis. windows-1256).
pub fn decode_text(bytes: &[u8]) -> (String, &'static str) {
    if let Some((enc, bom_len)) = encoding_rs::Encoding::for_bom(bytes) {
        let (s, _, _) = enc.decode(&bytes[bom_len..]);
        return (s.into_owned(), enc.name());
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return (s.to_owned(), "UTF-8");
    }
    let mut det = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
    det.feed(bytes, true);
    let enc = det.guess(None, chardetng::Utf8Detection::Allow);
    let (s, _, _) = enc.decode(bytes);
    (s.into_owned(), enc.name())
}

/// Baca entri ZIP dengan batas ukuran.
fn zip_read(z: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str, budget: &mut u64) -> anyhow::Result<Option<Vec<u8>>> {
    let Some(idx) = z.index_for_name(name) else { return Ok(None) };
    let f = z.by_index(idx)?;
    let mut buf = Vec::new();
    let limit = MAX_ZIP_ENTRY_BYTES.min(*budget);
    f.take(limit + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > limit {
        bail!("Entri arsip '{name}' melebihi batas ukuran (kemungkinan zip bomb)");
    }
    *budget -= buf.len() as u64;
    Ok(Some(buf))
}

fn open_zip(bytes: &[u8]) -> anyhow::Result<zip::ZipArchive<Cursor<&[u8]>>> {
    let z = zip::ZipArchive::new(Cursor::new(bytes)).context("arsip ZIP tidak valid")?;
    if z.len() > MAX_ZIP_ENTRIES {
        bail!("Arsip memiliki terlalu banyak entri ({})", z.len());
    }
    Ok(z)
}

// ---------------------------------------------------------------------------
// HTML → teks bertanda
// ---------------------------------------------------------------------------

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail.find(';').filter(|e| *e <= 10);
        match end {
            Some(e) => {
                let ent = &tail[1..e];
                let rep = match ent {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some(' '),
                    "zwnj" => Some('\u{200C}'),
                    "zwj" => Some('\u{200D}'),
                    "rlm" => Some('\u{200F}'),
                    "lrm" => Some('\u{200E}'),
                    _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
                    _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
                    _ => None,
                };
                match rep {
                    Some(c) => {
                        out.push(c);
                        rest = &tail[e + 1..];
                    }
                    None => {
                        out.push('&');
                        rest = &tail[1..];
                    }
                }
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Konversi HTML/XHTML menjadi teks bertanda (tanpa merender HTML).
pub fn html_to_marked(html: &str) -> String {
    let lower = html.to_lowercase();
    let mut out = String::with_capacity(html.len() / 2);
    let mut i = 0;
    let bytes = html.as_bytes();
    let mut skip_until: Option<&'static str> = None;
    let mut heading: Option<u8> = None;
    while i < bytes.len() {
        if let Some(end) = skip_until {
            match lower[i..].find(end) {
                Some(p) => {
                    i += p + end.len();
                    skip_until = None;
                }
                None => break,
            }
            continue;
        }
        if bytes[i] == b'<' {
            let Some(close) = html[i..].find('>') else { break };
            let tag_raw = &html[i + 1..i + close];
            let tag_l = tag_raw.to_lowercase();
            let name: String = tag_l.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric() || *c == ':').collect();
            let closing = tag_l.starts_with('/');
            match name.as_str() {
                "script" | "style" | "head" | "template" | "noscript" | "svg" if !closing => {
                    skip_until = Some(match name.as_str() {
                        "script" => "</script>",
                        "style" => "</style>",
                        "head" => "</head>",
                        "template" => "</template>",
                        "noscript" => "</noscript>",
                        _ => "</svg>",
                    })
                }
                "!--" => {}
                "br" => out.push('\n'),
                "p" | "div" | "li" | "tr" | "section" | "article" | "blockquote" | "table" => out.push('\n'),
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    if closing {
                        heading = None;
                        out.push('\n');
                    } else {
                        let lvl = name[1..].parse().unwrap_or(1);
                        heading = Some(lvl);
                        out.push('\n');
                        out.push_str(&"#".repeat(lvl as usize));
                        out.push(' ');
                    }
                }
                "hr" if tag_l.contains("page") => out.push_str("\n[[page:]]\n"),
                _ => {}
            }
            // Penanda halaman EPUB/HTML: <span epub:type="pagebreak" title="12"/> atau id="page12"
            if !closing && (tag_l.contains("pagebreak") || tag_l.contains("role=\"doc-pagebreak\"")) {
                let label = attr(tag_raw, "title").or_else(|| attr(tag_raw, "aria-label")).unwrap_or_default();
                out.push_str(&format!("\n[[page:{}]]\n", label.trim()));
            }
            i += close + 1;
            if lower[i.min(lower.len())..].starts_with("<!--") {
                if let Some(p) = lower[i..].find("-->") {
                    i += p + 3;
                }
            }
            continue;
        }
        let next = html[i..].find('<').map_or(html.len(), |p| i + p);
        let chunk = decode_entities(&html[i..next]);
        if heading.is_some() {
            out.push_str(&chunk.replace('\n', " "));
        } else {
            out.push_str(&chunk);
        }
        i = next;
    }
    out
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let l = tag.to_lowercase();
    let key = format!("{name}=");
    let p = l.find(&key)? + key.len();
    let rest = &tag[p..];
    let q = rest.chars().next()?;
    if q == '"' || q == '\'' {
        let end = rest[1..].find(q)?;
        Some(decode_entities(&rest[1..1 + end]))
    } else {
        Some(rest.split_whitespace().next()?.trim_end_matches('/').to_owned())
    }
}

// ---------------------------------------------------------------------------
// XML (TEI sederhana) → teks bertanda
// ---------------------------------------------------------------------------

pub fn xml_to_marked(xml: &str) -> anyhow::Result<String> {
    if xml.contains("<!DOCTYPE") || xml.contains("<!ENTITY") {
        bail!("XML dengan DOCTYPE/ENTITY ditolak demi keamanan (XXE)");
    }
    let mut r = Reader::from_str(xml);
    r.config_mut().trim_text(false);
    let mut out = String::new();
    let mut in_note = false;
    let mut notes: Vec<String> = Vec::new();
    let mut note_buf = String::new();
    let mut head_level: Option<usize> = None;
    let mut div_depth = 0usize;
    let flush_notes = |out: &mut String, notes: &mut Vec<String>| {
        if !notes.is_empty() {
            out.push_str("\n_____\n");
            for (i, n) in notes.drain(..).enumerate() {
                out.push_str(&format!("({}) {}\n", i + 1, n.trim()));
            }
        }
    };
    loop {
        match r.read_event()? {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "pb" => {
                flush_notes(&mut out, &mut notes);
                let n = e
                    .attributes()
                    .flatten()
                    .find(|a| a.key.local_name().as_ref() == "n")
                    .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|v| v.into_owned()))
                    .unwrap_or_default();
                out.push_str(&format!("\n[[page:{n}]]\n"));
            }
            Event::Start(e) => match e.local_name().as_ref() {
                "note" => {
                    in_note = true;
                    note_buf.clear();
                }
                "div" => div_depth += 1,
                "head" => {
                    let lvl = div_depth.clamp(1, 6);
                    head_level = Some(lvl);
                    out.push('\n');
                    out.push_str(&"#".repeat(lvl));
                    out.push(' ');
                }
                "p" | "lg" | "l" | "ab" => out.push('\n'),
                _ => {}
            },
            Event::End(e) => match e.local_name().as_ref() {
                "note" => {
                    in_note = false;
                    notes.push(note_buf.clone());
                }
                "div" => div_depth = div_depth.saturating_sub(1),
                "head" => {
                    head_level = None;
                    out.push('\n');
                }
                "p" | "l" => out.push('\n'),
                _ => {}
            },
            Event::Text(t) => {
                let s = t.xml10_content().into_owned();
                let s = decode_entities(&s);
                if in_note {
                    note_buf.push_str(&s);
                } else if head_level.is_some() {
                    out.push_str(&s.replace('\n', " "));
                } else {
                    out.push_str(&s);
                }
            }
            Event::GeneralRef(g) => {
                let name = g.as_ref().to_owned();
                let s = decode_entities(&format!("&{name};"));
                if in_note { note_buf.push_str(&s) } else { out.push_str(&s) }
            }
            Event::CData(c) => out.push_str(&&c.into_inner()),
            Event::DocType(_) => bail!("DOCTYPE ditolak"),
            _ => {}
        }
    }
    flush_notes(&mut out, &mut notes);
    Ok(out)
}

// ---------------------------------------------------------------------------
// DOCX
// ---------------------------------------------------------------------------

pub fn docx_to_marked(bytes: &[u8]) -> anyhow::Result<String> {
    let mut z = open_zip(bytes)?;
    let mut budget = MAX_ZIP_TOTAL_BYTES;
    let doc = zip_read(&mut z, "word/document.xml", &mut budget)?.context("word/document.xml tidak ditemukan")?;
    let foot_xml = zip_read(&mut z, "word/footnotes.xml", &mut budget)?;
    let footnotes = match foot_xml {
        Some(f) => docx_footnotes(&String::from_utf8_lossy(&f))?,
        None => HashMap::new(),
    };
    let xml = String::from_utf8_lossy(&doc);
    if xml.contains("<!DOCTYPE") {
        bail!("DOCTYPE ditolak");
    }
    let mut r = Reader::from_str(&xml);
    let mut out = String::new();
    let mut para = String::new();
    let mut style: Option<String> = None;
    let mut in_t = false;
    let mut page_notes: Vec<String> = Vec::new();
    let flush_page = |out: &mut String, notes: &mut Vec<String>| {
        if !notes.is_empty() {
            out.push_str("\n_____\n");
            for (i, n) in notes.drain(..).enumerate() {
                out.push_str(&format!("({}) {}\n", i + 1, n));
            }
        }
    };
    loop {
        match r.read_event()? {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                "t" => in_t = true,
                "tab" => para.push('\t'),
                "br" => {
                    let is_page = e.attributes().flatten().any(|a| a.key.local_name().as_ref() == "type" && a.value.as_ref() == "page");
                    if is_page {
                        out.push_str(&para);
                        para.clear();
                        flush_page(&mut out, &mut page_notes);
                        out.push_str("\n[[page:]]\n");
                    } else {
                        para.push('\n');
                    }
                }
                "pStyle" => {
                    style = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.local_name().as_ref() == "val")
                        .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|v| v.into_owned()));
                }
                "footnoteReference" => {
                    if let Some(id) = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.local_name().as_ref() == "id")
                        .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|v| v.into_owned()))
                    {
                        if let Some(t) = footnotes.get(&id) {
                            page_notes.push(t.clone());
                            para.push_str(&format!("({})", page_notes.len()));
                        }
                    }
                }
                _ => {}
            },
            Event::End(e) => match e.local_name().as_ref() {
                "t" => in_t = false,
                "p" => {
                    let lvl = style.as_deref().and_then(|s| {
                        let s = s.to_lowercase();
                        if s.starts_with("heading") || s.starts_with("judul") {
                            s.chars().filter(char::is_ascii_digit).collect::<String>().parse::<usize>().ok().or(Some(1))
                        } else if s == "title" {
                            Some(1)
                        } else {
                            None
                        }
                    });
                    match lvl {
                        Some(l) if !para.trim().is_empty() => {
                            out.push_str(&format!("\n{} {}\n", "#".repeat(l.clamp(1, 6)), para.trim()))
                        }
                        _ => {
                            out.push_str(&para);
                            out.push('\n');
                        }
                    }
                    para.clear();
                    style = None;
                }
                _ => {}
            },
            Event::Text(t) if in_t => para.push_str(&t.xml10_content().into_owned()),
            Event::GeneralRef(g) if in_t => para.push_str(&decode_entities(&format!("&{};", g.as_ref()))),
            _ => {}
        }
    }
    flush_page(&mut out, &mut page_notes);
    Ok(out)
}

fn docx_footnotes(xml: &str) -> anyhow::Result<HashMap<String, String>> {
    let mut r = Reader::from_str(xml);
    let mut map = HashMap::new();
    let mut cur: Option<String> = None;
    let mut buf = String::new();
    let mut in_t = false;
    loop {
        match r.read_event()? {
            Event::Eof => break,
            Event::Start(e) if e.local_name().as_ref() == "footnote" => {
                cur = e
                    .attributes()
                    .flatten()
                    .find(|a| a.key.local_name().as_ref() == "id")
                    .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|v| v.into_owned()));
                buf.clear();
            }
            Event::Start(e) if e.local_name().as_ref() == "t" => in_t = true,
            Event::End(e) if e.local_name().as_ref() == "t" => in_t = false,
            Event::End(e) if e.local_name().as_ref() == "footnote" => {
                if let Some(id) = cur.take() {
                    map.insert(id, buf.trim().to_owned());
                }
            }
            Event::Text(t) if in_t => buf.push_str(&t.xml10_content().into_owned()),
            _ => {}
        }
    }
    Ok(map)
}

// ---------------------------------------------------------------------------
// EPUB
// ---------------------------------------------------------------------------

pub fn epub_to_book(bytes: &[u8], opts: &ParseOptions) -> anyhow::Result<ParsedBook> {
    let mut z = open_zip(bytes)?;
    let mut budget = MAX_ZIP_TOTAL_BYTES;
    let container = zip_read(&mut z, "META-INF/container.xml", &mut budget)?.context("container.xml tidak ada")?;
    let container = String::from_utf8_lossy(&container).into_owned();
    let opf_path = attr_in_tag(&container, "rootfile", "full-path").context("rootfile tidak ditemukan")?;
    let opf = zip_read(&mut z, &opf_path, &mut budget)?.context("OPF tidak ditemukan")?;
    let opf = String::from_utf8_lossy(&opf).into_owned();
    if opf.contains("<!DOCTYPE") {
        bail!("DOCTYPE ditolak");
    }
    let base = opf_path.rsplit_once('/').map(|(b, _)| format!("{b}/")).unwrap_or_default();

    // manifest id → href; spine idref berurutan
    let mut manifest: HashMap<String, String> = HashMap::new();
    let mut spine: Vec<String> = Vec::new();
    let mut meta = ImportMeta::default();
    let mut r = Reader::from_str(&opf);
    let mut current_meta: Option<String> = None;
    loop {
        match r.read_event()? {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) => {
                let get = |k: &str| {
                    e.attributes()
                        .flatten()
                        .find(|a| a.key.local_name().as_ref() == k)
                        .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|v| v.into_owned()))
                };
                match e.local_name().as_ref() {
                    "item" => {
                        if let (Some(id), Some(href)) = (get("id"), get("href")) {
                            manifest.insert(id, href);
                        }
                    }
                    "itemref" => {
                        if let Some(id) = get("idref") {
                            spine.push(id);
                        }
                    }
                    "title" | "creator" | "language" | "publisher" | "description" => {
                        current_meta = Some(e.local_name().as_ref().to_owned())
                    }
                    _ => {}
                }
            }
            Event::Text(t) => {
                if let Some(k) = current_meta.take() {
                    let v = t.xml10_content().trim().to_owned();
                    match k.as_str() {
                        "title" if meta.title.is_none() => meta.title = Some(v),
                        "creator" => meta.authors.push(v),
                        "language" => meta.language = Some(v),
                        "publisher" => meta.publisher = Some(v),
                        "description" => meta.description = Some(v),
                        _ => {}
                    }
                }
            }
            Event::End(_) => current_meta = None,
            _ => {}
        }
    }
    let mut marked = String::new();
    for id in spine {
        let Some(href) = manifest.get(&id) else { continue };
        let path = normalize_zip_path(&format!("{base}{href}"));
        if let Some(x) = zip_read(&mut z, &path, &mut budget)? {
            marked.push_str(&html_to_marked(&String::from_utf8_lossy(&x)));
            marked.push('\n');
        }
    }
    let mut book = parse_marked_text(&marked, opts);
    book.meta = meta;
    Ok(book)
}

fn normalize_zip_path(p: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn attr_in_tag(xml: &str, tag: &str, name: &str) -> Option<String> {
    let p = xml.find(&format!("<{tag}"))?;
    let end = xml[p..].find('>')? + p;
    attr(&xml[p..end], name)
}

// ---------------------------------------------------------------------------
// JSON / JSONL / CSV
// ---------------------------------------------------------------------------

#[derive(serde::Deserialize)]
struct JsonBook {
    #[serde(default)]
    metadata: ImportMeta,
    #[serde(default)]
    volumes: Vec<ParsedVolume>,
    #[serde(default)]
    pages: Vec<ParsedPage>,
}

pub fn json_to_book(s: &str) -> anyhow::Result<ParsedBook> {
    let jb: JsonBook = serde_json::from_str(s).context("JSON tidak sesuai skema import (lihat docs/IMPORT.md)")?;
    let mut volumes = jb.volumes;
    if volumes.is_empty() && !jb.pages.is_empty() {
        volumes.push(ParsedVolume { number: 1, label: None, pages: jb.pages });
    }
    if volumes.iter().all(|v| v.pages.is_empty()) {
        bail!("JSON tidak memuat halaman");
    }
    for (i, v) in volumes.iter_mut().enumerate() {
        if v.number <= 0 {
            v.number = i as i32 + 1;
        }
    }
    Ok(ParsedBook { meta: jb.metadata, volumes, warnings: vec![] })
}

#[derive(serde::Deserialize)]
struct JsonlLine {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    volume: Option<i32>,
    #[serde(flatten)]
    rest: serde_json::Value,
}

pub fn jsonl_to_book(s: &str) -> anyhow::Result<ParsedBook> {
    let mut book = ParsedBook::default();
    let mut vols: Vec<ParsedVolume> = Vec::new();
    for (n, line) in s.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let l: JsonlLine = serde_json::from_str(line).with_context(|| format!("JSONL baris {} tidak valid", n + 1))?;
        match l.kind.as_str() {
            "metadata" | "meta" => book.meta = serde_json::from_value(l.rest).context("metadata tidak valid")?,
            _ => {
                let page: ParsedPage = serde_json::from_value(l.rest).with_context(|| format!("halaman baris {} tidak valid", n + 1))?;
                let vn = l.volume.unwrap_or(1);
                match vols.iter_mut().find(|v| v.number == vn) {
                    Some(v) => v.pages.push(page),
                    None => vols.push(ParsedVolume { number: vn, label: None, pages: vec![page] }),
                }
            }
        }
    }
    if vols.is_empty() {
        bail!("JSONL tidak memuat halaman");
    }
    vols.sort_by_key(|v| v.number);
    book.volumes = vols;
    Ok(book)
}

/// CSV dengan header. Kolom yang dikenali: volume, page, text, footnotes, heading, heading_level.
pub fn csv_to_book(s: &str) -> anyhow::Result<ParsedBook> {
    let delim = if s.lines().next().is_some_and(|l| l.contains('\t') && !l.contains(',')) { b'\t' } else { b',' };
    let mut rdr = csv::ReaderBuilder::new().delimiter(delim).flexible(true).from_reader(s.as_bytes());
    let headers: Vec<String> = rdr.headers()?.iter().map(|h| h.trim().to_lowercase()).collect();
    let col = |names: &[&str]| headers.iter().position(|h| names.contains(&h.as_str()));
    let c_text = col(&["text", "content", "nass", "نص"]).context("CSV wajib memiliki kolom 'text'")?;
    let c_vol = col(&["volume", "jilid", "vol", "جزء"]);
    let c_page = col(&["page", "halaman", "label", "صفحة"]);
    let c_foot = col(&["footnotes", "footnote", "hamisy", "حاشية"]);
    let c_head = col(&["heading", "chapter", "bab", "باب"]);
    let c_lvl = col(&["heading_level", "level"]);
    let mut vols: Vec<ParsedVolume> = Vec::new();
    for rec in rdr.records() {
        let rec = rec?;
        let get = |c: Option<usize>| c.and_then(|i| rec.get(i)).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
        let vn = get(c_vol).and_then(|v| parse_number(&v)).unwrap_or(1);
        let mut page = ParsedPage { label: get(c_page), text: rec.get(c_text).unwrap_or("").to_owned(), ..Default::default() };
        if let Some(f) = get(c_foot) {
            page.footnotes = f.split('\n').filter(|l| !l.trim().is_empty()).map(|l| ParsedFootnote { marker: None, text: l.trim().to_owned() }).collect();
        }
        if let Some(h) = get(c_head) {
            let level = get(c_lvl).and_then(|l| l.parse().ok()).unwrap_or(1);
            page.headings.push(ParsedHeading { level, title: h });
        }
        match vols.iter_mut().find(|v| v.number == vn) {
            Some(v) => v.pages.push(page),
            None => vols.push(ParsedVolume { number: vn, label: None, pages: vec![page] }),
        }
    }
    if vols.is_empty() {
        bail!("CSV tidak memuat baris data");
    }
    vols.sort_by_key(|v| v.number);
    Ok(ParsedBook { meta: ImportMeta::default(), volumes: vols, warnings: vec![] })
}

// ---------------------------------------------------------------------------
// PDF berbasis teks (pdftotext/poppler) & SQLite
// ---------------------------------------------------------------------------

pub fn pdf_to_book(path: &std::path::Path, opts: &ParseOptions) -> anyhow::Result<ParsedBook> {
    let out = std::process::Command::new("pdftotext")
        .args(["-enc", "UTF-8", "-layout"])
        .arg(path)
        .arg("-")
        .output()
        .context("pdftotext (poppler-utils) tidak tersedia di server; pasang poppler-utils atau gunakan format lain")?;
    if !out.status.success() {
        bail!("pdftotext gagal: {}", String::from_utf8_lossy(&out.stderr));
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if text.trim().chars().count() < 20 {
        bail!("PDF tidak memiliki lapisan teks (kemungkinan hasil pindai). Gunakan pipeline OCR terpisah.");
    }
    let mut book = parse_marked_text(&text, opts);
    for v in &mut book.volumes {
        for (i, p) in v.pages.iter_mut().enumerate() {
            p.pdf_page = Some(i as i32 + 1);
        }
    }
    book.warnings.push("Teks hasil ekstraksi PDF dapat memuat urutan baris/kolom yang keliru; periksa sebelum diterbitkan.".into());
    Ok(book)
}

fn safe_ident(s: &str) -> anyhow::Result<String> {
    if s.is_empty() || s.len() > 64 || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        bail!("Nama tabel/kolom SQLite tidak valid: '{s}'");
    }
    Ok(format!("\"{s}\""))
}

/// Nama kolom yang lazim untuk teks, jilid, halaman, catatan kaki, judul, dan
/// urutan (dipakai untuk menebak pemetaan yang tidak diisi).
const TEXT_COLS: &[&str] = &["text", "content", "body", "nass", "matn", "page_text", "txt"];
const VOL_COLS: &[&str] = &["volume", "vol", "part", "juz", "jilid"];
const PAGE_COLS: &[&str] = &["page", "page_no", "page_number", "pg", "hal", "halaman"];
const FOOT_COLS: &[&str] = &["footnote", "footnotes", "foot", "notes", "hamesh", "hamish"];
const HEAD_COLS: &[&str] = &["heading", "title", "chapter", "bab", "toc"];
const ORDER_COLS: &[&str] = &["seq", "ord", "position", "id"];

/// Lengkapi pemetaan. Nilai kosong (formulir mengirim "" untuk isian yang
/// dikosongkan) dianggap tidak diisi. Tabel & kolom teks yang tidak diisi
/// ditebak dari nama; kolom opsional ditebak hanya bila tidak satu pun diisi.
pub fn sqlite_resolve_mapping(conn: &rusqlite::Connection, m: &SqliteMapping) -> anyhow::Result<SqliteMapping> {
    let opt = |v: &Option<String>| v.as_ref().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    let mut out = SqliteMapping {
        table: m.table.trim().to_owned(),
        text_column: m.text_column.trim().to_owned(),
        volume_column: opt(&m.volume_column),
        page_column: opt(&m.page_column),
        footnote_column: opt(&m.footnote_column),
        heading_column: opt(&m.heading_column),
        order_by: opt(&m.order_by),
    };
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<_, _>>()?;
    let columns = |t: &str| -> anyhow::Result<Vec<String>> {
        let mut st = conn.prepare("SELECT name FROM pragma_table_info(?1)")?;
        let v = st.query_map([t], |r| r.get::<_, String>(0))?.collect::<Result<_, _>>()?;
        Ok(v)
    };
    let find = |cols: &[String], names: &[&str]| names.iter().find_map(|n| cols.iter().find(|c| c.eq_ignore_ascii_case(n)).cloned());
    if out.table.is_empty() {
        out.table = tables
            .iter()
            .find(|t| {
                let cols = columns(t).unwrap_or_default();
                if out.text_column.is_empty() { find(&cols, TEXT_COLS).is_some() } else { cols.iter().any(|c| *c == out.text_column) }
            })
            .cloned()
            .with_context(|| format!("Tidak ada tabel dengan kolom teks ({}); isi pemetaan secara manual. Tabel di berkas: {}", TEXT_COLS.join(", "), tables.join(", ")))?;
    } else if !tables.iter().any(|t| *t == out.table) {
        bail!("Tabel '{}' tidak ada di berkas. Tabel yang tersedia: {}", out.table, tables.join(", "));
    }
    let cols = columns(&out.table)?;
    if out.text_column.is_empty() {
        out.text_column = find(&cols, TEXT_COLS).with_context(|| format!("Kolom teks tidak ditemukan di tabel '{}'. Kolom: {}", out.table, cols.join(", ")))?;
    }
    let explicit = [&m.volume_column, &m.page_column, &m.footnote_column, &m.heading_column, &m.order_by].iter().any(|v| opt(v).is_some());
    if !explicit {
        out.volume_column = find(&cols, VOL_COLS);
        out.page_column = find(&cols, PAGE_COLS);
        out.footnote_column = find(&cols, FOOT_COLS);
        out.heading_column = find(&cols, HEAD_COLS);
        out.order_by = find(&cols, ORDER_COLS);
    }
    let chosen = [Some(&out.text_column), out.volume_column.as_ref(), out.page_column.as_ref(), out.footnote_column.as_ref(), out.heading_column.as_ref(), out.order_by.as_ref()];
    for c in chosen.into_iter().flatten() {
        if !cols.iter().any(|x| x == c) {
            bail!("Kolom '{c}' tidak ada di tabel '{}'. Kolom: {}", out.table, cols.join(", "));
        }
    }
    Ok(out)
}

pub fn sqlite_to_book(path: &std::path::Path, m: &SqliteMapping) -> anyhow::Result<ParsedBook> {
    let conn = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let m = &sqlite_resolve_mapping(&conn, m)?;
    let mut cols = vec![safe_ident(&m.text_column)?];
    for c in [&m.volume_column, &m.page_column, &m.footnote_column, &m.heading_column] {
        cols.push(match c {
            Some(c) => safe_ident(c)?,
            None => "NULL".into(),
        });
    }
    let order = match &m.order_by {
        Some(o) => format!(" ORDER BY {}", safe_ident(o)?),
        None => " ORDER BY rowid".into(),
    };
    let sql = format!("SELECT {} FROM {}{} LIMIT 5000000", cols.join(", "), safe_ident(&m.table)?, order);
    let mut stmt = conn.prepare(&sql)?;
    let as_text = |v: rusqlite::types::ValueRef<'_>| -> Option<String> {
        match v {
            rusqlite::types::ValueRef::Text(t) => Some(String::from_utf8_lossy(t).into_owned()),
            rusqlite::types::ValueRef::Integer(i) => Some(i.to_string()),
            rusqlite::types::ValueRef::Real(f) => Some(f.to_string()),
            _ => None,
        }
    };
    let mut vols: Vec<ParsedVolume> = Vec::new();
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let text = as_text(row.get_ref(0)?).unwrap_or_default();
        let vn = as_text(row.get_ref(1)?).and_then(|v| parse_number(&v)).unwrap_or(1);
        let mut page = ParsedPage { label: as_text(row.get_ref(2)?), text, ..Default::default() };
        if let Some(f) = as_text(row.get_ref(3)?).filter(|s| !s.trim().is_empty()) {
            page.footnotes.push(ParsedFootnote { marker: None, text: f });
        }
        if let Some(h) = as_text(row.get_ref(4)?).filter(|s| !s.trim().is_empty()) {
            page.headings.push(ParsedHeading { level: 1, title: h });
        }
        match vols.iter_mut().find(|v| v.number == vn) {
            Some(v) => v.pages.push(page),
            None => vols.push(ParsedVolume { number: vn, label: None, pages: vec![page] }),
        }
    }
    if vols.is_empty() {
        bail!("Tabel SQLite kosong");
    }
    vols.sort_by_key(|v| v.number);
    let mut warnings = vec![format!(
        "Pemetaan SQLite: tabel {}, teks {}, jilid {}, halaman {}, catatan kaki {}, judul {}, urutan {}",
        m.table,
        m.text_column,
        m.volume_column.as_deref().unwrap_or("-"),
        m.page_column.as_deref().unwrap_or("-"),
        m.footnote_column.as_deref().unwrap_or("-"),
        m.heading_column.as_deref().unwrap_or("-"),
        m.order_by.as_deref().unwrap_or("rowid"),
    )];
    let empty = vols.iter().flat_map(|v| &v.pages).filter(|p| p.text.trim().is_empty()).count();
    if empty > 0 {
        warnings.push(format!("{empty} baris dengan teks kosong"));
    }
    Ok(ParsedBook { meta: ImportMeta::default(), volumes: vols, warnings })
}

/// Parse berkas apa pun ke `ParsedBook`.
pub fn parse_file(path: &std::path::Path, bytes: &[u8], format: Format, opts: &ParseOptions) -> anyhow::Result<(ParsedBook, String)> {
    let mut encoding = "UTF-8".to_owned();
    let mut text = || {
        let (s, e) = decode_text(bytes);
        encoding = e.to_owned();
        s
    };
    let book = match format {
        Format::Txt | Format::Markdown => parse_marked_text(&text(), opts),
        Format::Html => parse_marked_text(&html_to_marked(&text()), opts),
        Format::Xml => parse_marked_text(&xml_to_marked(&text())?, opts),
        Format::Json => json_to_book(text().trim_start_matches('\u{feff}'))?,
        Format::Jsonl => jsonl_to_book(text().trim_start_matches('\u{feff}'))?,
        Format::Csv => csv_to_book(text().trim_start_matches('\u{feff}'))?,
        Format::Docx => parse_marked_text(&docx_to_marked(bytes)?, opts),
        Format::Epub => epub_to_book(bytes, opts)?,
        Format::Pdf => pdf_to_book(path, opts)?,
        Format::Sqlite => sqlite_to_book(path, &opts.sqlite.clone().unwrap_or_default())?,
    };
    Ok((book, encoding))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_strips_scripts_and_keeps_text() {
        let h = "<html><head><title>x</title><script>alert(1)</script></head><body><h2>باب &amp; فصل</h2><p>نص <b>عريض</b></p><span epub:type=\"pagebreak\" title=\"5\"/><p>بعد</p></body></html>";
        let m = html_to_marked(h);
        assert!(!m.contains("alert"));
        assert!(m.contains("## باب & فصل"));
        assert!(m.contains("[[page:5]]"));
        assert!(m.contains("نص عريض"));
    }

    fn sample_sqlite(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("maktab-import-{name}-{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let c = rusqlite::Connection::open(&p).unwrap();
        c.execute_batch(
            "CREATE TABLE meta (k TEXT, v TEXT);
             CREATE TABLE pages (id INTEGER PRIMARY KEY, part INTEGER, page INTEGER, nass TEXT, hamesh TEXT, title TEXT);
             INSERT INTO pages VALUES (3, 2, 1, 'نص الجزء الثاني', NULL, 'باب ثان');
             INSERT INTO pages VALUES (1, 1, 1, 'بسم الله الرحمن الرحيم', '(1) حاشية أولى', 'مقدمة');
             INSERT INTO pages VALUES (2, 1, 2, 'الحمد لله رب العالمين', '', NULL);",
        )
        .unwrap();
        p
    }

    #[test]
    fn sqlite_auto_mapping_real_file() {
        let p = sample_sqlite("auto");
        let b = sqlite_to_book(&p, &SqliteMapping::default()).unwrap();
        assert_eq!(b.volumes.len(), 2);
        let v1 = &b.volumes[0].pages;
        assert_eq!(v1.len(), 2);
        assert_eq!(v1[0].text, "بسم الله الرحمن الرحيم");
        assert_eq!(v1[0].label.as_deref(), Some("1"));
        assert_eq!(v1[0].footnotes[0].text, "(1) حاشية أولى");
        assert_eq!(v1[0].headings[0].title, "مقدمة");
        assert!(v1[1].footnotes.is_empty() && v1[1].headings.is_empty());
        assert_eq!(b.volumes[1].pages[0].text, "نص الجزء الثاني");
        assert!(b.warnings[0].contains("tabel pages, teks nass, jilid part"), "{:?}", b.warnings);
        std::fs::remove_file(&p).ok();
    }

    #[test]
    fn sqlite_empty_optional_columns_from_form() {
        // Formulir mengirim string kosong untuk isian opsional yang dikosongkan.
        let p = sample_sqlite("form");
        let m = SqliteMapping {
            table: "pages".into(),
            text_column: "nass".into(),
            volume_column: Some("".into()),
            page_column: Some("page".into()),
            footnote_column: Some(" ".into()),
            heading_column: Some("".into()),
            order_by: Some("".into()),
        };
        let b = sqlite_to_book(&p, &m).unwrap();
        assert_eq!(b.volumes.len(), 1, "kolom jilid tidak diisi: semua di jilid 1");
        assert_eq!(b.volumes[0].pages.len(), 3);
        assert!(b.volumes[0].pages.iter().all(|p| p.footnotes.is_empty()));
        std::fs::remove_file(&p).ok();
    }

    #[test]
    fn sqlite_rejects_unknown_and_unsafe_names() {
        let p = sample_sqlite("bad");
        let e = sqlite_to_book(&p, &SqliteMapping { table: "nope".into(), ..Default::default() }).unwrap_err().to_string();
        assert!(e.contains("Tabel yang tersedia: meta, pages"), "{e}");
        let bad = SqliteMapping { table: "pages".into(), text_column: "x\"; DROP TABLE pages; --".into(), ..Default::default() };
        let e = sqlite_to_book(&p, &bad).unwrap_err().to_string();
        assert!(e.contains("tidak ada di tabel"), "{e}");
        let e = sqlite_to_book(&p, &SqliteMapping { table: "meta".into(), ..Default::default() }).unwrap_err().to_string();
        assert!(e.contains("Kolom teks tidak ditemukan"), "{e}");
        // Berkas tetap utuh (dibuka baca-saja).
        let c = rusqlite::Connection::open(&p).unwrap();
        assert_eq!(c.query_row("SELECT count(*) FROM pages", [], |r| r.get::<_, i64>(0)).unwrap(), 3);
        drop(c);
        std::fs::remove_file(&p).ok();
    }

    #[test]
    fn xml_rejects_doctype() {
        assert!(xml_to_marked("<!DOCTYPE x [<!ENTITY e SYSTEM \"file:///etc/passwd\">]><x>&e;</x>").is_err());
    }

    #[test]
    fn tei_pages_and_notes() {
        let x = "<TEI><text><body><div><head>كتاب الصلاة</head><pb n=\"1\"/><p>نص<note>حاشية</note></p><pb n=\"2\"/><p>ثان</p></div></body></text></TEI>";
        let m = xml_to_marked(x).unwrap();
        let b = parse_marked_text(&m, &ParseOptions::default());
        let pages = &b.volumes[0].pages;
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].label.as_deref(), Some("1"));
        assert_eq!(pages[0].footnotes.len(), 1);
    }

    #[test]
    fn decode_windows_1256() {
        let (bytes, _, _) = encoding_rs::WINDOWS_1256.encode("الصلاة عماد الدين وهي ركن من أركان الإسلام");
        let (s, enc) = decode_text(&bytes);
        assert!(s.contains("الصلاة"), "{enc}");
    }

    #[test]
    fn json_and_jsonl_and_csv() {
        let j = r#"{"metadata":{"title":"T","authors":["A"]},"volumes":[{"number":1,"pages":[{"label":"1","text":"x"}]}]}"#;
        assert_eq!(json_to_book(j).unwrap().page_count(), 1);
        let l = "{\"type\":\"metadata\",\"title\":\"T\"}\n{\"type\":\"page\",\"volume\":2,\"label\":\"5\",\"text\":\"y\"}";
        let b = jsonl_to_book(l).unwrap();
        assert_eq!(b.volumes[0].number, 2);
        assert_eq!(b.meta.title.as_deref(), Some("T"));
        let c = "volume,page,text,heading\n1,1,\"نص\nمتعدد الأسطر\",باب\n1,2,ثان,\n";
        let b = csv_to_book(c).unwrap();
        assert_eq!(b.page_count(), 2);
        assert!(b.volumes[0].pages[0].text.contains('\n'));
    }

    #[test]
    fn zip_bomb_guard_and_paths() {
        assert_eq!(normalize_zip_path("OEBPS/../../etc/passwd"), "etc/passwd");
        assert!(safe_ident("pages; DROP TABLE x").is_err());
    }

    #[test]
    fn detect() {
        assert_eq!(detect_format("a.pdf", b"%PDF-1.7"), Some(Format::Pdf));
        assert_eq!(detect_format("a.unknown", b"<!DOCTYPE html><html>"), Some(Format::Html));
        assert_eq!(detect_format("buku.jsonl", b"{}"), Some(Format::Jsonl));
    }
}
