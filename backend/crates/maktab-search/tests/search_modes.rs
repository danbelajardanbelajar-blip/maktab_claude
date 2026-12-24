//! Uji integrasi mesin pencarian pada indeks di memori.

use maktab_search::engine::SearchRequest;
use maktab_search::options::{LetterFolds, MatchMode, SearchOptions, SortBy, SortOrder};
use maktab_search::query::parse;
use maktab_search::{Filters, SearchEngine, SegmentDoc};

fn doc(seg: u64, book: u64, edition: u64, seq: u64, body: &str) -> SegmentDoc {
    SegmentDoc {
        seg_id: seg,
        page_id: seg,
        edition_id: edition,
        book_id: book,
        volume_id: edition * 100 + 1,
        volume_no: 1,
        page_seq: seq,
        author_ids: vec![book * 10],
        category_ids: vec![1],
        language_id: 1,
        access: 0,
        title_sort: format!("كتاب {book}"),
        title_text: format!("كتاب {book}"),
        body: body.to_owned(),
        ..Default::default()
    }
}

fn engine() -> SearchEngine {
    let e = SearchEngine::in_memory().unwrap();
    let mut docs = vec![
        doc(1, 1, 11, 1, "قَالَ الإِمَامُ النَّوَوِيُّ: تُسْتَحَبُّ صَلَاةُ الحَاجَةِ، وَأَمَّا الصَّلَاةُ المَكْتُوبَةُ وَاجِبَةٌ عَلَى الصَّحِيحِ."),
        doc(2, 1, 11, 2, "وأما تداخل النيات في العبادات فمسألة مشهورة. النية شرط في صحة الصلاة عند الجمهور."),
        doc(3, 2, 21, 1, "باب الجمع بين الصلاتين في السفر والمطر، وفيه أقوال للعلماء."),
        doc(4, 2, 21, 2, "مسألة: بيع العينة حرام عند الجمهور، وأجازه الشافعي في الظاهر. البيع مشروع، التجارة كذلك."),
        doc(5, 3, 31, 1, "Pendidikan Islam multikultural menekankan nilai toleransi. Pendidikan Islam harus inklusif."),
        doc(6, 3, 31, 2, "Konsep pendidikan multikultural dalam perspektif hukum transaksi dan zakat."),
        doc(7, 4, 41, 1, "إسلام المرء وإيمانه، قال الامام أحمد قال: الطهارة بالماء شرط، والوضوء من الطهارة."),
        doc(8, 4, 41, 2, "صلاة الجمعة واجبة، وأما الصلاة في غير الجمعة فلها أحكام. التعليم والتعلم من العلم."),
        doc(9, 5, 51, 1, "مكتبة كبيرة فيها كتاب وكاتب ومكتوب، وكتب العلماء كثيرة."),
    ];
    // Edisi kedua buku 1 dengan nomor halaman sama: tidak boleh tercampur.
    docs.push(doc(10, 1, 12, 1, "قال الإمام النووي في المجموع: صلاة الحاجة مستحبة."));
    docs[9].foot = "(١) انظر: روضة الطالبين، على الصحيح من المذهب.".into();
    e.add(&docs).unwrap();
    e.commit().unwrap();
    e
}

fn req(q: &str, opts: SearchOptions) -> SearchRequest {
    SearchRequest {
        query: parse(q).unwrap(),
        within: vec![],
        options: opts,
        filters: Filters::default(),
        access: vec![0],
        sort: SortBy::Relevance,
        order: SortOrder::Asc,
        offset: 0,
        limit: 20,
        facets: true,
        snippet_words: 12,
    }
}

fn segs(e: &SearchEngine, q: &str, opts: SearchOptions) -> Vec<u64> {
    let mut v: Vec<u64> = e.search(&req(q, opts)).unwrap().hits.iter().map(|h| h.seg_id).collect();
    v.sort_unstable();
    v
}

fn d() -> SearchOptions {
    SearchOptions::default()
}

#[test]
fn diacritic_insensitive_both_directions() {
    let e = engine();
    // tanpa harakat menemukan teks berharakat
    assert!(segs(&e, "الصلاة", d()).contains(&1));
    // berharakat menemukan teks tanpa harakat (mode normalisasi)
    assert!(segs(&e, "الصَّلَاةُ", d()).contains(&2));
}

#[test]
fn exact_mode_is_diacritic_sensitive() {
    let e = engine();
    let o = SearchOptions { mode: MatchMode::Exact, ..d() };
    assert_eq!(segs(&e, "الصَّلَاةُ", o.clone()), vec![1]);
    assert!(!segs(&e, "الصلاة", o).contains(&1));
}

#[test]
fn phrase_search() {
    let e = engine();
    assert_eq!(segs(&e, "\"صلاة الحاجة\"", d()), vec![1, 10]);
    assert_eq!(segs(&e, "\"تداخل النيات\"", d()), vec![2]);
    assert_eq!(segs(&e, "\"الجمع بين الصلاتين\"", d()), vec![3]);
    assert_eq!(segs(&e, "\"بيع العينة\"", d()), vec![4]);
    assert_eq!(segs(&e, "\"الحاجة صلاة\"", d()), Vec::<u64>::new());
    assert_eq!(segs(&e, "\"pendidikan multikultural\"", d()), vec![6]);
    assert_eq!(segs(&e, "\"pendidikan Islam multikultural\"", d()), vec![5]);
}

#[test]
fn phrase_in_footnote_and_scope() {
    let e = engine();
    assert_eq!(segs(&e, "\"على الصحيح\"", d()), vec![1, 10]);
    let body_only = SearchOptions { in_footnotes: false, ..d() };
    assert_eq!(segs(&e, "\"على الصحيح\"", body_only), vec![1]);
    let r = e.search(&req("\"على الصحيح\"", d())).unwrap();
    let h10 = r.hits.iter().find(|h| h.seg_id == 10).unwrap();
    assert!(h10.foot_snippet.is_some());
}

#[test]
fn boolean_search() {
    let e = engine();
    assert_eq!(segs(&e, "الصلاة AND النية", d()), vec![2]);
    assert_eq!(segs(&e, "البيع OR التجارة", d()), vec![4]);
    let not = segs(&e, "الصلاة NOT الجمعة", d());
    assert!(not.contains(&1) && not.contains(&2) && !not.contains(&8));
    assert_eq!(segs(&e, "(الطهارة OR الوضوء) AND بالماء", d()), vec![7]);
}

#[test]
fn proximity_search() {
    let e = engine();
    // "النية شرط في صحة الصلاة": 3 kata di antara
    assert_eq!(segs(&e, "الصلاة NEAR/3 النية", d()), vec![2]);
    assert!(segs(&e, "الصلاة NEAR/2 النية", d()).is_empty());
    assert!(segs(&e, "الصلاة ONEAR/3 النية", d()).is_empty());
    assert_eq!(segs(&e, "النية ONEAR/3 الصلاة", d()), vec![2]);
}

/// Batas tepat NEAR tak berurutan pada kedua arah (validasi optimasi slop).
#[test]
fn near_boundaries_both_directions() {
    let e = SearchEngine::in_memory().unwrap();
    // a x x x b  (3 kata di antara, maju)  |  b x x a (2 kata di antara, mundur)
    e.add(&[doc(1, 1, 1, 1, "الف ك ك ك باء"), doc(2, 2, 2, 1, "باء ك ك الف"), doc(3, 3, 3, 1, "الف باء"), doc(4, 4, 4, 1, "باء الف")]).unwrap();
    e.commit().unwrap();
    assert_eq!(segs(&e, "الف NEAR/3 باء", d()), vec![1, 2, 3, 4]);
    assert_eq!(segs(&e, "الف NEAR/2 باء", d()), vec![2, 3, 4]);
    assert_eq!(segs(&e, "الف NEAR/1 باء", d()), vec![3, 4]);
    assert_eq!(segs(&e, "الف NEAR/0 باء", d()), vec![3, 4]);
    assert_eq!(segs(&e, "باء NEAR/2 الف", d()), vec![2, 3, 4]);
    assert_eq!(segs(&e, "الف ONEAR/3 باء", d()), vec![1, 3]);
    assert_eq!(segs(&e, "باء ONEAR/2 الف", d()), vec![2, 4]);
}

#[test]
fn wildcard_search() {
    let e = engine();
    assert_eq!(segs(&e, "التعل*", d()), vec![8]);
    assert_eq!(segs(&e, "*تعليم", d()), vec![8]);
    assert!(segs(&e, "*كتو*", d()).contains(&9));
}

#[test]
fn letter_folding_is_optional() {
    let e = engine();
    assert!(!segs(&e, "الإمام", d()).contains(&7));
    let o = SearchOptions { folds: LetterFolds { alif: true, ..Default::default() }, ..d() };
    let r = segs(&e, "الإمام", o);
    assert!(r.contains(&7) && r.contains(&1));
    let o = SearchOptions { folds: LetterFolds { alif_maqsura: true, ..Default::default() }, ..d() };
    assert!(segs(&e, "علي", o).contains(&1));
}

#[test]
fn clitics_option() {
    let e = engine();
    assert!(!segs(&e, "الطهارة", d()).is_empty());
    assert!(!segs(&e, "الماء", d()).contains(&7));
    let o = SearchOptions { attached_clitics: true, ..d() };
    assert!(segs(&e, "الماء", o).contains(&7));
}

#[test]
fn root_mode_experimental() {
    let e = engine();
    let o = SearchOptions { mode: MatchMode::Root, ..d() };
    // المكتوبة (halaman 1) dan مكتبة/كتاب/كاتب/مكتوب (halaman 9) berakar كتب
    assert_eq!(segs(&e, "كتب", o), vec![1, 9]);
}

#[test]
fn fuzzy_is_opt_in() {
    let e = engine();
    assert!(segs(&e, "pendidkan", d()).is_empty());
    let o = SearchOptions { fuzzy: true, ..d() };
    assert!(segs(&e, "pendidkan", o).contains(&5));
    let dym = e.did_you_mean(&parse("pendidkan").unwrap()).unwrap();
    assert!(dym.is_some());
}

#[test]
fn filters_and_editions_are_separate() {
    let e = engine();
    let mut r = req("\"صلاة الحاجة\"", d());
    r.filters.edition_ids = vec![12];
    let hits = e.search(&r).unwrap().hits;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].edition_id, 12);
    assert_eq!(hits[0].page_seq, 1);
}

#[test]
fn access_control_hides_restricted() {
    let e = engine();
    let mut r = req("الصلاة", d());
    r.access = vec![];
    assert_eq!(e.search(&r).unwrap().total_segments, 0);
}

#[test]
fn facets_and_counts() {
    let e = engine();
    let r = e.search(&req("الصلاة", d())).unwrap();
    let f = r.facets.unwrap();
    assert!(f.distinct_books >= 2);
    assert_eq!(f.distinct_pages, r.total_segments);
    assert!(r.hits.iter().all(|h| h.occurrences >= 1));
}

#[test]
fn facet_counts_match_hits_exactly() {
    // Faset dihitung per rangkaian edisi; hasilnya harus sama persis dengan
    // menghitung setiap hit satu per satu.
    let e = engine();
    for q in ["الصلاة", "النية", "صلاة"] {
        let mut r = req(q, d());
        r.limit = 1000;
        let res = e.search(&r).unwrap();
        let mut by_book: std::collections::BTreeMap<u64, u64> = Default::default();
        for h in &res.hits {
            *by_book.entry(h.book_id).or_default() += 1;
        }
        let f = res.facets.unwrap();
        let mut got: Vec<(u64, u64)> = f.counts["book_id"].clone();
        got.sort();
        assert_eq!(got, by_book.into_iter().collect::<Vec<_>>(), "query {q}");
        assert_eq!(f.counts["book_id"].iter().map(|x| x.1).sum::<u64>() as usize, res.total_segments);
    }
}

#[test]
fn highlight_is_on_original_text() {
    let e = engine();
    let r = e.search(&req("الصلاة", d())).unwrap();
    let h = r.hits.iter().find(|h| h.seg_id == 1).unwrap();
    let frags = &h.snippet.as_ref().unwrap().fragments;
    let hl: Vec<&str> = frags.iter().filter(|f| f.hl).map(|f| f.text.as_str()).collect();
    assert_eq!(hl, vec!["الصَّلَاةُ"]);
}

#[test]
fn search_within_results() {
    let e = engine();
    let mut r = req("الصلاة", d());
    r.within = vec![parse("النية").unwrap()];
    let segs: Vec<u64> = e.search(&r).unwrap().hits.iter().map(|h| h.seg_id).collect();
    assert_eq!(segs, vec![2]);
}

#[test]
fn term_completions() {
    let e = engine();
    let c = e.term_completions("الصل", 5).unwrap();
    assert!(c.iter().any(|t| t.term == "الصلاة"));
}

#[test]
fn delete_edition_removes_only_that_edition() {
    let e = engine();
    e.delete_edition(12).unwrap();
    e.commit().unwrap();
    assert_eq!(segs(&e, "\"صلاة الحاجة\"", d()), vec![1]);
    assert_eq!(e.count_edition(11).unwrap(), 2);
}

/// Indeks ramping (koleksi besar, teks dibaca dari sumber): hanya mode Normal,
/// tidak menyimpan teks; cuplikan diisi dari teks sumber.
#[test]
fn lean_profile_searches_and_fills_snippets() {
    let e = SearchEngine::in_memory_lean().unwrap();
    let texts = [
        (1u64, "وأما تداخل النيات في العبادات فمسألة مشهورة. النية شرط في صحة الصلاة."),
        (2u64, "باب الجمع بين الصلاتين في السفر والمطر."),
    ];
    let docs: Vec<SegmentDoc> = texts.iter().map(|(id, t)| doc(*id, *id, *id, 1, t)).collect();
    e.add(&docs).unwrap();
    e.commit_with_payload("{\"last_rowid\":2}").unwrap();
    assert_eq!(e.commit_payload().unwrap().as_deref(), Some("{\"last_rowid\":2}"));

    let r = req("\"تداخل النيات\"", SearchOptions::default());
    let mut res = e.search(&r).unwrap();
    assert_eq!(res.total_segments, 1);
    assert!(res.hits[0].snippet.is_none(), "indeks ramping tidak menyimpan teks");
    let map = texts.iter().map(|(id, t)| (*id, (t.to_string(), String::new()))).collect();
    e.fill_snippets(&r, &mut res.hits, &map);
    let sn = res.hits[0].snippet.as_ref().unwrap();
    assert!(sn.fragments.iter().any(|f| f.hl && f.text.contains("تداخل")));
    assert_eq!(res.hits[0].occurrences, 1);

    // Akhiran tanpa field kata terbalik (regex atas kamus term).
    assert_eq!(e.search(&req("*لاتين", SearchOptions::default())).unwrap().total_segments, 1);
    // Akhiran lewat kamus terbalik: hasil sama, dan kamus dipakai ulang dari disk.
    let path = std::env::temp_dir().join(format!("maktab-rev-{}.fst", std::process::id()));
    let n = e.ensure_rev_terms(&path).unwrap();
    assert!(n > 5 && e.has_rev_terms());
    assert_eq!(e.search(&req("*لاتين", SearchOptions::default())).unwrap().total_segments, 1);
    assert_eq!(e.search(&req("*يات", SearchOptions::default())).unwrap().total_segments, 1);
    let folds = SearchOptions { folds: LetterFolds { ta_marbuta: true, ..Default::default() }, ..Default::default() };
    assert_eq!(e.search(&req("*لاه", folds)).unwrap().total_segments, 1, "صلاة via ة/ه");
    // Infiks lewat kamus terbalik: "داخ" ada di dalam "تداخل".
    assert_eq!(e.search(&req("*داخ*", SearchOptions::default())).unwrap().total_segments, 1);
    assert_eq!(e.ensure_rev_terms(&path).unwrap(), n);
    let _ = std::fs::remove_file(&path);
    // Mode selain Normal ditolak dengan pesan jelas.
    let exact = SearchOptions { mode: MatchMode::Exact, ..Default::default() };
    assert!(e.search(&req("الصلاة", exact)).is_err());
}

/// Filter akses tetap berlaku bila indeks memuat dokumen nonpublik; hanya
/// dilewati bila seluruh indeks publik (tanpa mengubah hasil).
#[test]
fn access_filter_kept_when_index_has_restricted_docs() {
    let e = SearchEngine::in_memory().unwrap();
    let mut a = doc(1, 1, 1, 1, "الصلاة عماد الدين");
    let mut b = doc(2, 2, 2, 1, "الصلاة نور");
    a.access = 0;
    b.access = 2;
    e.add(&[a, b]).unwrap();
    e.commit().unwrap();
    assert_eq!(segs(&e, "الصلاة", d()), vec![1]);
    let mut r = req("الصلاة", d());
    r.access = vec![0, 1, 2];
    assert_eq!(e.search(&r).unwrap().total_segments, 2);

    let p = SearchEngine::in_memory().unwrap();
    p.add(&[doc(1, 1, 1, 1, "الصلاة عماد الدين"), doc(2, 2, 2, 1, "الصلاة نور")]).unwrap();
    p.commit().unwrap();
    assert_eq!(segs(&p, "الصلاة", d()), vec![1, 2]);
    let mut none = req("الصلاة", d());
    none.access = vec![];
    assert_eq!(p.search(&none).unwrap().total_segments, 0, "tanpa hak akses tetap kosong");
}

/// Penyatuan huruf tetap memakai peringkat BM25 (term nyata), bukan skor konstan:
/// halaman yang lebih sering memuat kata harus di atas.
#[test]
fn letter_folding_keeps_bm25_ranking() {
    let e = SearchEngine::in_memory().unwrap();
    e.add(&[
        doc(1, 1, 1, 1, "باب في الاسلام وفيه كلام طويل عن أمور أخرى كثيرة جدا ومتنوعة في الفقه والحديث"),
        doc(2, 2, 2, 1, "الإسلام دين، والإسلام عقيدة، والاسلام شريعة"),
    ])
    .unwrap();
    e.commit().unwrap();
    let o = SearchOptions { folds: LetterFolds { alif: true, ..Default::default() }, ..d() };
    let hits = e.search(&req("الإسلام", o)).unwrap().hits;
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].seg_id, 2, "dokumen dengan kemunculan terbanyak harus pertama");
    assert!(hits[0].score > hits[1].score);
}

/// Profil ramping-diperluas: mode harakat persis, stem, dan akar tersedia
/// tanpa menyimpan salinan teks.
#[test]
fn lean_extended_supports_exact_stem_root() {
    let e = SearchEngine::in_memory_lean_ext().unwrap();
    let texts = [
        (1u64, "قَالَ الإِمَامُ: الصَّلَاةُ عِمَادُ الدِّينِ، وَالْمُصَلُّونَ يُصَلُّونَ"),
        (2u64, "الصلاة بلا حركات في هذا النص، وكتب العلماء كثيرة في المكتبة"),
    ];
    let docs: Vec<SegmentDoc> = texts.iter().map(|(id, t)| doc(*id, *id, *id, 1, t)).collect();
    e.add(&docs).unwrap();
    e.commit().unwrap();
    // Harakat persis: hanya teks berharakat yang cocok.
    let exact = SearchOptions { mode: MatchMode::Exact, ..Default::default() };
    assert_eq!(segs(&e, "الصَّلَاةُ", exact.clone()), vec![1]);
    // Normal tetap menemukan keduanya.
    assert_eq!(segs(&e, "الصلاة", d()), vec![1, 2]);
    // Stem & akar kini didukung (tidak ditolak).
    let stem = SearchOptions { mode: MatchMode::Stem, ..Default::default() };
    assert!(e.search(&req("والصلاة", stem)).is_ok());
    let root = SearchOptions { mode: MatchMode::Root, ..Default::default() };
    assert!(!segs(&e, "كتاب", root).is_empty(), "akar كتب: كتب/المكتبة");
    // Cuplikan tetap diisi dari teks sumber.
    let r = req("الصَّلَاةُ", exact);
    let mut res = e.search(&r).unwrap();
    assert!(res.hits[0].snippet.is_none());
    let map = texts.iter().map(|(id, t)| (*id, (t.to_string(), String::new()))).collect();
    e.fill_snippets(&r, &mut res.hits, &map);
    assert!(res.hits[0].snippet.as_ref().unwrap().fragments.iter().any(|f| f.hl));
}

/// Cakupan yang tidak diindeks untuk suatu mode ditolak, bukan diam-diam
/// dialihkan ke isi halaman.
#[test]
fn unsupported_scope_is_rejected() {
    let scope = |mode, in_body, in_footnotes, in_headings| SearchOptions { mode, in_body, in_footnotes, in_headings, ..d() };
    let lean = SearchEngine::in_memory_lean_ext().unwrap();
    lean.add(&[doc(1, 1, 1, 1, "كتاب الصلاة")]).unwrap();
    lean.commit().unwrap();
    for e in [&lean, &engine()] {
        let ok = |o| e.search(&req("الصلاة", o)).is_ok();
        for mode in [MatchMode::Stem, MatchMode::Root] {
            assert!(!ok(scope(mode, false, true, false)), "{mode:?}: hanya catatan kaki");
            assert!(!ok(scope(mode, false, false, true)), "{mode:?}: hanya judul bab");
            assert!(ok(scope(mode, true, true, false)), "{mode:?}: cakupan bawaan");
        }
        assert!(!ok(scope(MatchMode::Exact, false, false, true)), "harakat persis: hanya judul bab");
        assert!(ok(scope(MatchMode::Exact, false, true, false)));
        assert!(ok(scope(MatchMode::Normalized, false, true, false)));
        assert!(ok(scope(MatchMode::Normalized, false, false, true)));
    }
}

/// Indeks yang memuat salinan segmen: tiap segmen tampil sekali, juga antar
/// halaman hasil, dan jumlahnya benar bila semua kecocokan terbaca.
#[test]
fn duplicate_segments_are_collapsed() {
    let docs: Vec<SegmentDoc> = (1..=30).map(|i| doc(i, i, i, i, "الصلاة نور")).collect();
    let clean = SearchEngine::in_memory_lean().unwrap();
    clean.add(&docs).unwrap();
    clean.commit().unwrap();
    let dup = SearchEngine::in_memory_lean().unwrap();
    for _ in 0..4 {
        dup.add(&docs).unwrap();
        dup.commit().unwrap();
    }
    for sort in [SortBy::Relevance, SortBy::Title, SortBy::Position] {
        for e in [&clean, &dup] {
            let mut seen = Vec::new();
            for offset in [0, 10, 20, 30] {
                let mut r = req("الصلاة", d());
                r.sort = sort;
                r.offset = offset;
                r.limit = 10;
                let res = e.search(&r).unwrap();
                assert_eq!(res.hits.len(), if offset < 30 { 10 } else { 0 }, "{sort:?} offset {offset}");
                seen.extend(res.hits.iter().map(|h| h.seg_id));
            }
            seen.sort_unstable();
            assert_eq!(seen, (1..=30).collect::<Vec<u64>>(), "{sort:?}");
        }
    }
    let mut r = req("الصلاة", d());
    r.limit = 50;
    let res = dup.search(&r).unwrap();
    assert_eq!((res.total_segments, res.facets.unwrap().distinct_pages), (30, 30));
}
