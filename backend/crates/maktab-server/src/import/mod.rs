//! Import buku: unggah → deteksi → pratinjau → pemetaan metadata →
//! konfirmasi → import (latar) → indexing → laporan. Rollback tersedia.

pub mod formats;
pub mod model;
pub mod text;

use crate::state::AppState;
use anyhow::{Context, bail};
use formats::Format;
use model::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Transaction};
use std::path::PathBuf;

/// Simpan berkas unggahan ke storage (nama berkas di disk = sha256, bukan
/// nama dari pengguna → tidak ada path traversal).
pub async fn store_upload(state: &AppState, filename: &str, bytes: &[u8], kind: &str, user: Option<i64>) -> anyhow::Result<(i64, String, PathBuf)> {
    let sha = hex::encode(Sha256::digest(bytes));
    let rel = format!("{kind}/{}/{}.bin", &sha[..2], sha);
    let full = state.cfg.storage_dir().join(&rel);
    if let Some(parent) = full.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    if !full.exists() {
        tokio::fs::write(&full, bytes).await?;
    }
    let safe_name: String = filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("berkas")
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect();
    let mime = mime_for(&safe_name);
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO source_files (kind, filename, mime, size_bytes, sha256, storage_path, created_by) VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id",
    )
    .bind(kind)
    .bind(&safe_name)
    .bind(mime)
    .bind(bytes.len() as i64)
    .bind(&sha)
    .bind(&rel)
    .bind(user)
    .fetch_one(&state.db)
    .await?;
    Ok((id, sha, full))
}

pub fn mime_for(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "pdf" => "application/pdf",
        "epub" => "application/epub+zip",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "json" => "application/json",
        "jsonl" | "ndjson" => "application/x-ndjson",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "xml" => "application/xml",
        "md" => "text/markdown",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "sqlite" | "db" => "application/vnd.sqlite3",
        _ => "text/plain",
    }
}

#[derive(sqlx::FromRow)]
struct ImportRow {
    format: String,
    options: Value,
    metadata: Value,
    storage_path: String,
    created_by: Option<i64>,
    sha256: String,
}

async fn load_import(state: &AppState, id: i64) -> anyhow::Result<ImportRow> {
    sqlx::query_as::<_, ImportRow>(
        "SELECT i.format, i.options, i.metadata, f.storage_path, i.created_by, f.sha256
         FROM import_jobs i JOIN source_files f ON f.id = i.source_file_id WHERE i.id = $1",
    )
    .bind(id)
    .fetch_one(&state.db)
    .await
    .context("import tidak ditemukan")
}

/// Parse ulang berkas impor (dijalankan di thread blocking).
pub async fn parse_import(state: &AppState, id: i64) -> anyhow::Result<(ParsedBook, String)> {
    let row = load_import(state, id).await?;
    let path = state.cfg.storage_dir().join(&row.storage_path);
    let opts: ParseOptions = serde_json::from_value(row.options.clone()).unwrap_or_default();
    let form_meta: ImportMeta = serde_json::from_value(row.metadata.clone()).unwrap_or_default();
    let format = Format::parse(&row.format).context("format tidak dikenal")?;
    let bytes = tokio::fs::read(&path).await?;
    let (mut book, enc) = tokio::task::spawn_blocking(move || formats::parse_file(&path, &bytes, format, &opts)).await??;
    book.meta.fill_from(&form_meta);
    Ok((book, enc))
}

/// Ringkasan pratinjau untuk wizard.
pub async fn build_preview(state: &AppState, id: i64) -> anyhow::Result<Value> {
    let row = load_import(state, id).await?;
    let (book, enc) = parse_import(state, id).await?;
    let mut warnings = book.warnings.clone();
    // Validasi struktur
    if book.page_count() == 0 {
        warnings.push("Tidak ada halaman yang terbaca.".into());
    }
    let empty = book.volumes.iter().flat_map(|v| &v.pages).filter(|p| p.text.trim().is_empty()).count();
    if empty > 0 {
        warnings.push(format!("{empty} halaman kosong."));
    }
    for v in &book.volumes {
        let mut labels = std::collections::HashMap::new();
        for p in &v.pages {
            if let Some(l) = &p.label {
                *labels.entry(l.clone()).or_insert(0) += 1;
            }
        }
        let dups: Vec<_> = labels.iter().filter(|(_, c)| **c > 1).map(|(l, _)| l.clone()).take(10).collect();
        if !dups.is_empty() {
            warnings.push(format!(
                "Jilid {}: label halaman berulang ({}) — disimpan apa adanya; urutan digital tetap unik.",
                v.number,
                dups.join(", ")
            ));
        }
    }
    // Deteksi duplikasi
    let dup_files: Vec<(i64, String)> = sqlx::query_as(
        "SELECT i.id, f.filename FROM import_jobs i JOIN source_files f ON f.id = i.source_file_id
         WHERE f.sha256 = $1 AND i.id <> $2 AND i.status = 'imported' LIMIT 5",
    )
    .bind(&row.sha256)
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    let mut duplicates = Vec::new();
    for (iid, name) in dup_files {
        duplicates.push(json!({ "kind": "same_file", "import_id": iid, "filename": name }));
    }
    if let Some(t) = &book.meta.title {
        let label = maktab_text::normalize::normalize_label(t);
        let same: Vec<(i64, String)> = sqlx::query_as("SELECT id, title FROM books WHERE search_label = $1 LIMIT 5")
            .bind(label)
            .fetch_all(&state.db)
            .await?;
        for (bid, title) in same {
            duplicates.push(json!({ "kind": "same_title", "book_id": bid, "title": title }));
        }
    }
    let sample: Vec<Value> = book
        .volumes
        .iter()
        .flat_map(|v| v.pages.iter().map(move |p| (v.number, p)))
        .take(3)
        .map(|(vn, p)| {
            json!({
                "volume": vn,
                "label": p.label,
                "text": p.text.chars().take(600).collect::<String>(),
                "footnotes": p.footnotes.iter().take(3).map(|f| json!({"marker": f.marker, "text": f.text.chars().take(200).collect::<String>()})).collect::<Vec<_>>(),
                "headings": p.headings,
            })
        })
        .collect();
    let headings: Vec<Value> = book
        .volumes
        .iter()
        .flat_map(|v| v.pages.iter().flat_map(move |p| p.headings.iter().map(move |h| json!({"volume": v.number, "page": p.label, "level": h.level, "title": h.title}))))
        .take(40)
        .collect();
    let text_sample: String = book.volumes.iter().flat_map(|v| &v.pages).take(5).map(|p| p.text.as_str()).collect();
    let preview = json!({
        "detected_meta": book.meta,
        "encoding": enc,
        "volumes": book.volumes.iter().map(|v| json!({"number": v.number, "label": v.label, "pages": v.pages.len()})).collect::<Vec<_>>(),
        "page_count": book.page_count(),
        "footnote_count": book.footnote_count(),
        "heading_count": book.heading_count(),
        "char_count": book.char_count(),
        "has_layers": book.has_layers(),
        "arabic_ratio": maktab_text::arabic::arabic_ratio(&text_sample),
        "sample_pages": sample,
        "headings": headings,
        "duplicates": duplicates,
    });
    sqlx::query("UPDATE import_jobs SET status = 'previewed', encoding = $2, preview = $3, warnings = $4, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(&enc)
        .bind(&preview)
        .bind(json!(warnings))
        .execute(&state.db)
        .await?;
    Ok(json!({ "preview": preview, "warnings": warnings }))
}

pub fn make_slug(text: &str, fallback: &str) -> String {
    let s = slug::slugify(text);
    let s: String = s.chars().take(60).collect::<String>().trim_matches('-').to_owned();
    if s.is_empty() { fallback.to_owned() } else { s }
}

async fn find_or_create_person(tx: &mut Transaction<'_, Postgres>, name: &str, death_h: Option<i32>) -> anyhow::Result<i64> {
    let name = name.trim();
    if let Some(id) = sqlx::query_scalar::<_, i64>("SELECT id FROM persons WHERE name = $1 OR name_ar = $1 LIMIT 1")
        .bind(name)
        .fetch_optional(&mut **tx)
        .await?
    {
        return Ok(id);
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO persons (slug, name, death_h, search_label) VALUES ('tmp-' || gen_random_uuid(), $1, $2, $3) RETURNING id",
    )
    .bind(name)
    .bind(death_h)
    .bind(maktab_text::normalize::normalize_label(name))
    .fetch_one(&mut **tx)
    .await?;
    sqlx::query("UPDATE persons SET slug = $2 WHERE id = $1")
        .bind(id)
        .bind(format!("{}-{id}", make_slug(name, "tokoh")))
        .execute(&mut **tx)
        .await?;
    Ok(id)
}

async fn resolve_language(tx: &mut Transaction<'_, Postgres>, code: Option<&str>, book: &ParsedBook) -> anyhow::Result<Option<i16>> {
    let code = match code {
        Some(c) => c.to_lowercase().chars().take(3).collect::<String>(),
        None => {
            let sample: String = book.volumes.iter().flat_map(|v| &v.pages).take(10).map(|p| p.text.as_str()).collect();
            if maktab_text::arabic::arabic_ratio(&sample) > 0.5 { "ar".into() } else { "id".into() }
        }
    };
    Ok(sqlx::query_scalar("SELECT id FROM languages WHERE code = $1").bind(code).fetch_optional(&mut **tx).await?)
}

pub fn checksum(text: &str, notes: &[ParsedFootnote]) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    for n in notes {
        h.update(b"\x1f");
        h.update(n.text.as_bytes());
    }
    hex::encode(h.finalize())
}

/// Tulis buku hasil parsing ke database dalam satu transaksi.
pub async fn commit_book(
    state: &AppState,
    book: &ParsedBook,
    source_file_id: Option<i64>,
    ctl: Option<&crate::jobs::JobCtl>,
) -> anyhow::Result<(i64, i64, Value)> {
    let m = &book.meta;
    let title = m.title.clone().filter(|t| !t.trim().is_empty()).context("Judul buku wajib diisi")?;
    if book.page_count() == 0 {
        bail!("Tidak ada halaman untuk diimpor");
    }
    let mut tx = state.db.begin().await?;
    let language_id = resolve_language(&mut tx, m.language.as_deref(), book).await?;
    let madhhab_id: Option<i16> = match &m.madhhab {
        Some(s) => sqlx::query_scalar("SELECT id FROM madhhabs WHERE slug = $1 OR name = $1").bind(s).fetch_optional(&mut *tx).await?,
        None => None,
    };
    let status = match m.status.as_deref() {
        Some("published") => "published",
        _ => "draft",
    };
    let verification = match m.verification.as_deref() {
        Some(v @ ("verified" | "in_review" | "ocr_unverified")) => v,
        _ => "unverified",
    };

    let book_id: i64 = match m.existing_book_id {
        Some(id) => {
            sqlx::query_scalar::<_, i64>("SELECT id FROM books WHERE id = $1").bind(id).fetch_one(&mut *tx).await.context("buku tujuan tidak ada")?
        }
        None => {
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO books (slug, title, alt_titles, short_title, transliteration, popular_name, description, field,
                                    language_id, madhhab_id, status, verification, access_level, rights, digital_source, search_label)
                 VALUES ('tmp-' || gen_random_uuid(), $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15) RETURNING id",
            )
            .bind(&title)
            .bind(&m.alt_titles)
            .bind(&m.short_title)
            .bind(&m.transliteration)
            .bind(&m.popular_name)
            .bind(&m.description)
            .bind(&m.field)
            .bind(language_id)
            .bind(madhhab_id)
            .bind(status)
            .bind(verification)
            .bind(m.access_level.unwrap_or(0).clamp(0, 2))
            .bind(&m.rights)
            .bind(&m.digital_source)
            .bind(maktab_text::normalize::normalize_label(&title))
            .fetch_one(&mut *tx)
            .await?;
            let base = m.transliteration.as_deref().unwrap_or(&title);
            sqlx::query("UPDATE books SET slug = $2 WHERE id = $1")
                .bind(id)
                .bind(format!("{}-{id}", make_slug(base, "kitab")))
                .execute(&mut *tx)
                .await?;
            for (i, a) in m.authors.iter().filter(|a| !a.trim().is_empty()).enumerate() {
                let pid = find_or_create_person(&mut tx, a, if i == 0 { m.author_death_h } else { None }).await?;
                sqlx::query("INSERT INTO book_authors (book_id, person_id, ord) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING")
                    .bind(id)
                    .bind(pid)
                    .bind(i as i16)
                    .execute(&mut *tx)
                    .await?;
            }
            if let Some(cat) = m.category.as_deref().filter(|c| !c.trim().is_empty()) {
                let cid: i64 = match sqlx::query_scalar::<_, i64>("SELECT id FROM categories WHERE slug = $1 OR name = $1 OR name_ar = $1 LIMIT 1")
                    .bind(cat)
                    .fetch_optional(&mut *tx)
                    .await?
                {
                    Some(c) => c,
                    None => {
                        let c: i64 = sqlx::query_scalar("INSERT INTO categories (slug, name) VALUES ('tmp-' || gen_random_uuid(), $1) RETURNING id")
                            .bind(cat)
                            .fetch_one(&mut *tx)
                            .await?;
                        sqlx::query("UPDATE categories SET slug = $2 WHERE id = $1").bind(c).bind(format!("{}-{c}", make_slug(cat, "kategori"))).execute(&mut *tx).await?;
                        c
                    }
                };
                sqlx::query("INSERT INTO book_categories (book_id, category_id) VALUES ($1,$2) ON CONFLICT DO NOTHING").bind(id).bind(cid).execute(&mut *tx).await?;
            }
            id
        }
    };

    let publisher_id: Option<i64> = match m.publisher.as_deref().filter(|p| !p.trim().is_empty()) {
        Some(p) => Some(match sqlx::query_scalar::<_, i64>("SELECT id FROM publishers WHERE name = $1").bind(p).fetch_optional(&mut *tx).await? {
            Some(id) => id,
            None => {
                let id: i64 = sqlx::query_scalar("INSERT INTO publishers (slug, name, city) VALUES ('tmp-' || gen_random_uuid(), $1, $2) RETURNING id")
                    .bind(p)
                    .bind(&m.place)
                    .fetch_one(&mut *tx)
                    .await?;
                sqlx::query("UPDATE publishers SET slug = $2 WHERE id = $1").bind(id).bind(format!("{}-{id}", make_slug(p, "penerbit"))).execute(&mut *tx).await?;
                id
            }
        }),
        None => None,
    };
    let n_editions: i64 = sqlx::query_scalar("SELECT count(*) FROM editions WHERE book_id = $1").bind(book_id).fetch_one(&mut *tx).await?;
    let label = m.edition_label.clone().unwrap_or_else(|| {
        let parts: Vec<String> = [m.publisher.clone(), m.place.clone(), m.year_ce.map(|y| y.to_string()), m.year_h.map(|y| format!("{y} H"))]
            .into_iter()
            .flatten()
            .collect();
        if parts.is_empty() { "Edisi digital".into() } else { parts.join(", ") }
    });
    let edition_id: i64 = sqlx::query_scalar(
        "INSERT INTO editions (book_id, slug, label, publisher_id, place, year_h, year_ce, printing, is_default, has_layers, verification, source_file_id, volume_count, page_count)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14) RETURNING id",
    )
    .bind(book_id)
    .bind(format!("e{}", n_editions + 1))
    .bind(&label)
    .bind(publisher_id)
    .bind(&m.place)
    .bind(m.year_h)
    .bind(m.year_ce)
    .bind(&m.printing)
    .bind(n_editions == 0)
    .bind(book.has_layers())
    .bind(verification)
    .bind(source_file_id)
    .bind(book.volumes.len() as i32)
    .bind(book.page_count() as i32)
    .fetch_one(&mut *tx)
    .await?;
    for (role, names) in [("muhaqqiq", &m.muhaqqiq), ("translator", &m.translators), ("editor", &m.editors)] {
        for (i, n) in names.iter().filter(|n| !n.trim().is_empty()).enumerate() {
            let pid = find_or_create_person(&mut tx, n, None).await?;
            sqlx::query("INSERT INTO edition_contributors (edition_id, person_id, role, ord) VALUES ($1,$2,$3,$4) ON CONFLICT DO NOTHING")
                .bind(edition_id)
                .bind(pid)
                .bind(role)
                .bind(i as i16)
                .execute(&mut *tx)
                .await?;
        }
    }

    // Jilid & halaman
    let mut seq = 0i32;
    let total_pages = book.page_count();
    let mut chapter_stack: Vec<(u8, i64)> = Vec::new();
    let mut chapter_ord = 0i32;
    let mut footnotes = 0usize;
    for v in &book.volumes {
        let volume_id: i64 = sqlx::query_scalar("INSERT INTO volumes (edition_id, number, label, page_count) VALUES ($1,$2,$3,$4) RETURNING id")
            .bind(edition_id)
            .bind(v.number)
            .bind(&v.label)
            .bind(v.pages.len() as i32)
            .fetch_one(&mut *tx)
            .await?;
        for chunk in v.pages.chunks(1000) {
            if let Some(c) = ctl {
                c.checkpoint(seq as f32 / total_pages.max(1) as f32 * 0.9, &format!("Menyimpan halaman {seq}/{total_pages}")).await?;
            }
            let n = chunk.len();
            let seqs: Vec<i32> = (0..n as i32).map(|i| seq + 1 + i).collect();
            let printed: Vec<Option<i32>> = chunk.iter().map(|p| p.label.as_deref().and_then(text::parse_number)).collect();
            let labels: Vec<Option<String>> = chunk.iter().map(|p| p.label.clone()).collect();
            let pdfs: Vec<Option<i32>> = chunk.iter().map(|p| p.pdf_page).collect();
            let kinds: Vec<&str> = chunk.iter().map(|p| if p.label.is_none() { "unnumbered" } else { "body" }).collect();
            let texts: Vec<&str> = chunk.iter().map(|p| p.text.as_str()).collect();
            let counts: Vec<i32> = chunk.iter().map(|p| p.text.chars().count() as i32).collect();
            let sums: Vec<String> = chunk.iter().map(|p| checksum(&p.text, &p.footnotes)).collect();
            let ids: Vec<(i64, i32)> = sqlx::query_as(
                "INSERT INTO pages (edition_id, volume_id, seq, printed_no, label, pdf_page, kind, text, char_count, checksum)
                 SELECT $1, $2, * FROM UNNEST($3::int[], $4::int[], $5::text[], $6::int[], $7::text[], $8::text[], $9::int[], $10::text[])
                 RETURNING id, seq",
            )
            .bind(edition_id)
            .bind(volume_id)
            .bind(&seqs)
            .bind(&printed)
            .bind(&labels)
            .bind(&pdfs)
            .bind(&kinds)
            .bind(&texts)
            .bind(&counts)
            .bind(&sums)
            .fetch_all(&mut *tx)
            .await?;
            let by_seq: std::collections::HashMap<i32, i64> = ids.into_iter().map(|(id, s)| (s, id)).collect();
            let mut f_page = Vec::new();
            let mut f_ord = Vec::new();
            let mut f_marker: Vec<Option<String>> = Vec::new();
            let mut f_text = Vec::new();
            let mut s_page = Vec::new();
            let mut s_layer = Vec::new();
            let mut s_ord = Vec::new();
            let mut s_text = Vec::new();
            for (i, p) in chunk.iter().enumerate() {
                let page_id = by_seq[&seqs[i]];
                for h in &p.headings {
                    let level = h.level.clamp(1, 6);
                    while chapter_stack.last().is_some_and(|(l, _)| *l >= level) {
                        chapter_stack.pop();
                    }
                    let parent = chapter_stack.last().map(|(_, id)| *id);
                    let path: Vec<i64> = chapter_stack.iter().map(|(_, id)| *id).collect();
                    chapter_ord += 1;
                    let cid: i64 = sqlx::query_scalar(
                        "INSERT INTO chapters (edition_id, parent_id, title, level, ord, start_page_id, path) VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id",
                    )
                    .bind(edition_id)
                    .bind(parent)
                    .bind(&h.title)
                    .bind(level as i16)
                    .bind(chapter_ord)
                    .bind(page_id)
                    .bind(&path)
                    .fetch_one(&mut *tx)
                    .await?;
                    chapter_stack.push((level, cid));
                }
                if let Some((_, cid)) = chapter_stack.last() {
                    sqlx::query("UPDATE pages SET chapter_id = $2 WHERE id = $1").bind(page_id).bind(cid).execute(&mut *tx).await?;
                }
                for (k, f) in p.footnotes.iter().enumerate() {
                    f_page.push(page_id);
                    f_ord.push(k as i32 + 1);
                    f_marker.push(f.marker.clone());
                    f_text.push(f.text.clone());
                }
                for (k, l) in p.layers.iter().enumerate() {
                    let layer = match l.layer.as_str() {
                        "matn" => 1i16,
                        "sharh" => 2,
                        "hashiya" => 3,
                        _ => continue,
                    };
                    s_page.push(page_id);
                    s_layer.push(layer);
                    s_ord.push(k as i32);
                    s_text.push(l.text.clone());
                }
            }
            footnotes += f_page.len();
            if !f_page.is_empty() {
                sqlx::query("INSERT INTO footnotes (page_id, ord, marker, text) SELECT * FROM UNNEST($1::bigint[], $2::int[], $3::text[], $4::text[])")
                    .bind(&f_page)
                    .bind(&f_ord)
                    .bind(&f_marker)
                    .bind(&f_text)
                    .execute(&mut *tx)
                    .await?;
            }
            if !s_page.is_empty() {
                sqlx::query("INSERT INTO text_segments (page_id, layer, ord, text) SELECT * FROM UNNEST($1::bigint[], $2::smallint[], $3::int[], $4::text[])")
                    .bind(&s_page)
                    .bind(&s_layer)
                    .bind(&s_ord)
                    .bind(&s_text)
                    .execute(&mut *tx)
                    .await?;
            }
            seq += n as i32;
        }
    }
    sqlx::query("INSERT INTO index_outbox (edition_id, op) VALUES ($1, 'upsert')").bind(edition_id).execute(&mut *tx).await?;
    tx.commit().await?;
    state.caches.invalidate_library();
    let stats = json!({
        "book_id": book_id,
        "edition_id": edition_id,
        "volumes": book.volumes.len(),
        "pages": seq,
        "chapters": chapter_ord,
        "footnotes": footnotes,
        "characters": book.char_count(),
    });
    Ok((book_id, edition_id, stats))
}

/// Pekerjaan latar: import → simpan → outbox indexing.
pub async fn run_import(state: &AppState, ctl: &crate::jobs::JobCtl, import_id: i64) -> anyhow::Result<Value> {
    sqlx::query("UPDATE import_jobs SET status = 'importing', updated_at = now() WHERE id = $1").bind(import_id).execute(&state.db).await?;
    let result = async {
        ctl.checkpoint(0.02, "Membaca berkas").await?;
        let (book, _) = parse_import(state, import_id).await?;
        let row = load_import(state, import_id).await?;
        let src: Option<i64> = sqlx::query_scalar("SELECT source_file_id FROM import_jobs WHERE id = $1").bind(import_id).fetch_one(&state.db).await?;
        let (book_id, edition_id, stats) = commit_book(state, &book, src, Some(ctl)).await?;
        crate::auth::audit(state, row.created_by, "import", "edition", edition_id, stats.clone()).await;
        anyhow::Ok((book_id, edition_id, stats))
    }
    .await;
    match result {
        Ok((book_id, edition_id, stats)) => {
            sqlx::query("UPDATE import_jobs SET status = 'imported', book_id = $2, edition_id = $3, stats = $4, error = NULL, updated_at = now() WHERE id = $1")
                .bind(import_id)
                .bind(book_id)
                .bind(edition_id)
                .bind(&stats)
                .execute(&state.db)
                .await?;
            Ok(stats)
        }
        Err(e) => {
            sqlx::query("UPDATE import_jobs SET status = 'failed', error = $2, updated_at = now() WHERE id = $1")
                .bind(import_id)
                .bind(format!("{e:#}"))
                .execute(&state.db)
                .await?;
            Err(e)
        }
    }
}

/// Batalkan hasil import: hapus edisi (dan buku bila tidak memiliki edisi lain).
pub async fn rollback_import(state: &AppState, import_id: i64, actor: Option<i64>) -> anyhow::Result<Value> {
    let (status, book_id, edition_id): (String, Option<i64>, Option<i64>) =
        sqlx::query_as("SELECT status, book_id, edition_id FROM import_jobs WHERE id = $1").bind(import_id).fetch_one(&state.db).await?;
    if status != "imported" {
        bail!("Hanya import yang berhasil yang dapat di-rollback");
    }
    let mut tx = state.db.begin().await?;
    let mut removed_book = false;
    if let Some(eid) = edition_id {
        sqlx::query("DELETE FROM editions WHERE id = $1").bind(eid).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO index_outbox (edition_id, op) VALUES ($1, 'delete')").bind(eid).execute(&mut *tx).await?;
    }
    if let Some(bid) = book_id {
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM editions WHERE book_id = $1").bind(bid).fetch_one(&mut *tx).await?;
        if left == 0 {
            sqlx::query("DELETE FROM books WHERE id = $1").bind(bid).execute(&mut *tx).await?;
            removed_book = true;
        }
    }
    sqlx::query("UPDATE import_jobs SET status = 'rolled_back', updated_at = now() WHERE id = $1").bind(import_id).execute(&mut *tx).await?;
    tx.commit().await?;
    state.caches.invalidate_library();
    let r = json!({ "edition_id": edition_id, "book_removed": removed_book });
    crate::auth::audit(state, actor, "import.rollback", "import", import_id, r.clone()).await;
    Ok(r)
}
