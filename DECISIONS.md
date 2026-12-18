# Keputusan Proyek

Keputusan teknologi lengkap ada di `docs/TECHNOLOGY_DECISIONS.md` (TD-01…TD-16).
Keputusan desain/produk tambahan:

| Tanggal | Keputusan | Alasan |
|---|---|---|
| 2026-12-15 | Rekomendasi awal OpenSearch + Valkey **diganti** Tantivy embedded + cache in-process | Profil VPS kecil, kontrol penuh analyzer Arab & highlight; dicatat di TD-02/TD-05 |
| 2026-12-15 | Satu tabel `persons` untuk pengarang/muhaqqiq/editor/penerjemah | Tokoh sering berperan ganda; hindari duplikasi |
| 2026-12-15 | URL pembaca memakai **urutan digital** (`/page/{seq}`), label cetak ditampilkan | Label dapat berulang/nonnumerik; `seq` stabil & unik per edisi |
| 2026-12-15 | Penyatuan huruf nonaktif secara bawaan; mode exact tidak pernah menyatukan | Penyatuan dapat mengubah makna |
| 2026-12-15 | Status import bawaan = Draf | Tidak ada publikasi tanpa tinjauan |
| 2026-12-16 | Jumlah kemunculan dihitung hanya untuk hasil yang ditampilkan, diberi label | Menghitung untuk seluruh hasil mahal; tidak boleh menampilkan angka palsu |
| 2026-12-16 | Rate limit dapat dimatikan via env hanya untuk benchmark | Uji beban dari satu IP |
| 2026-12-16 | **Koleksi utama = `D:\db\maktabah.db` (SQLite Syamilah) dipakai langsung, baca-saja, tanpa impor** (keputusan pengguna) | Berkas 53 GB; sumber tidak boleh diubah. PostgreSQL tetap untuk akun, peran, pengaturan, data pengguna, audit, analitik. Lihat docs/SHAMELA_SOURCE.md |
| 2026-12-16 | Indeks pencarian **profil ramping** untuk koleksi Syamilah (pilihan pengguna) | Hanya field ternormalisasi, tanpa salinan teks. Uji 200 ribu halaman: 164 MB, ±2.750 hlm/detik → perkiraan ±9–11 GB untuk 13,7 juta halaman (disk D: tersisa 48 GB). Mode harakat persis/stem/akar belum tersedia |
| 2026-12-16 | Data contoh PostgreSQL tidak dipakai saat `SHAMELA_DB` aktif (tidak dihapus) | Pilihan pengguna "ganti total" |
| 2026-12-16 | Peningkat skor kedekatan dilewati bila semua kata sangat umum (df > 50 ribu) | Biaya ratusan ms pada koleksi besar; urutan tetap BM25 |
| 2026-12-16 | Faset tetap dihitung bersama hasil (dioptimalkan), bukan dipisah | Setelah optimasi biaya faset ±12–28 ms pada 100 ribu kecocokan; pemisahan dicatat di roadmap bila perlu |
