# Normalisasi & Analisis Bahasa Arab

Kode: `backend/crates/maktab-text` (dan `maktab-search/src/analyzer.rs`).

## Prinsip

1. **Teks asli tidak pernah diubah.** Semua normalisasi menghasilkan representasi
   turunan untuk indeks, dengan offset byte ke teks asli.
2. Satu fungsi analisis (`analyze`) dipakai oleh indexer **dan** highlighter, sehingga
   yang disorot selalu kata asli yang benar-benar cocok.
3. Normalisasi yang dapat mengubah makna (penyatuan huruf) **opsional** dan nonaktif
   secara bawaan; mode "Persis" tidak pernah menyamakan huruf.
4. **Tidak ada stopword yang dibuang.** من، في، على، لا، لم، إن، أن، إلا tetap diindeks.

## Lapisan representasi

| # | Representasi | Field indeks | Isi |
|---|---|---|---|
| 1 | Teks asli | (PostgreSQL `pages.text`, store `body`) | apa adanya |
| 2 | Unicode normalized | `body_exact`, `foot_exact` | NFKC (bentuk presentasi & ligatur diurai, urutan syaddah/harakat kanonik), huruf Latin kecil |
| 3 | Diacritic-insensitive | `body_norm`, `foot_norm`, `head_norm`, `title_norm`, `bridge_norm` | #2 tanpa harakat, tanwin, syaddah, sukun, alif khanjariyah, tanda mushaf, tatwil, ZWJ/ZWNJ; ٱ→ا; angka Arab-Indik/Persia → Latin; ی→ي, ک→ك |
| 4 | Letter normalized | (saat query, ekspansi regex pada #3) | أ إ آ ↔ ا; ى ↔ ي; ؤ ↔ و; ئ ↔ ي; ة ↔ ه — masing-masing dapat dipilih |
| 5 | Tokenized | semua | kata = huruf/angka + tanda kombinasi + tatwil; tanda baca (، ؛ ؟ …) memisah |
| 6 | Stem (opsional) | `body_stem` | light10: buang و + ال/وال/بال/كال/فال/لل; akhiran ها ان ات ون ين يه ية ه ي (setelah penyatuan huruf penuh) |
| 7 | Morfologi (eksperimental) | `body_root` | akar triliteral berbasis wazan; fallback ke stem |

Field tambahan `body_rev` menyimpan kata #3 terbalik untuk pencarian akhiran (`*التعليم`).

### Karakter yang diperlakukan sebagai diakritik

U+0610–U+061A, U+064B–U+065F, U+0670 (alif khanjariyah), U+06D6–U+06DC, U+06DF–U+06E4,
U+06E7–U+06E8, U+06EA–U+06ED, U+08CA–U+08E1, U+08E3–U+08FF. Tatwil U+0640.

### Ligatur

NFKC mengurai ﻻ → لا, ﷲ → الله, ﷺ → صلى الله عليه وسلم. Bila satu kata asli
terurai menjadi beberapa kata, setiap bagian mendapat posisi berurutan dengan offset
yang sama (kata asli), sehingga frasa tetap cocok dan highlight menyorot ligatur utuh.

## Penyatuan huruf saat query

Agar setiap kotak centang independen tanpa menggandakan indeks, kata query pada
mode tanpa harakat diubah menjadi regex atas field #3. Contoh (alif + ta marbutah):
`الصلاة` → `[اأإآ]لصل[اأإآ][ةه]`. Regex dievaluasi pada kamus term (FST) Tantivy,
juga di dalam frasa (`RegexPhraseQuery`).

**Kata bersambung (klitik)**: opsi untuk mencocokkan و/ف + ب/ك/ل di depan kata,
serta لل untuk kata ber-ال: `الصلاة` cocok dengan والصلاة، بالصلاة، للصلاة، فللصلاة.

## Mode pencocokan

| Mode | Field | Perilaku |
|---|---|---|
| `exact` | `*_exact` | Peka harakat & bentuk huruf. Opsi "abaikan tatwil" tetap tersedia (regex `ـ*`). |
| `normalized` (bawaan) | `*_norm` | Abaikan harakat & tatwil; penyatuan huruf & klitik opsional |
| `stem` | `body_stem` | Bentuk dasar (recall lebih tinggi, presisi lebih rendah) |
| `root` | `body_root` | Akar eksperimental. Query 3 huruf dianggap akar. |

## Ekstraksi akar (eksperimental)

Algoritme: buang proklitik/enklitik dengan **biaya** (ال، ة murah; huruf tunggal ك ب ل ف
و س mahal karena sering huruf akar), cocokkan kandidat dengan tabel wazan (فاعل، مفعول،
تفعيل، استفعال، افتعال، مفاعل …), pilih biaya terendah, seri → bentuk terpendek.

Teruji (unit test): كتب، كتاب، كاتب، مكتوب، مكتبة، الكتاب، والكتاب، كتابة، مكاتب → كتب;
استغفار/مستغفر → غفر; تعليم/معلوم → علم; اجتماع/الجامع → جمع.

Keterbatasan yang diketahui: kata berhuruf lemah (قال/يقول → قول), kata empat huruf asli,
nama & kata serapan. Integrasi analis morfologi berbasis kamus (mis. AlKhalil, CAMeL
Tools) dirancang sebagai pengganti field `body_root` tanpa mengubah API.

## Offset & Unicode

- Semua offset internal adalah **byte UTF-8**; batas token = batas kata, sehingga harakat
  tidak pernah terpisah dari huruf dasarnya (grapheme utuh).
- Konversi tersedia: byte↔code point, byte↔UTF-16 (`maktab_text::offsets`), batas
  grapheme (`floor_grapheme`, `ceil_grapheme`). Diuji termasuk surrogate pair (𝔸).
- API mengirim **fragmen teks** (bukan offset) ke frontend → tidak ada kesalahan
  konversi UTF-16 di JavaScript. Highlight pribadi pengguna memakai offset **code point**
  dan kutipannya diambil server dari teks asli.

## Pengujian

`cargo test -p maktab-text` (25 tes) dan `cargo test -p maktab-search` (34 tes)
mencakup: harakat, tatwil, alif khanjariyah, wasla, penyatuan huruf, ligatur, angka,
NFKC urutan syaddah, offset/UTF-16/grapheme, stem, akar, klitik, highlight teks asli,
frasa, NEAR berurutan/tidak, mode exact.
