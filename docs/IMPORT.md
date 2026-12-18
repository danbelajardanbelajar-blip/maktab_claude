# Import Data

## Alur wizard (Admin → Import & ekspor)

1. Unggah (drag & drop, beberapa berkas sekaligus)
2. Deteksi format (magic bytes, lalu ekstensi) dan encoding (BOM → UTF-8 → tebakan chardetng, mis. Windows-1256)
3. Pratinjau: jilid, halaman, judul bab, catatan kaki, contoh halaman
4. Pemetaan metadata (formulir mengalahkan metadata dari berkas)
5. Validasi struktur (halaman kosong, label berulang, nomor jilid ganda)
6. Deteksi duplikasi (berkas identik via SHA-256, judul sama via label ternormalisasi)
7. Konfirmasi → pekerjaan latar `import` (antrean, dapat dipantau)
8. Penyimpanan transaksional (batch `UNNEST`) + outbox → indexing otomatis
9. Laporan (jilid, halaman, bab, catatan kaki, karakter) + **Rollback**

Status bawaan setelah import: **Draf** (hanya editor). Teks OCR dapat ditandai
`ocr_unverified` dan tidak pernah otomatis menjadi "terverifikasi".

## Format teks bertanda (TXT / Markdown)

```
# Judul bab tingkat 1           (## … ###### untuk tingkat lebih dalam, atau [[h2:Judul]])
[[volume:1]]                    (atau [ج: ١])
[ص: ١]                          (atau [[page:12]], --- page 12 ---, karakter form feed)
teks halaman…
_____                           (≥5 garis bawah: mulai catatan kaki)
(١) catatan kaki pertama
(٢) catatan kaki kedua
[[matn]] / [[sharh]] / [[hashiya]] / [[body]]   (lapisan teks, opsional)
```

Judul yang berada tepat sebelum penanda halaman dimasukkan ke halaman berikutnya.
Tanpa penanda halaman, teks dipecah menjadi halaman digital ±350 kata (dapat diatur)
pada batas paragraf/kalimat terdekat, tanpa nomor cetak, dan diberi peringatan.

## JSON / JSONL

```json
{"metadata": {"title": "…", "authors": ["…"], "language": "ar"},
 "volumes": [{"number": 1, "label": "الجزء الأول",
   "pages": [{"label": "١", "text": "…", "pdf_page": 3,
              "footnotes": [{"marker": "(١)", "text": "…"}],
              "headings": [{"level": 1, "title": "…"}],
              "layers": [{"layer": "matn", "text": "…"}]}]}]}
```

JSONL: baris pertama `{"type":"metadata", …}`, lalu `{"type":"page","volume":1,"label":"…","text":"…",…}`
per baris. Ekspor JSONL MAKTAB dapat diimpor kembali (round-trip).

Kunci metadata: `title, alt_titles, short_title, transliteration, popular_name, authors,
author_death_h, language, category, madhhab, field, description, edition_label,
publisher, place, year_h, year_ce, printing, muhaqqiq, translators, editors, rights,
digital_source, status, access_level, existing_book_id, verification`.
`existing_book_id` menambahkan **edisi baru** ke buku yang sudah ada.

## Format lain

| Format | Pemetaan |
|---|---|
| CSV/TSV | header wajib; kolom `text` (+ `volume`, `page`, `heading`, `heading_level`, `footnotes`); sel multi-baris didukung |
| HTML/XHTML | tag dibuang (tidak dirender); `h1–h6` → bab; `epub:type="pagebreak"`/`role="doc-pagebreak"`/`<hr class="page">` → halaman; script/style dibuang |
| XML/TEI | `<pb n="…"/>` → halaman, `<head>` → bab (tingkat = kedalaman `<div>`), `<note>` → catatan kaki. DOCTYPE/ENTITY ditolak (XXE) |
| DOCX | gaya Heading N/Judul N/Title → bab; `w:br type=page` → halaman; `footnotes.xml` → catatan kaki halaman tempat rujukan |
| EPUB | OPF (judul, pencipta, bahasa, penerbit) + spine berurutan → HTML |
| PDF berbasis teks | `pdftotext -layout` (poppler); form feed → halaman; `pdf_page` diisi. PDF pindaian ditolak dengan saran OCR |
| SQLite | dibuka read-only; pemetaan `table, text_column, volume_column, page_column, footnote_column, heading_column, order_by` (identifier divalidasi) |

## Keamanan unggahan

Batas ukuran `MAX_UPLOAD_MB` (bawaan 200 MB) + batas body Caddy; nama berkas di disk =
SHA-256 (tanpa path traversal); ZIP dibatasi 5.000 entri, 64 MB per entri, 512 MB total
(zip bomb); entri ZIP tidak pernah ditulis ke disk; tidak ada kode dari berkas yang
dieksekusi; HTML tidak pernah dirender; parsing berjalan di thread blocking terpisah.

## Import massal

- UI: unggah banyak berkas sekaligus (satu import job per berkas).
- CLI (server): `maktab-server import <berkas> [meta.json] [--publish]` — dipakai untuk
  dataset contoh dan benchmark (`bench/import_bench.sh`).

## Rollback & ekspor

Rollback menghapus edisi hasil import (dan bukunya bila tak ada edisi lain) serta
indeksnya, tercatat di audit log. Ekspor per edisi: Admin → Buku → edisi → JSONL/TXT.
