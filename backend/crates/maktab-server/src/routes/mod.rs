pub mod account;
pub mod admin_content;
pub mod admin_system;
pub mod extra;
pub mod library;
pub mod search;

use crate::state::AppState;
use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderName, HeaderValue, Method, StatusCode};
use axum::routing::{delete, get, post, put};
use std::time::Duration;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

async fn healthz(State(state): State<AppState>) -> (StatusCode, &'static str) {
    match sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&state.db).await {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "db unavailable"),
    }
}

pub fn router(state: AppState) -> Router {
    use account as acc;
    use admin_content as ac;
    use admin_system as asy;
    use library as lib;

    let public = Router::new()
        .route("/healthz", get(healthz))
        .route("/settings", get(lib::public_settings))
        .route("/home", get(lib::home))
        .route("/search", get(search::search))
        .route("/search/validate", get(search::validate))
        .route("/suggest", get(search::suggest))
        .route("/books", get(lib::list_books))
        .route("/books/{slug}", get(lib::book_detail))
        .route("/books/{slug}/editions/{edition}", get(lib::edition_detail))
        .route("/editions/{id}/toc", get(lib::edition_toc))
        .route("/editions/{id}/page", get(lib::page_by_lookup))
        .route("/pages/{id}", get(lib::page_by_id))
        .route("/authors", get(lib::list_authors))
        .route("/authors/{slug}", get(lib::author_detail))
        .route("/categories", get(lib::list_categories))
        .route("/categories/{slug}", get(lib::category_detail))
        .route("/collections/{slug}", get(lib::collection_detail))
        .route("/sitemap", get(lib::sitemap))
        .route("/narrators", get(extra::list_narrators))
        .route("/narrators/{id}", get(extra::narrator_detail))
        .route("/quran", get(extra::quran_index))
        .route("/quran/search", get(extra::quran_search))
        .route("/quran/{surah}", get(extra::quran_surah))
        .route("/files/{id}", get(lib::file));

    let auth = Router::new()
        .route("/auth/register", post(acc::register))
        .route("/auth/login", post(acc::login))
        .route("/auth/logout", post(acc::logout))
        .route("/auth/me", get(acc::me))
        .route("/auth/google/start", get(acc::google_start))
        .route("/auth/google/callback", get(acc::google_callback))
        .route("/auth/passkey/login/start", post(crate::passkey::login_start))
        .route("/auth/passkey/login/finish", post(crate::passkey::login_finish));

    let me = Router::new()
        .route("/me/bookmarks", get(acc::list_bookmarks).post(acc::add_bookmark))
        .route("/me/bookmarks/{id}", delete(acc::delete_bookmark))
        .route("/me/notes", get(acc::list_notes).post(acc::add_note))
        .route("/me/notes/{id}", put(acc::update_note).delete(acc::delete_note))
        .route("/me/highlights", get(acc::list_highlights).post(acc::add_highlight))
        .route("/me/highlights/{id}", delete(acc::delete_highlight))
        .route("/me/progress", post(acc::save_progress))
        .route("/me/history", get(acc::history))
        .route("/me/history/searches", delete(acc::clear_search_history))
        .route("/me/saved-searches", get(acc::list_saved).post(acc::add_saved))
        .route("/me/saved-searches/{id}", delete(acc::delete_saved))
        .route("/me/settings", put(acc::save_settings))
        .route("/me/collections", get(acc::my_collections).post(acc::create_collection))
        .route("/me/collections/{id}", delete(acc::delete_collection))
        .route("/me/collections/{id}/books", post(acc::collection_add_book))
        .route("/me/collections/{id}/books/{book}", delete(acc::collection_remove_book))
        .route("/me/passkeys", get(crate::passkey::list))
        .route("/me/passkeys/register/start", post(crate::passkey::register_start))
        .route("/me/passkeys/register/finish", post(crate::passkey::register_finish))
        .route("/me/passkeys/{id}", delete(crate::passkey::delete));

    let admin = Router::new()
        .route("/admin/dashboard", get(asy::dashboard))
        .route("/admin/books", get(ac::list_books).post(ac::create_book))
        .route("/admin/books/{id}", get(ac::get_book).put(ac::update_book).delete(ac::delete_book))
        .route("/admin/books/{id}/cover", post(ac::upload_cover))
        .route("/admin/editions/{id}", put(ac::update_edition).delete(ac::delete_edition))
        .route("/admin/editions/{id}/pdf", post(ac::upload_pdf))
        .route("/admin/editions/{id}/pages", get(ac::list_pages))
        .route("/admin/editions/{id}/validate", get(ac::validate_edition))
        .route("/admin/editions/{id}/chapters", post(ac::create_chapter))
        .route("/admin/editions/{id}/export", get(ac::export_edition))
        .route("/admin/volumes/{id}", put(ac::update_volume))
        .route("/admin/chapters/{id}", put(ac::update_chapter).delete(ac::delete_chapter))
        .route("/admin/pages/{id}", get(ac::get_page).put(ac::update_page))
        .route("/admin/pages/{id}/revisions", get(ac::page_revisions))
        .route("/admin/pages/{id}/revisions/{rev}", get(ac::revision_diff))
        .route("/admin/pages/{id}/revisions/{rev}/restore", post(ac::restore_revision))
        .route("/admin/persons", get(ac::list_persons).post(ac::create_person))
        .route("/admin/persons/{id}", put(ac::update_person).delete(ac::delete_person))
        .route("/admin/categories", post(ac::create_category))
        .route("/admin/categories/{id}", put(ac::update_category).delete(ac::delete_category))
        .route("/admin/ref/{kind}", get(ac::list_simple).post(ac::create_simple))
        .route("/admin/ref/{kind}/{id}", put(ac::update_simple).delete(ac::delete_simple))
        .route("/admin/imports", get(ac::list_imports).post(ac::upload_import))
        .route("/admin/imports/{id}", get(ac::get_import).put(ac::update_import))
        .route("/admin/imports/{id}/commit", post(ac::commit_import))
        .route("/admin/imports/{id}/rollback", post(ac::rollback_import))
        .route("/admin/users", get(asy::list_users).post(asy::create_user))
        .route("/admin/users/{id}", put(asy::update_user))
        .route("/admin/roles", get(asy::list_roles))
        .route("/admin/roles/{id}/permissions", put(asy::set_role_permissions))
        .route("/admin/settings", get(asy::get_settings))
        .route("/admin/settings/{key}", put(asy::put_setting))
        .route("/admin/analytics", get(asy::analytics))
        .route("/admin/audit", get(asy::audit_logs))
        .route("/admin/jobs", get(asy::list_jobs).post(asy::create_job))
        .route("/admin/jobs/{id}/{action}", post(asy::job_action))
        .route("/admin/index", get(asy::index_status))
        .route("/admin/health", get(asy::health));

    let max_body = state.cfg.max_upload_mb * 1024 * 1024 + 1024 * 1024;
    let cors = if state.cfg.cors_origins.is_empty() {
        CorsLayer::new()
    } else {
        let origins: Vec<HeaderValue> = state.cfg.cors_origins.iter().filter_map(|o| o.parse().ok()).collect();
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(origins))
            .allow_credentials(true)
            .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
            .allow_headers([axum::http::header::CONTENT_TYPE, HeaderName::from_static("x-csrf-token")])
    };
    let request_id = HeaderName::from_static("x-request-id");
    let timeout = Duration::from_millis(state.cfg.request_timeout_ms);

    Router::new()
        .nest("/api", public.merge(auth).merge(me).merge(admin))
        .layer(DefaultBodyLimit::max(max_body))
        .layer(CompressionLayer::new())
        .layer(TimeoutLayer::with_status_code(StatusCode::GATEWAY_TIMEOUT, timeout))
        .layer(cors)
        .layer(SetResponseHeaderLayer::overriding(HeaderName::from_static("x-content-type-options"), HeaderValue::from_static("nosniff")))
        .layer(SetResponseHeaderLayer::overriding(HeaderName::from_static("referrer-policy"), HeaderValue::from_static("strict-origin-when-cross-origin")))
        .layer(SetResponseHeaderLayer::overriding(HeaderName::from_static("x-frame-options"), HeaderValue::from_static("SAMEORIGIN")))
        .layer(SetResponseHeaderLayer::if_not_present(HeaderName::from_static("cache-control"), HeaderValue::from_static("no-store")))
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::new(request_id.clone()))
        .layer(SetRequestIdLayer::new(request_id, MakeRequestUuid))
        .layer(CatchPanicLayer::new())
        .with_state(state)
}
