//! Parser teks bertanda (TXT/Markdown) — juga dipakai sebagai tahap akhir
//! HTML/EPUB/DOCX/PDF setelah dikonversi ke teks bertanda.
//!
//! Penanda yang dikenali (satu baris penuh):
//! - Halaman: `[[page:12]]`, `[ص 12]`, `[ص: ١٢]`, `--- page 12 ---`, karakter form feed (\f)
//! - Jilid:   `[[volume:2]]`, `[ج 2]`, `[ج: ٢]`
//! - Judul:   `# Judul` … `###### Judul`, `[[h2:Judul]]`
//! - Catatan kaki: baris pemisah `_____` (≥5 garis bawah) di dalam halaman;
//!   setiap baris berawalan `(1)`/`(١)`/`[1]` memulai catatan baru.
//! - Lapisan: `[[matn]]`, `[[sharh]]`, `[[hashiya]]`, `[[body]]`

use super::model::*;
use regex::Regex;
use std::sync::LazyLock;

static PAGE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:\[\[page:\s*([^\]]*)\]\]|\[ص\s*:?\s*([^\]]+)\]|-{3,}\s*page\s+(\S+)\s*-{3,})\s*$").unwrap()
});
static VOL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:\[\[volume:\s*([^\]]+)\]\]|\[ج\s*:?\s*([^\]]+)\])\s*$").unwrap());
static HEAD_MD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})\s+(.+?)\s*#*\s*$").unwrap());
static HEAD_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\[\[h([1-6]):\s*(.+?)\]\]\s*$").unwrap());
static LAYER_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\[\[(matn|sharh|hashiya|body)\]\]\s*$").unwrap());
static FOOT_SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*_{5,}\s*$").unwrap());
static FOOT_START: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*([\(\[]\s*[0-9٠-٩۰-۹]+\s*[\)\]]|\*)\s*(.*)$").unwrap());

/// Ubah angka Arab-Indik dalam label menjadi angka Latin (untuk printed_no).
pub fn parse_number(label: &str) -> Option<i32> {
    let s: String = label
        .trim()
        .chars()
        .map(|c| maktab_text::arabic::fold_digit(c).unwrap_or(c))
        .collect();
    s.parse().ok()
}

#[derive(Default)]
struct PageBuf {
    label: Option<String>,
    body: Vec<String>,
    foot: Vec<String>,
    in_foot: bool,
    headings: Vec<ParsedHeading>,
    layers: Vec<ParsedLayer>,
    current_layer: Option<String>,
    started: bool,
    /// Jumlah judul di ujung halaman (setelah konten terakhir).
    trailing_headings: usize,
}

impl PageBuf {
    fn push_line(&mut self, line: &str) {
        if self.in_foot {
            self.foot.push(line.to_owned());
        } else if let Some(l) = &self.current_layer {
            match self.layers.last_mut() {
                Some(last) if &last.layer == l => {
                    if !last.text.is_empty() {
                        last.text.push('\n');
                    }
                    last.text.push_str(line);
                }
                _ => self.layers.push(ParsedLayer { layer: l.clone(), text: line.to_owned() }),
            }
            self.body.push(line.to_owned());
        } else {
            self.body.push(line.to_owned());
        }
        if !line.trim().is_empty() {
            self.started = true;
            self.trailing_headings = 0;
        }
    }

    /// Ambil judul yang berada di ujung halaman (milik halaman berikutnya).
    fn take_trailing_headings(&mut self) -> Vec<ParsedHeading> {
        let n = std::mem::take(&mut self.trailing_headings);
        let mut out = Vec::new();
        for _ in 0..n {
            if let (Some(h), Some(_)) = (self.headings.pop(), self.body.pop()) {
                out.push(h);
            }
        }
        out.reverse();
        out
    }

    /// Baris judul: masuk ke teks tetapi tidak menandai halaman "berisi",
    /// sehingga judul sebelum penanda halaman ikut ke halaman berikutnya.
    fn push_heading(&mut self, level: u8, title: &str) {
        self.headings.push(ParsedHeading { level, title: title.to_owned() });
        self.body.push(title.to_owned());
        if self.started {
            self.trailing_headings += 1;
        }
    }

    fn is_empty(&self) -> bool {
        !self.started && self.headings.is_empty()
    }

    fn has_content(&self) -> bool {
        self.started
    }

    fn finish(self) -> ParsedPage {
        let text = trim_lines(&self.body.join("\n"));
        let mut footnotes: Vec<ParsedFootnote> = Vec::new();
        for line in self.foot.iter().filter(|l| !l.trim().is_empty()) {
            if let Some(c) = FOOT_START.captures(line) {
                footnotes.push(ParsedFootnote { marker: Some(c[1].trim().to_owned()), text: c[2].trim().to_owned() });
            } else if let Some(last) = footnotes.last_mut() {
                last.text.push('\n');
                last.text.push_str(line.trim());
            } else {
                footnotes.push(ParsedFootnote { marker: None, text: line.trim().to_owned() });
            }
        }
        let layers = self
            .layers
            .into_iter()
            .filter(|l| l.layer != "body" && !l.text.trim().is_empty())
            .map(|l| ParsedLayer { layer: l.layer, text: trim_lines(&l.text) })
            .collect();
        ParsedPage { label: self.label, pdf_page: None, text, footnotes, headings: self.headings, layers }
    }
}

fn trim_lines(s: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut blank = 0;
    for l in s.lines() {
        let t = l.trim_end();
        if t.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push(t);
    }
    out.join("\n").trim_matches('\n').to_owned()
}

pub fn parse_marked_text(input: &str, opts: &ParseOptions) -> ParsedBook {
    let input = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut book = ParsedBook::default();
    let mut volumes: Vec<ParsedVolume> = vec![ParsedVolume { number: 1, label: None, pages: vec![] }];
    let mut page = PageBuf::default();
    let mut saw_page_marker = false;
    let mut pending_label: Option<String> = None;

    let flush = |page: &mut PageBuf, volumes: &mut Vec<ParsedVolume>| {
        let p = std::mem::take(page);
        if !p.is_empty() {
            volumes.last_mut().expect("volume").pages.push(p.finish());
        }
    };

    for raw in input.split('\n') {
        // Form feed = batas halaman (keluaran pdftotext).
        let parts: Vec<&str> = raw.split('\u{000C}').collect();
        for (k, line) in parts.iter().enumerate() {
            if k > 0 {
                saw_page_marker = true;
                let layer = page.current_layer.clone();
                flush(&mut page, &mut volumes);
                page.current_layer = layer;
            }
            if let Some(c) = PAGE_RE.captures(line) {
                saw_page_marker = true;
                let label = c.get(1).or(c.get(2)).or(c.get(3)).map(|m| m.as_str().trim().to_owned()).filter(|s| !s.is_empty());
                let layer = page.current_layer.clone();
                if page.has_content() {
                    let carry = page.take_trailing_headings();
                    flush(&mut page, &mut volumes);
                    for h in carry {
                        page.push_heading(h.level, &h.title);
                    }
                }
                page.label = label;
                page.current_layer = layer;
                continue;
            }
            if let Some(c) = VOL_RE.captures(line) {
                if page.has_content() {
                    flush(&mut page, &mut volumes);
                }
                let label = c.get(1).or(c.get(2)).map(|m| m.as_str().trim().to_owned()).unwrap_or_default();
                let number = parse_number(&label).unwrap_or(volumes.len() as i32 + 1);
                if volumes.last().is_some_and(|v| v.pages.is_empty()) {
                    let v = volumes.last_mut().unwrap();
                    v.number = number;
                    v.label = Some(label);
                } else {
                    volumes.push(ParsedVolume { number, label: Some(label), pages: vec![] });
                }
                continue;
            }
            if let Some(c) = LAYER_RE.captures(line) {
                page.current_layer = Some(c[1].to_owned());
                page.in_foot = false;
                continue;
            }
            if FOOT_SEP.is_match(line) && !page.in_foot {
                page.in_foot = true;
                continue;
            }
            let heading = HEAD_TAG
                .captures(line)
                .map(|c| (c[1].parse::<u8>().unwrap_or(1), c[2].to_owned()))
                .or_else(|| HEAD_MD.captures(line).map(|c| (c[1].len() as u8, c[2].to_owned())));
            if let Some((level, title)) = heading {
                if !page.in_foot {
                    page.push_heading(level, title.trim());
                    continue;
                }
            }
            page.push_line(line);
        }
    }
    flush(&mut page, &mut volumes);
    let _ = pending_label.take();

    if !saw_page_marker {
        // Tidak ada penanda halaman: buat halaman digital otomatis.
        let words = opts.auto_page_words.clamp(50, 5000);
        let mut paged = Vec::new();
        for v in volumes {
            let mut nv = ParsedVolume { number: v.number, label: v.label, pages: vec![] };
            for p in v.pages {
                for chunk in split_by_words(p, words) {
                    nv.pages.push(chunk);
                }
            }
            paged.push(nv);
        }
        volumes = paged;
        book.warnings.push(format!(
            "Berkas tidak memiliki penanda halaman; halaman digital dibuat otomatis per ±{words} kata (tanpa nomor halaman cetak)."
        ));
    }
    volumes.retain(|v| !v.pages.is_empty());
    for (i, v) in volumes.iter_mut().enumerate() {
        if v.number <= 0 {
            v.number = i as i32 + 1;
        }
    }
    let mut seen = std::collections::HashSet::new();
    for v in &volumes {
        if !seen.insert(v.number) {
            book.warnings.push(format!("Nomor jilid {} muncul lebih dari sekali.", v.number));
        }
    }
    book.volumes = volumes;
    book
}

/// Pecah satu halaman panjang menjadi beberapa halaman digital pada batas
/// paragraf/kalimat terdekat setelah `words` kata.
fn split_by_words(p: ParsedPage, words: usize) -> Vec<ParsedPage> {
    let toks = maktab_text::tokenize(&p.text);
    if toks.len() <= words {
        return vec![ParsedPage { label: None, ..p }];
    }
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut first = true;
    let mut headings = p.headings;
    let text = p.text;
    while start < text.len() {
        let from_tok = toks.partition_point(|t| t.start < start);
        let target = from_tok + words;
        let end = if target >= toks.len() {
            text.len()
        } else {
            // Cari batas paragraf/kalimat dalam ±60 kata; bila tidak ada,
            // potong tepat pada batas kata (tidak pernah di tengah kata).
            let after = toks[target - 1].end;
            let window_end = toks[(target + 60).min(toks.len() - 1)].start;
            text[after..window_end].find(['\n', '.', '۔', '؟']).map(|i| after + i + 1).unwrap_or(after)
        };
        let mut end = end.min(text.len());
        while !text.is_char_boundary(end) {
            end += 1;
        }
        let chunk = text[start..end].trim().to_owned();
        if !chunk.is_empty() {
            out.push(ParsedPage {
                label: None,
                pdf_page: None,
                text: chunk,
                footnotes: vec![],
                headings: if first { std::mem::take(&mut headings) } else { vec![] },
                layers: vec![],
            });
            first = false;
        }
        start = end;
    }
    if let Some(last) = out.last_mut() {
        last.footnotes = p.footnotes;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_and_footnotes() {
        let src = "[[volume:1]]\n# كتاب الطهارة\n[ص: ١]\nباب المياه\nالماء طهور.\n_____\n(١) انظر المجموع.\n(٢) وهو الصحيح.\n[ص: ٢]\n## فصل\nنص الصفحة الثانية\n[[volume:2]]\n[[page:1]]\nالجزء الثاني";
        let b = parse_marked_text(src, &ParseOptions::default());
        assert_eq!(b.volumes.len(), 2);
        let p1 = &b.volumes[0].pages;
        // Judul sebelum penanda halaman pertama menempel ke halaman 1
        assert_eq!(p1[0].label.as_deref(), Some("١"));
        assert!(p1[0].headings.iter().any(|h| h.title == "كتاب الطهارة"));
        assert_eq!(p1[0].footnotes.len(), 2);
        assert_eq!(p1[0].footnotes[0].marker.as_deref(), Some("(١)"));
        assert!(!p1[0].text.contains("انظر"));
        assert_eq!(p1[1].headings[0].level, 2);
        assert_eq!(b.volumes[1].number, 2);
        assert!(b.warnings.is_empty());
        assert_eq!(parse_number("١٢"), Some(12));
    }

    #[test]
    fn auto_pagination() {
        let text = "كلمة ".repeat(1000);
        let b = parse_marked_text(&text, &ParseOptions { auto_page_words: 300, ..Default::default() });
        assert!(b.volumes[0].pages.len() >= 3);
        assert!(!b.warnings.is_empty());
        // Teks asli utuh (hanya dipotong, tidak diubah)
        let joined: String = b.volumes[0].pages.iter().map(|p| p.text.replace(' ', "")).collect();
        assert_eq!(joined, text.replace(' ', ""));
    }

    #[test]
    fn heading_before_marker_goes_to_next_page() {
        let b = parse_marked_text("[ص: ١]\nنص\n## فصل\n[ص: ٢]\nنص ثان", &ParseOptions::default());
        let p = &b.volumes[0].pages;
        assert!(p[0].headings.is_empty());
        assert_eq!(p[1].headings[0].title, "فصل");
        assert!(p[1].text.starts_with("فصل"));
    }

    #[test]
    fn layers() {
        let src = "[[page:1]]\n[[matn]]\nقال المصنف\n[[sharh]]\nأقول\n";
        let b = parse_marked_text(src, &ParseOptions::default());
        let p = &b.volumes[0].pages[0];
        assert_eq!(p.layers.len(), 2);
        assert_eq!(p.layers[0].layer, "matn");
    }

    #[test]
    fn form_feed_pages() {
        let b = parse_marked_text("halaman satu\u{000C}halaman dua\u{000C}halaman tiga", &ParseOptions::default());
        assert_eq!(b.volumes[0].pages.len(), 3);
    }
}
