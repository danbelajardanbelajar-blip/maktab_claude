//! Endpoint perawi hadis dan Al-Qur'an (sumber Syamilah, baca-saja).

use crate::auth::client_ip;
use crate::error::{ApiError, ApiResult};
use crate::routes::search::{SearchParams, options_from, parse_query};
use crate::shamela::Shamela;
use crate::state::AppState;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum_extra::extract::Query;
use maktab_search::{Filters, SearchEngine, SearchRequest, SortBy, SortOrder};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

fn source(state: &AppState) -> ApiResult<Arc<Shamela>> {
    state.shamela.clone().ok_or(ApiError::NotFound)
}

/// Pencarian pada indeks di memori; mengembalikan (total, [(id, snippet)]).
async fn search_small(
    state: &AppState,
    engine_of: fn(&Shamela) -> Option<&SearchEngine>,
    p: &SearchParams,
    filters: Filters,
    size: usize,
    offset: usize,
) -> ApiResult<(usize, Vec<(u64, Value, Value, usize)>, f64)> {
    let src = source(state)?;
    let node = parse_query(&p.q)?;
    let options = options_from(p);
    let req = SearchRequest {
        query: node,
        within: vec![],
        options,
        filters,
        access: vec![0],
        sort: if p.sort.as_deref() == Some("position") { SortBy::Position } else { SortBy::Relevance },
        order: SortOrder::Asc,
        offset,
        limit: size,
        facets: false,
        snippet_words: 60,
    };
    let res = tokio::task::spawn_blocking(move || {
        let e = engine_of(&src).ok_or(maktab_search::engine::EngineError::Invalid("data tidak tersedia".into()))?;
        e.search(&req)
    })
    .await
    .map_err(|e| ApiError::Other(e.into()))??;
    Ok((
        res.total_segments,
        res.hits.into_iter().map(|h| (h.page_id, json!(h.snippet), json!(h.foot_snippet), h.occurrences)).collect(),
        res.engine_ms,
    ))
}

// ---------------------------------------------------------------------------
// Perawi
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct NarratorList {
    pub page: Option<usize>,
    pub size: Option<usize>,
    pub rank: Option<String>,
    #[serde(flatten)]
    pub search: SearchParams,
}

fn narrator_card(n: &crate::shamela::extra::Narrator) -> Value {
    json!({"id": n.id, "name": n.name, "rank": n.rank, "dhahabi": n.dhahabi, "death": n.death, "teachers": n.teachers.len(), "students": n.students.len()})
}

pub async fn list_narrators(State(state): State<AppState>, headers: HeaderMap, Query(p): Query<NarratorList>) -> ApiResult<Json<Value>> {
    let src = source(&state)?;
    let size = p.size.unwrap_or(40).clamp(1, 100);
    let page = p.page.unwrap_or(1).max(1);
    let offset = (page - 1) * size;
    if !p.search.q.trim().is_empty() {
        if !state.rate.check("search", &client_ip(&headers), 240) {
            return Err(ApiError::TooManyRequests);
        }
        if offset > maktab_search::engine::MAX_OFFSET {
            return Err(ApiError::BadRequest("Halaman hasil terlalu dalam".into()));
        }
        let (total, hits, ms) = search_small(&state, |s| s.extra.narrator_engine.as_ref(), &p.search, Filters::default(), size, offset).await?;
        let items: Vec<Value> = hits
            .into_iter()
            .filter_map(|(id, sn, fsn, occ)| {
                let n = src.extra.narrator(id as i64)?;
                let mut v = narrator_card(n);
                v["snippet"] = sn;
                v["related_snippet"] = fsn;
                v["occurrences"] = json!(occ);
                Some(v)
            })
            .collect();
        return Ok(Json(json!({"total": total, "page": page, "size": size, "items": items, "engine_ms": ms})));
    }
    let mut list: Vec<&crate::shamela::extra::Narrator> = src.extra.narrators.iter().filter(|n| p.rank.as_deref().is_none_or(|r| n.rank == r)).collect();
    list.sort_by(|a, b| a.label.cmp(&b.label));
    let total = list.len();
    let items: Vec<Value> = list.into_iter().skip(offset).take(size).map(narrator_card).collect();
    let mut ranks: Vec<(String, usize)> = Vec::new();
    for n in &src.extra.narrators {
        if n.rank.is_empty() {
            continue;
        }
        match ranks.iter_mut().find(|(r, _)| *r == n.rank) {
            Some(x) => x.1 += 1,
            None => ranks.push((n.rank.clone(), 1)),
        }
    }
    ranks.sort_by(|a, b| b.1.cmp(&a.1));
    ranks.truncate(20);
    Ok(Json(json!({
        "total": total, "page": page, "size": size, "items": items,
        "ranks": ranks.into_iter().map(|(r, c)| json!({"rank": r, "count": c})).collect::<Vec<_>>(),
    })))
}

pub async fn narrator_detail(State(state): State<AppState>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let src = source(&state)?;
    let n = src.extra.narrator(id).ok_or(ApiError::NotFound)?;
    Ok(Json(json!(n)))
}

// ---------------------------------------------------------------------------
// Al-Qur'an
// ---------------------------------------------------------------------------

pub async fn quran_index(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let src = source(&state)?;
    if src.extra.surahs.is_empty() {
        return Err(ApiError::NotFound);
    }
    Ok(Json(json!({"surahs": src.extra.surahs, "ayahs": src.extra.ayahs.len()})))
}

pub async fn quran_surah(State(state): State<AppState>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let src = source(&state)?;
    let s = src.extra.surah(id).ok_or(ApiError::NotFound)?;
    let ayahs: Vec<&crate::shamela::extra::Ayah> = src.extra.ayahs.iter().filter(|a| a.surah == id).collect();
    Ok(Json(json!({
        "surah": s,
        "prev": src.extra.surah(id - 1).map(|x| json!({"id": x.id, "name": x.name})),
        "next": src.extra.surah(id + 1).map(|x| json!({"id": x.id, "name": x.name})),
        "ayahs": ayahs,
    })))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct QuranSearch {
    pub page: Option<usize>,
    pub size: Option<usize>,
    pub surah: Option<u64>,
    #[serde(flatten)]
    pub search: SearchParams,
}

pub async fn quran_search(State(state): State<AppState>, headers: HeaderMap, Query(p): Query<QuranSearch>) -> ApiResult<Json<Value>> {
    if p.search.q.trim().is_empty() {
        return Err(ApiError::BadRequest("Masukkan kata yang dicari".into()));
    }
    if !state.rate.check("search", &client_ip(&headers), 240) {
        return Err(ApiError::TooManyRequests);
    }
    let src = source(&state)?;
    let size = p.size.unwrap_or(30).clamp(1, 100);
    let page = p.page.unwrap_or(1).max(1);
    let offset = (page - 1) * size;
    if offset > maktab_search::engine::MAX_OFFSET {
        return Err(ApiError::BadRequest("Halaman hasil terlalu dalam".into()));
    }
    let filters = Filters { book_ids: p.surah.into_iter().collect(), ..Default::default() };
    let (total, hits, ms) = search_small(&state, |s| s.extra.quran_engine.as_ref(), &p.search, filters, size, offset).await?;
    let items: Vec<Value> = hits
        .into_iter()
        .filter_map(|(id, sn, _, occ)| {
            let a = src.extra.ayah(id as i64)?;
            let s = src.extra.surah(a.surah)?;
            Some(json!({"id": a.id, "surah": {"id": s.id, "name": s.name}, "no": a.no, "page": a.page, "snippet": sn, "occurrences": occ}))
        })
        .collect();
    Ok(Json(json!({"total": total, "page": page, "size": size, "items": items, "engine_ms": ms})))
}
