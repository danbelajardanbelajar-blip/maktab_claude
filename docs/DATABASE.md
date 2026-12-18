# Database

PostgreSQL 18. Migrasi: `backend/crates/maktab-server/migrations/` (dijalankan
otomatis saat backend start, atau `maktab-server migrate`). Ekstensi: `pg_trgm`.

## Entitas

| Kelompok | Tabel |
|---|---|
| Referensi | `languages`, `madhhabs`, `categories` (hierarki `parent_id`), `tags`, `publishers` |
| Tokoh | `persons` — satu tabel untuk pengarang, muhaqqiq, editor, penerjemah |
| Buku | `books`, `book_authors` (berurutan), `book_categories`, `book_tags` |
| Edisi | `editions` (penerbit, tempat, tahun H/M, cetakan, ISBN, default, verifikasi, PDF), `edition_contributors(role: muhaqqiq/editor/translator)` |
| Struktur | `volumes`, `chapters` (hierarki: `parent_id`, `level`, `ord`, `path[]`, `start_page_id`), `pages`, `footnotes`, `text_segments` (matan/syarah/hasyiah) |
| Riwayat teks | `page_revisions` (teks + catatan kaki sebelumnya, editor, catatan) |
| Berkas | `source_files` (sha256, path penyimpanan; nama disk = hash) |
| Pengguna | `users`, `roles`, `permissions`, `role_permissions`, `sessions` (hash token, CSRF) |
| Fitur pengguna | `bookmarks`, `notes`, `highlights` (offset code point), `reading_history`, `saved_searches`, `collections` (+ `collection_books`; `owner_id NULL` = kurasi publik) |
| Analitik | `search_log` (juga riwayat pencarian bila `user_id` terisi) |
| Operasional | `import_jobs`, `jobs` (antrean umum + dead letter `status='dead'`), `index_outbox`, `index_versions`, `edition_index_state`, `audit_logs`, `app_settings` |

Paragraf diturunkan dari baris baru dalam `pages.text`; bagian (section) = bab
bertingkat (`chapters.level`).

## Penomoran halaman

| Kolom | Arti |
|---|---|
| `pages.id` | ID internal stabil |
| `pages.seq` | urutan digital dalam edisi (1..n, unik per edisi) |
| `pages.printed_no` | nomor halaman cetak numerik (null bila nonnumerik/tanpa nomor) |
| `pages.label` | label asli persis ("١٢", "ح", "xii") — boleh berulang |
| `volumes.number` | nomor jilid |
| `pages.pdf_page` | nomor halaman PDF bila ada |
| `pages.kind` | front / body / back / unnumbered |

Nomor halaman dari edisi berbeda tidak pernah tercampur karena setiap halaman milik
tepat satu edisi, dan semua rujukan (URL, kutipan, hasil pencarian) menyertakan edisi.

## Indeks penting

`pages(edition_id, seq)` unik; `pages(volume_id, seq)`; `pages(edition_id, volume_id, label)`;
GIN trigram pada `books.search_label` dan `persons.search_label`; `search_log(created_at)`,
`search_log(query_norm)`; `jobs(priority, run_at) WHERE status='queued'`;
`jobs(dedupe_key)` unik parsial untuk pekerjaan aktif; `chapters(edition_id, ord)`.

## Catatan operasional

- `search_label` adalah turunan ternormalisasi (judul/nama) untuk autocomplete; tidak
  memengaruhi teks asli.
- Batch insert import memakai `UNNEST` per 1.000 halaman dalam satu transaksi.
- Pertumbuhan besar: partisi `pages` (hash `edition_id`) dan `search_log` (per bulan)
  disarankan di atas ±50 juta baris; autovacuum default memadai pada skala uji.
