//! Endpoint pencarian, autocomplete, dan "did you mean".

use crate::auth::{MaybeUser, access_levels, access_scope_key, client_ip};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use axum_extra::extract::Query;
use maktab_search::engine::{EngineError, SearchRequest};
use maktab_search::options::{Filters, LetterFolds, MatchMode, SearchOptions, SortBy, SortOrder, U64Range};
use maktab_search::query::{Node, parse, to_canonical};
use maktab_search::schema::Layer;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(default)]
pub struct SearchParams {
    pub q: String,
    /// exact | normalized | stem | root
    pub mode: Option<String>,
    /// daftar dipisah koma: alif,ya,waw,yahamza,ta
    pub fold: Option<String>,
    pub tatweel: Option<String>,
    pub clitics: Option<String>,
    pub whole: Option<String>,
    pub fuzzy: Option<String>,
    /// body,foot,head
    pub scope: Option<String>,
    pub cross: Option<String>,
    pub layers: Option<String>,
    pub within: Vec<String>,
    pub book: Option<String>,
    pub edition: Option<String>,
    pub volume: Option<String>,
    pub chapter: Option<String>,
    pub author: Option<String>,
    pub category: Option<String>,
    pub collection: Option<String>,
    pub lang: Option<String>,
    pub madhhab: Option<String>,
    pub publisher: Option<String>,
    pub muhaqqiq: Option<String>,
    pub century: Option<String>,
    pub verified: Option<String>,
    pub death_min: Option<u64>,
    pub death_max: Option<u64>,
    pub year_min: Option<u64>,
    pub year_max: Option<u64>,
    pub page_min: Option<u64>,
    pub page_max: Option<u64>,
    pub sort: Option<String>,
    pub order: Option<String>,
    pub page: Option<usize>,
    pub size: Option<usize>,
    pub facets: Option<String>,
}

fn flag(v: &Option<String>, default: bool) -> bool {
    match v.as_deref() {
        Some("1" | "true" | "on" | "yes") => true,
        Some("0" | "false" | "off" | "no") => false,
        _ => default,
    }
}

fn ids(v: &Option<String>) -> Vec<u64> {
    v.as_deref()
        .map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).take(200).collect())
        .unwrap_or_default()
}

pub fn options_from(p: &SearchParams) -> SearchOptions {
    let mode = match p.mode.as_deref() {
        Some("exact") => MatchMode::Exact,
        Some("stem") => MatchMode::Stem,
        Some("root") => MatchMode::Root,
        _ => MatchMode::Normalized,
    };
    let folds_s = p.fold.clone().unwrap_or_default();
    let has = |k: &str| folds_s.split(',').any(|x| x.trim() == k || x.trim() == "all");
    let folds = LetterFolds { alif: has("alif"), alif_maqsura: has("ya"), waw_hamza: has("waw"), ya_hamza: has("yahamza"), ta_marbuta: has("ta") };
    let scope = p.scope.clone().unwrap_or_else(|| "body,foot".into());
    let in_scope = |k: &str| scope.split(',').any(|x| x.trim() == k);
    SearchOptions {
        mode,
        folds,
        ignore_tatweel: flag(&p.tatweel, true),
        attached_clitics: flag(&p.clitics, false),
        whole_word: flag(&p.whole, true),
        fuzzy: flag(&p.fuzzy, false),
        in_body: in_scope("body"),
        in_footnotes: in_scope("foot"),
        in_headings: in_scope("head"),
        cross_page: flag(&p.cross, false),
        layers: p.layers.as_deref().map(|l| l.split(',').filter_map(|x| Layer::parse(x.trim())).collect()).unwrap_or_default(),
    }
}

pub fn filters_from(p: &SearchParams) -> Filters {
    Filters {
        book_ids: ids(&p.book),
        edition_ids: ids(&p.edition),
        volume_ids: ids(&p.volume),
        chapter_ids: ids(&p.chapter),
        author_ids: ids(&p.author),
        category_ids: ids(&p.category),
        collection_ids: ids(&p.collection),
        language_ids: ids(&p.lang),
        madhhab_ids: ids(&p.madhhab),
        publisher_ids: ids(&p.publisher),
        muhaqqiq_ids: ids(&p.muhaqqiq),
        century_h: ids(&p.century),
        verified: ids(&p.verified),
        death_h: U64Range { min: p.death_min, max: p.death_max },
        pub_year: U64Range { min: p.year_min, max: p.year_max },
        page_seq: U64Range { min: p.page_min, max: p.page_max },
    }
}

fn sort_from(p: &SearchParams) -> (SortBy, SortOrder) {
    let s = match p.sort.as_deref() {
        Some("title") => SortBy::Title,
        Some("author") => SortBy::Author,
        Some("death") => SortBy::DeathYear,
        Some("year") => SortBy::PubYear,
        Some("position") => SortBy::Position,
        Some("newest") => SortBy::Newest,
        _ => SortBy::Relevance,
    };
    let o = if p.order.as_deref() == Some("desc") { SortOrder::Desc } else { SortOrder::Asc };
    (s, o)
}

pub fn parse_query(q: &str) -> ApiResult<Node> {
    Ok(parse(q.trim())?)
}

#[derive(sqlx::FromRow)]
struct HitMeta {
    page_id: i64,
    seq: i32,
    label: Option<String>,
    printed_no: Option<i32>,
    volume_no: i32,
    volume_label: Option<String>,
    chapter_title: Option<String>,
    edition_id: i64,
    edition_slug: String,
    edition_label: String,
    year_ce: Option<i32>,
    year_h: Option<i32>,
    publisher: Option<String>,
    book_id: i64,
    book_slug: String,
    book_title: String,
    access_level: i16,
    status: String,
}

#[derive(sqlx::FromRow)]
struct AuthorRow {
    book_id: i64,
    id: i64,
    slug: String,
    name: String,
    death_h: Option<i32>,
}

async fn enrich(state: &AppState, page_ids: &[i64]) -> ApiResult<(HashMap<i64, HitMeta>, HashMap<i64, Vec<Value>>)> {
    if page_ids.is_empty() {
        return Ok((HashMap::new(), HashMap::new()));
    }
    let rows: Vec<HitMeta> = sqlx::query_as(
        r#"SELECT p.id AS page_id, p.seq, p.label, p.printed_no, v.number AS volume_no, v.label AS volume_label,
                  c.title AS chapter_title, e.id AS edition_id, e.slug AS edition_slug, e.label AS edition_label,
                  e.year_ce, e.year_h, pub.name AS publisher, b.id AS book_id, b.slug AS book_slug, b.title AS book_title,
                  b.access_level, b.status
           FROM pages p
           JOIN volumes v ON v.id = p.volume_id
           JOIN editions e ON e.id = p.edition_id
           JOIN books b ON b.id = e.book_id
           LEFT JOIN chapters c ON c.id = p.chapter_id
           LEFT JOIN publishers pub ON pub.id = e.publisher_id
           WHERE p.id = ANY($1)"#,
    )
    .bind(page_ids)
    .fetch_all(&state.db)
    .await?;
    let book_ids: Vec<i64> = rows.iter().map(|r| r.book_id).collect();
    let authors: Vec<AuthorRow> = sqlx::query_as(
        "SELECT ba.book_id, p.id, p.slug, p.name, p.death_h FROM book_authors ba JOIN persons p ON p.id = ba.person_id
         WHERE ba.book_id = ANY($1) ORDER BY ba.ord",
    )
    .bind(&book_ids)
    .fetch_all(&state.db)
    .await?;
    let mut by_book: HashMap<i64, Vec<Value>> = HashMap::new();
    for a in authors {
        by_book.entry(a.book_id).or_default().push(json!({"id": a.id, "slug": a.slug, "name": a.name, "death_h": a.death_h}));
    }
    Ok((rows.into_iter().map(|r| (r.page_id, r)).collect(), by_book))
}

async fn facet_labels(state: &AppState, facets: &maktab_search::facets::Facets) -> ApiResult<Value> {
    let get = |k: &str| facets.counts.get(k).cloned().unwrap_or_default();
    async fn names(db: &sqlx::PgPool, sql: &str, ids: Vec<i64>) -> Result<HashMap<i64, String>, sqlx::Error> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows: Vec<(i64, String)> = sqlx::query_as(sql).bind(ids).fetch_all(db).await?;
        Ok(rows.into_iter().collect())
    }
    let mk = |pairs: Vec<(u64, u64)>, labels: &HashMap<i64, String>| -> Vec<Value> {
        pairs
            .into_iter()
            .filter_map(|(id, n)| labels.get(&(id as i64)).map(|l| json!({"id": id, "label": l, "count": n})))
            .collect()
    };
    let idv = |pairs: &Vec<(u64, u64)>| pairs.iter().map(|(i, _)| *i as i64).collect::<Vec<_>>();
    let books = get("book_id");
    let authors = get("author_ids");
    let cats = get("category_ids");
    let langs = get("language_id");
    let mads = get("madhhab_id");
    let pubs = get("publisher_id");
    let muh = get("muhaqqiq_ids");
    let cols = get("collection_ids");
    let db = &state.db;
    // 8 query label dijalankan bersamaan (bukan berurutan).
    let (bl, al, cl, ll, ml, pl, ql, col) = futures_util::try_join!(
        names(db, "SELECT id, title FROM books WHERE id = ANY($1)", idv(&books)),
        names(db, "SELECT id, name FROM persons WHERE id = ANY($1)", idv(&authors)),
        names(db, "SELECT id, name FROM categories WHERE id = ANY($1)", idv(&cats)),
        names(db, "SELECT id::bigint, name FROM languages WHERE id::bigint = ANY($1)", idv(&langs)),
        names(db, "SELECT id::bigint, name FROM madhhabs WHERE id::bigint = ANY($1)", idv(&mads)),
        names(db, "SELECT id, name FROM publishers WHERE id = ANY($1)", idv(&pubs)),
        names(db, "SELECT id, name FROM persons WHERE id = ANY($1)", idv(&muh)),
        names(db, "SELECT id, name FROM collections WHERE id = ANY($1)", idv(&cols)),
    )?;
    let centuries: Vec<Value> = get("century_h").into_iter().map(|(c, n)| json!({"id": c, "label": format!("Abad ke-{c} H"), "count": n})).collect();
    let verified: Vec<Value> = get("verified")
        .into_iter()
        .map(|(v, n)| {
            let l = match v {
                3 => "Terverifikasi",
                2 => "Dalam peninjauan",
                4 => "OCR belum diverifikasi",
                _ => "Belum diverifikasi",
            };
            json!({"id": v, "label": l, "count": n})
        })
        .collect();
    Ok(json!({
        "books": mk(books, &bl),
        "authors": mk(authors, &al),
        "categories": mk(cats, &cl),
        "languages": mk(langs, &ll),
        "madhhabs": mk(mads, &ml),
        "publishers": mk(pubs, &pl),
        "muhaqqiqs": mk(muh, &ql),
        "collections": mk(cols, &col),
        "centuries": centuries,
        "verified": verified,
    }))
}

fn cache_key(p: &SearchParams, scope: &str, generation: u64) -> String {
    let mut h = Sha256::new();
    h.update(format!("{:?}|{scope}|{generation}", (&p.q, &p.mode, &p.fold, &p.tatweel, &p.clitics, &p.whole, &p.fuzzy, &p.scope, &p.cross, &p.layers, &p.within)));
    h.update(format!("{:?}", (&p.book, &p.edition, &p.volume, &p.chapter, &p.author, &p.category, &p.collection)));
    h.update(format!("{:?}", (&p.lang, &p.madhhab, &p.publisher, &p.muhaqqiq, &p.century, &p.verified)));
    h.update(format!("{:?}", (p.death_min, p.death_max, p.year_min, p.year_max, p.page_min, p.page_max, &p.sort, &p.order, p.page, p.size, &p.facets)));
    hex::encode(h.finalize())
}

pub async fn search(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
    Query(p): Query<SearchParams>,
) -> ApiResult<Json<Value>> {
    let t0 = Instant::now();
    let ip = client_ip(&headers);
    if !state.rate.check("search", &ip, 240) {
        return Err(ApiError::TooManyRequests);
    }
    if p.q.trim().is_empty() {
        return Err(ApiError::BadRequest("Masukkan kata yang dicari".into()));
    }
    let levels = access_levels(user.as_ref());
    let scope = access_scope_key(&levels);
    let key = cache_key(&p, &scope, state.generation());
    if let Some(v) = state.caches.search.get(&key).await {
        let mut v = (*v).clone();
        v["took"]["cache"] = json!(true);
        v["took"]["total_ms"] = json!(t0.elapsed().as_secs_f64() * 1000.0);
        log_search(&state, user.as_ref().map(|u| u.id), &p, &v);
        return Ok(Json(v));
    }

    let node = parse_query(&p.q)?;
    let within: Vec<Node> = p.within.iter().filter(|w| !w.trim().is_empty()).take(5).map(|w| parse_query(w)).collect::<ApiResult<_>>()?;
    let options = options_from(&p);
    let (sort, order) = sort_from(&p);
    let size = p.size.unwrap_or(20).clamp(1, 100);
    let page = p.page.unwrap_or(1).max(1);
    let offset = (page - 1) * size;
    if offset > maktab_search::engine::MAX_OFFSET {
        return Err(ApiError::BadRequest(format!(
            "Halaman hasil terlalu dalam. Persempit pencarian dengan filter (maksimal {} hasil pertama).",
            maktab_search::engine::MAX_OFFSET
        )));
    }
    let req = SearchRequest {
        query: node.clone(),
        within: within.clone(),
        options: options.clone(),
        filters: filters_from(&p),
        access: levels.clone(),
        sort,
        order,
        offset,
        limit: size,
        facets: flag(&p.facets, true),
        snippet_words: 18,
    };

    // Backpressure + timeout: pencarian berjalan di thread blocking.
    let permit = tokio::time::timeout(Duration::from_millis(500), state.search_permits.clone().acquire_owned())
        .await
        .map_err(|_| ApiError::Busy)?
        .map_err(|_| ApiError::Busy)?;
    let engine = state.engine();
    // Query berat (infiks, atau akhiran tanpa kamus terbalik) dibatasi
    // jumlahnya yang berjalan bersamaan.
    let heavy_permit = if engine.is_lean() && is_heavy(&node, &within, engine.has_rev_terms()) {
        Some(
            tokio::time::timeout(Duration::from_millis(1500), state.heavy_permits.clone().acquire_owned())
                .await
                .map_err(|_| ApiError::Busy)?
                .map_err(|_| ApiError::Busy)?,
        )
    } else {
        None
    };
    let eng2 = engine.clone();
    let req_copy = req.clone();
    let task = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let _heavy = heavy_permit;
        let res = eng2.search(&req)?;
        let dym = if res.total_segments < 3 { eng2.did_you_mean(&req.query).ok().flatten() } else { None };
        Ok::<_, EngineError>((res, dym))
    });
    let (mut res, dym) = tokio::time::timeout(Duration::from_millis(state.cfg.search_timeout_ms), task)
        .await
        .map_err(|_| ApiError::Timeout)?
        .map_err(|e| ApiError::Other(e.into()))??;

    let t_enrich = Instant::now();
    let shamela_out = match state.shamela.clone() {
        Some(src) => Some(shamela_enrich(&src, &engine, &req_copy, &mut res).await?),
        None => None,
    };
    let page_ids: Vec<i64> = if shamela_out.is_some() { vec![] } else { res.hits.iter().map(|h| h.page_id as i64).collect() };
    // Pengayaan metadata hasil dan label faset berjalan bersamaan.
    let facets_fut = async {
        match (&res.facets, &state.shamela) {
            (Some(f), Some(src)) => Ok(Some(crate::shamela::api::facet_labels(src, f))),
            (Some(f), None) => facet_labels(&state, f).await.map(Some),
            (None, _) => Ok(None),
        }
    };
    let ((meta, authors), facets) = futures_util::try_join!(enrich(&state, &page_ids), facets_fut)?;
    let hits: Vec<Value> = if let Some(h) = shamela_out { h } else { res
        .hits
        .iter()
        .filter_map(|h| {
            let m = meta.get(&(h.page_id as i64))?;
            Some(json!({
                "seg_id": h.seg_id,
                "page_id": h.page_id,
                "score": h.score,
                "layer": h.layer,
                "occurrences": h.occurrences,
                "cross_page": h.cross_page,
                "snippet": h.snippet,
                "foot_snippet": h.foot_snippet,
                "book": {"id": m.book_id, "slug": m.book_slug, "title": m.book_title, "status": m.status, "access_level": m.access_level},
                "authors": authors.get(&m.book_id).cloned().unwrap_or_default(),
                "edition": {"id": m.edition_id, "slug": m.edition_slug, "label": m.edition_label, "year_ce": m.year_ce, "year_h": m.year_h, "publisher": m.publisher},
                "volume": {"number": m.volume_no, "label": m.volume_label},
                "page": {"seq": m.seq, "label": m.label, "printed_no": m.printed_no},
                "chapter": m.chapter_title,
            }))
        })
        .collect() };
    let enrich_ms = t_enrich.elapsed().as_secs_f64() * 1000.0;
    let suggestion = dym.map(|changes| {
        let mut q = p.q.clone();
        for (from, to) in &changes {
            q = q.replace(from, to);
        }
        json!({"query": q, "changes": changes})
    });
    let occurrences_on_page: usize = res.hits.iter().map(|h| h.occurrences).sum();
    let body = json!({
        "query": {
            "q": p.q,
            "canonical": to_canonical(&node),
            "within": within.iter().map(to_canonical).collect::<Vec<_>>(),
            "options": options,
            "sort": sort,
            "order": order,
        },
        "counts": {
            "segments": res.total_segments,
            "pages": res.facets.as_ref().map(|f| f.distinct_pages),
            "pages_is_estimate": res.facets.as_ref().map(|f| f.pages_is_estimate),
            "books": res.facets.as_ref().map(|f| f.distinct_books),
            "authors": res.facets.as_ref().map(|f| f.distinct_authors),
            "occurrences_on_page": occurrences_on_page,
        },
        "page": page,
        "size": size,
        "max_page": (maktab_search::engine::MAX_OFFSET / size) + 1,
        "hits": hits,
        "facets": facets,
        "did_you_mean": suggestion,
        "title_matches": match (&state.shamela, page) {
            (Some(src), 1) => json!(crate::shamela::api::title_matches(src, &p.q, 5)),
            _ => json!([]),
        },
        "fuzzy": options.fuzzy,
        "index_docs": engine.num_docs(),
        "took": {
            "engine_ms": res.engine_ms,
            "highlight_ms": res.highlight_ms,
            "enrich_ms": enrich_ms,
            "total_ms": t0.elapsed().as_secs_f64() * 1000.0,
            "cache": false,
        },
    });
    state.caches.search.insert(key, Arc::new(body.clone())).await;
    log_search(&state, user.as_ref().map(|u| u.id), &p, &body);
    Ok(Json(body))
}

/// Hasil pencarian untuk sumber Syamilah: teks dari SQLite (indeks ramping
/// tidak menyimpan teks), cuplikan dihitung pada teks asli, metadata dari katalog.
async fn shamela_enrich(
    src: &Arc<crate::shamela::Shamela>,
    engine: &Arc<maktab_search::SearchEngine>,
    req: &SearchRequest,
    res: &mut maktab_search::SearchResponse,
) -> ApiResult<Vec<Value>> {
    let rowids: Vec<i64> = res.hits.iter().map(|h| h.page_id as i64).collect();
    let pages = crate::shamela::api::hit_pages(src, rowids).await?;
    if engine.is_lean() {
        let texts: HashMap<u64, (String, String)> = pages
            .iter()
            .map(|(rid, (p, _))| {
                let t = crate::shamela::split_page(&p.nass);
                let foot = t.foot_joined();
                (*rid as u64, (t.body, foot))
            })
            .collect();
        let eng = engine.clone();
        let req = req.clone();
        let mut hits = std::mem::take(&mut res.hits);
        let t = Instant::now();
        hits = tokio::task::spawn_blocking(move || {
            eng.fill_snippets(&req, &mut hits, &texts);
            hits
        })
        .await
        .map_err(|e| ApiError::Other(e.into()))?;
        res.hits = hits;
        res.highlight_ms += t.elapsed().as_secs_f64() * 1000.0;
    }
    let cat = &src.catalog;
    Ok(res
        .hits
        .iter()
        .filter_map(|h| {
            let (p, chapter) = pages.get(&(h.page_id as i64))?;
            let b = cat.book(p.book_id)?;
            Some(json!({
                "seg_id": h.seg_id,
                "page_id": h.page_id,
                "score": h.score,
                "layer": h.layer,
                "occurrences": h.occurrences,
                "cross_page": h.cross_page,
                "snippet": h.snippet,
                "foot_snippet": h.foot_snippet,
                "book": {"id": b.id, "slug": b.id.to_string(), "title": b.title, "status": "published", "access_level": 0},
                "authors": crate::shamela::api::author_json(src, b.author).map(|a| vec![a]).unwrap_or_default(),
                "edition": {"id": b.id, "slug": crate::shamela::api::EDITION_SLUG, "label": crate::shamela::api::EDITION_LABEL, "year_ce": Value::Null, "year_h": Value::Null, "publisher": crate::shamela::card_field(&b.card, &["الناشر"])},
                "volume": {"number": p.part, "label": Value::Null},
                "page": {"seq": p.seq, "label": p.page.to_string(), "printed_no": p.page},
                "chapter": chapter,
            }))
        })
        .collect())
}

fn is_heavy(node: &Node, within: &[Node], has_rev: bool) -> bool {
    use maktab_search::query::{Wildcard, positive_terms};
    let mut terms = Vec::new();
    positive_terms(node, &mut terms);
    for w in within {
        positive_terms(w, &mut terms);
    }
    // Dengan kamus terbalik, akhiran & infiks cepat; tanpa itu keduanya memindai kamus term.
    !has_rev && terms.iter().any(|t| matches!(t.wildcard, Wildcard::Infix | Wildcard::Suffix))
}

fn log_search(state: &AppState, user_id: Option<i64>, p: &SearchParams, body: &Value) {
    if p.page.unwrap_or(1) > 1 {
        return;
    }
    let db = state.db.clone();
    let q = p.q.chars().take(500).collect::<String>();
    let norm = maktab_text::normalize::normalize_label(&q);
    let results = body["counts"]["segments"].as_i64().unwrap_or(0) as i32;
    let took = body["took"]["total_ms"].as_f64().unwrap_or(0.0) as f32;
    let params = json!({"mode": p.mode, "fold": p.fold, "fuzzy": p.fuzzy, "category": p.category, "book": p.book, "author": p.author});
    tokio::spawn(async move {
        let _ = sqlx::query("INSERT INTO search_log (user_id, query, query_norm, params, results, took_ms) VALUES ($1,$2,$3,$4,$5,$6)")
            .bind(user_id)
            .bind(q)
            .bind(norm)
            .bind(params)
            .bind(results)
            .bind(took)
            .execute(&db)
            .await;
    });
}

#[derive(Deserialize)]
pub struct SuggestParams {
    pub q: String,
}

/// Autocomplete: judul, pengarang, istilah indeks, riwayat, pencarian populer.
pub async fn suggest(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
    Query(p): Query<SuggestParams>,
) -> ApiResult<Json<Value>> {
    if !state.rate.check("suggest", &client_ip(&headers), 600) {
        return Err(ApiError::TooManyRequests);
    }
    let q: String = p.q.chars().take(80).collect();
    let label = maktab_text::normalize::normalize_label(&q);
    if label.chars().count() < 2 {
        return Ok(Json(json!({"books": [], "authors": [], "terms": [], "history": [], "popular": []})));
    }
    let levels = access_levels(user.as_ref());
    let key = format!("suggest|{}|{label}", access_scope_key(&levels));
    let shared = if let Some(v) = state.caches.meta.get(&key).await {
        (*v).clone()
    } else {
        let lv: Vec<i16> = levels.iter().filter(|l| **l < 3).map(|l| *l as i16).collect();
        let unpublished = levels.contains(&crate::auth::ACCESS_UNPUBLISHED);
        let like = format!("{}%", label.replace('%', "").replace('_', ""));
        let contains = format!("%{}%", label.replace('%', "").replace('_', ""));
        let (books_v, authors_v) = match &state.shamela {
            Some(src) => crate::shamela::api::suggest_catalog(src, &label),
            None => (vec![], vec![]),
        };
        let books: Vec<(String, String, Option<String>)> = if state.shamela.is_some() { vec![] } else { sqlx::query_as(
            "SELECT b.slug, b.title, (SELECT p.name FROM book_authors ba JOIN persons p ON p.id = ba.person_id WHERE ba.book_id = b.id ORDER BY ba.ord LIMIT 1)
             FROM books b
             WHERE (b.status = 'published' OR $4) AND b.access_level = ANY($3)
               AND (b.search_label LIKE $1 OR b.search_label LIKE $2)
             ORDER BY (b.search_label LIKE $1) DESC, similarity(b.search_label, $5) DESC LIMIT 6",
        )
        .bind(&like)
        .bind(&contains)
        .bind(&lv)
        .bind(unpublished)
        .bind(&label)
        .fetch_all(&state.db)
        .await? };
        let authors: Vec<(String, String, Option<i32>)> = if state.shamela.is_some() { vec![] } else { sqlx::query_as(
            "SELECT slug, name, death_h FROM persons WHERE search_label LIKE $1 OR search_label LIKE $2
             ORDER BY (search_label LIKE $1) DESC, similarity(search_label, $3) DESC LIMIT 5",
        )
        .bind(&like)
        .bind(&contains)
        .bind(&label)
        .fetch_all(&state.db)
        .await? };
        let engine = state.engine();
        let last_word = q.split_whitespace().last().unwrap_or("").to_owned();
        let terms = tokio::task::spawn_blocking(move || engine.term_completions(&last_word, 6))
            .await
            .map_err(|e| ApiError::Other(e.into()))??;
        let popular: Vec<(String, i64)> = sqlx::query_as(
            "SELECT min(query), count(*) FROM search_log WHERE query_norm LIKE $1 AND results > 0 AND created_at > now() - interval '90 days'
             GROUP BY query_norm HAVING count(*) >= 2 ORDER BY count(*) DESC LIMIT 5",
        )
        .bind(&like)
        .fetch_all(&state.db)
        .await?;
        let prefix_words: Vec<&str> = q.split_whitespace().collect();
        let head = if prefix_words.len() > 1 { prefix_words[..prefix_words.len() - 1].join(" ") + " " } else { String::new() };
        let v = json!({
            "books": books.into_iter().map(|(s, t, a)| json!({"slug": s, "title": t, "author": a})).chain(books_v).collect::<Vec<_>>(),
            "authors": authors.into_iter().map(|(s, n, d)| json!({"slug": s, "name": n, "death_h": d})).chain(authors_v).collect::<Vec<_>>(),
            "terms": terms.into_iter().map(|t| json!({"text": format!("{head}{}", t.term), "doc_freq": t.doc_freq})).collect::<Vec<_>>(),
            "popular": popular.into_iter().map(|(q, n)| json!({"text": q, "count": n})).collect::<Vec<_>>(),
        });
        state.caches.meta.insert(key, Arc::new(v.clone())).await;
        v
    };
    let mut out = shared;
    let history: Vec<String> = match &user {
        Some(u) => sqlx::query_scalar(
            "SELECT query FROM (SELECT DISTINCT ON (query_norm) query, created_at FROM search_log
               WHERE user_id = $1 AND query_norm LIKE $2 ORDER BY query_norm, created_at DESC) t ORDER BY created_at DESC LIMIT 5",
        )
        .bind(u.id)
        .bind(format!("{label}%"))
        .fetch_all(&state.db)
        .await?,
        None => vec![],
    };
    out["history"] = json!(history);
    Ok(Json(out))
}

/// Validasi & pratinjau query (dipakai Advanced Search).
pub async fn validate(Query(p): Query<SuggestParams>) -> ApiResult<Json<Value>> {
    match parse(&p.q) {
        Ok(n) => Ok(Json(json!({"valid": true, "canonical": to_canonical(&n), "ast": n}))),
        Err(e) => Ok(Json(json!({"valid": false, "error": e.message, "position": e.position}))),
    }
}
