# Mesin Pencarian

Kode: `backend/crates/maktab-search`. Tantivy 0.27, ditanam dalam proses backend.

## Unit indeks

Satu dokumen = **segmen** = satu halaman (atau satu lapisan matan/syarah/hasyiah pada
halaman). `seg_id = page_id × 4 + layer`. Buku tidak pernah diindeks sebagai satu
dokumen besar. Setiap segmen membawa: id halaman/edisi/buku/jilid, urutan halaman,
id bab (termasuk leluhur), pengarang, kategori (termasuk induk), koleksi, bahasa,
mazhab, penerbit, muhaqqiq, tahun wafat & abad H, tahun terbit, status verifikasi,
**tingkat akses**, lapisan, judul/pengarang untuk pengurutan.

Frasa yang melewati batas halaman: field `bridge_norm` berisi 12 kata terakhir halaman
+ 12 kata pertama halaman berikutnya; hanya dicari bila opsi "lintas halaman" aktif.
Karena satu halaman = satu dokumen, kecocokan di badan dan jembatan dihitung sekali
(tidak ada duplikasi atau jumlah palsu); hasil semacam itu ditandai "Lintas halaman".
Jembatan tidak pernah melintasi edisi (dibangun per edisi).

## Bahasa query

| Sintaks | Arti |
|---|---|
| `a b` | AND implisit |
| `a AND b`, `a & b`, `a DAN b` | AND |
| `a OR b`, `a \| b`, `a ATAU b` | OR |
| `NOT a`, `-a`, `TANPA a` | pengecualian (harus ada klausa positif) |
| `( … )` | pengelompokan, kedalaman maks 8 |
| `"a b"`, `«a b»` | frasa persis (berurutan, berdampingan) |
| `"a b"~n` | frasa dengan slop n (≤ 20) |
| `a NEAR/n b` | maks n kata di antara a dan b, urutan bebas (n ≤ 20; `NEAR` = 5) |
| `a ONEAR/n b` | seperti NEAR tetapi a harus sebelum b |
| `ab*`, `*ab`, `*abc*` | awalan (≥2 huruf), akhiran (≥2), bagian kata (≥3) |
| `kata~` | toleransi salah ketik untuk kata itu |

Batas keamanan: 512 karakter, 32 kata, kedalaman 8, NEAR ≤ 20. Query yang salah
mengembalikan `400 invalid_query` dengan pesan dan posisi karakter.

**Definisi NEAR/n**: jumlah kata yang berada di antara kedua kata ≤ n. Diimplementasikan
sebagai gabungan `PhraseQuery` dengan offset eksplisit (0, k+1) untuk k = 0..n (dan
kebalikannya untuk NEAR tak berurutan) karena slop Tantivy bersifat semi-berurutan.

## Relevansi

BM25 (Tantivy) atas field mode aktif, ditambah klausa penambah skor yang **tidak**
mengubah himpunan hasil: kecocokan judul/nama pengarang (×0,6), judul bab (×0,4), dan
kedekatan kata untuk query multi-kata (frasa slop 4, ×1,5). Panjang dokumen ditangani
normalisasi BM25. Tidak ada pembobotan popularitas atau "otoritas" kitab.

## Pengurutan

`relevance` (bawaan), `title`, `author` (string fast field ternormalisasi), `death`
(tahun wafat H), `year` (tahun terbit), `position` (urutan halaman), `newest`.

## Penghitungan

- `segments`: jumlah segmen cocok (eksak, kolektor `Count`).
- `pages`, `books`, `authors`: dihitung eksak oleh kolektor faset dalam lintasan yang
  sama; jumlah halaman unik dibatasi 2 juta (lebih dari itu ditandai estimasi).
- `occurrences`: kemunculan dihitung dari teks asli **hanya untuk hasil yang ditampilkan**
  (diberi keterangan demikian di UI).

## Pagination

Offset maksimum 1.000 hasil (`MAX_OFFSET`); halaman lebih dalam ditolak dengan saran
mempersempit pencarian — mencegah deep pagination yang mahal.

## Highlight & cuplikan

Highlighter menganalisis ulang teks asli dengan analyzer mode aktif, mencocokkan AST
(kata/regex/fuzzy Damerau-Levenshtein, frasa berurutan dengan slop, NEAR), lalu memilih
jendela kata terpadat (±18 kata). Hasil berupa fragmen `{text, hl}` — dirender aman
sebagai teks oleh React. Pembaca menerima highlight seluruh halaman.

## Did you mean & autocomplete

- Saran ejaan: untuk setiap kata, term terdekat (jarak edit 1–2) dengan frekuensi
  dokumen jauh lebih tinggi (≥3×) di kamus `body_norm`.
- Autocomplete: awalan kamus term (urut frekuensi), judul & nama (pg_trgm),
  pencarian populer (≥2 kali, ada hasil), riwayat pengguna. Debounce 140 ms,
  permintaan usang dibatalkan, di-cache per cakupan akses.

## Filter & faset

Filter u64 (set/rentang) dan lapisan diterapkan sebagai klausa `Must`. Faset dihitung
untuk kategori, buku, pengarang, mazhab, bahasa, abad H, penerbit, muhaqqiq, koleksi,
status verifikasi. "Pencarian dalam hasil" = query sebelumnya digabung AND (`within`).

## Pengelolaan indeks

| Aksi | Cara |
|---|---|
| Index buku baru | otomatis setelah import (outbox) |
| Reindex satu buku/edisi | Admin → Buku → edisi → Reindex |
| Reindex satu kategori | Admin → Kategori → Reindex |
| Reindex seluruh koleksi | Admin → Indeks → Reindex (versi baru, zero-downtime) atau `maktab-server reindex` |
| Pause/resume/cancel | Admin → Pekerjaan latar |
| Integritas & perbaikan | Admin → Indeks → Periksa (& perbaiki) |
| Migrasi versi skema | naikkan `SCHEMA_VERSION` lalu reindex penuh |
