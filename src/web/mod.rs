//! The HTTP handlers, one file per area of the site. `main` builds the
//! router from them; helpers shared between areas live here.

use crate::*;

use axum::{
    Json, Router,
    extract::{Form, Multipart, Path, Query, State},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use serde::Deserialize;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

mod board;
mod catalog;
mod common;
mod common_catalog;
mod export;
mod game;
mod logs;
mod minesweeper;
mod play;
mod public;
mod season_admin;
mod seasons;
mod settings;
mod signup;

pub(crate) use board::*;
pub(crate) use catalog::*;
pub(crate) use common::*;
pub(crate) use common_catalog::*;
pub(crate) use export::*;
pub(crate) use game::*;
pub(crate) use logs::*;
pub(crate) use minesweeper::*;
pub(crate) use play::*;
pub(crate) use public::*;
pub(crate) use season_admin::*;
pub(crate) use seasons::*;
pub(crate) use settings::*;
pub(crate) use signup::*;

pub(crate) use crate::clock::now as now_secs;

/// What a page only sysadmins may use answers anyone else.
pub(crate) fn sysadmin_only() -> Response {
    render::notice("Sysadmins only.", false, "/").into_response()
}

/// Send a file as an attachment named `name` (ranges, conditional requests;
/// `tests/e2e/backup.py` checks both).
pub(crate) async fn download(
    path: std::path::PathBuf,
    name: &str,
    req: axum::extract::Request,
) -> Response {
    let disposition = format!("attachment; filename=\"{name}\"");
    // ServeFile's error type is Infallible, so this can't fail.
    let Ok(mut r) =
        tower::ServiceExt::oneshot(tower_http::services::ServeFile::new(path), req).await;
    if let Ok(v) = axum::http::HeaderValue::from_str(&disposition) {
        r.headers_mut()
            .insert(axum::http::header::CONTENT_DISPOSITION, v);
    }
    r.map(axum::body::Body::new).into_response()
}

/// Build an attachment download for a seed member's bytes. The filename sent to
/// the browser is the bare member name, sanitised for the header.
pub(crate) fn download_response(member: &str, data: Vec<u8>) -> Response {
    let fname: String = member
        .rsplit('/')
        .next()
        .unwrap_or(member)
        .chars()
        .map(|c| if "\"\\\r\n".contains(c) { '_' } else { c })
        .collect();
    let mut resp = Response::new(axum::body::Body::from(data));
    let h = resp.headers_mut();
    h.insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static("application/octet-stream"),
    );
    h.insert(
        axum::http::header::CONTENT_DISPOSITION,
        axum::http::HeaderValue::from_str(&format!("attachment; filename=\"{fname}\""))
            .unwrap_or(axum::http::HeaderValue::from_static("attachment")),
    );
    resp
}

/// A page for a URL nothing answers, not the browser's own error. An API client
/// only needs the status.
async fn page_not_found(uri: axum::http::Uri) -> axum::response::Response {
    use axum::response::IntoResponse;
    if uri.path() == "/api" || uri.path().starts_with("/api/") {
        return axum::http::StatusCode::NOT_FOUND.into_response();
    }
    (
        axum::http::StatusCode::NOT_FOUND,
        render::notice("No such page.", false, "/"),
    )
        .into_response()
}

/// The same for a form's address opened as a page.
async fn method_not_allowed() -> axum::response::Response {
    use axum::response::IntoResponse;
    (
        axum::http::StatusCode::METHOD_NOT_ALLOWED,
        render::notice("That address only works from its form.", false, "/"),
    )
        .into_response()
}

/// Every route, behind the auth and rate-limit middleware and the baseline
/// response headers. `main` wraps it in the season-URL rewrite.
pub(crate) fn router(state: AppState, auth: auth::Auth, trusted_proxies: Vec<net::Cidr>) -> Router {
    let r = Router::new();
    #[cfg(feature = "demo")]
    let r = r
        .route("/demo/as/{role}", axum::routing::post(crate::demo::switch))
        .route("/demo/status", get(crate::demo::status));
    r.fallback(page_not_found)
        .route("/health", get(health))
        .route("/export/commons", get(export_commons))
        .route("/export/{season}/{key}/allowlist", get(export_allowlist))
        .route("/export/{season}/{key}/file", get(export_file))
        .route("/", get(landing))
        .route("/favicon.svg", get(favicon))
        .route("/board", get(board_view))
        .route("/board/fragment", get(board_fragment_view))
        .route("/log", get(log_view))
        .route("/log/fragment", get(log_fragment_view))
        .route("/game/{game}", get(game_view))
        .route(
            "/game/{game}/poptracker",
            post(pt_upload).layer(upload_limit()),
        )
        .route("/game/{game}/poptracker/remove", post(pt_remove))
        .route("/game/{game}/log/fragment", get(game_log_fragment))
        .route("/game/{game}/poptracker/state", get(pt_state))
        .route("/game/{game}/poptracker/asset", get(pt_asset))
        .route("/game/{game}/hints", get(game_hints))
        .route("/game/{game}/inlogic", get(game_inlogic))
        .route("/game/{game}/live", get(game_live))
        .route("/game/{game}/items", get(game_items))
        .route("/game/{game}/output", get(game_output))
        .route("/common/{key}/file/{n}", get(common_file))
        .route("/game/{game}/finish", post(game_finish))
        .route("/claim", get(claim_get).post(claim_post))
        .route("/common/{key}/ident", post(common_ident_post))
        .route("/hint", post(hint_post))
        .route("/prioritize", post(prioritize_post))
        .route("/signup", get(signup_get).post(signup_post))
        .route(
            "/signup/apworld",
            post(signup_apworld).layer(upload_limit()),
        )
        .route("/signup/check", post(signup_check))
        .route("/signup/template", get(signup_template))
        .route("/signup/delete", post(signup_delete))
        .route("/signups", get(signups_list))
        .route("/past", get(past_view))
        .route("/worlds", get(games_page))
        .route("/signup/join/{token}", get(signup_join))
        .route("/seat/{token}", get(seat_get).post(seat_post))
        .route("/signup/game/{id}/invite", post(signup_game_invite))
        .route("/signup/game/{id}/revoke", post(signup_game_revoke))
        .route("/signup/game/{id}/seat/remove", post(signup_seat_remove))
        .route("/signup/game/{id}/seat/rename", post(signup_seat_rename))
        .route("/signup/game/{id}/seat/leave", post(signup_seat_leave))
        .route("/game/{game}/invite", post(game_invite))
        .route("/game/{game}/revoke", post(game_revoke))
        .route("/signup/game/{id}", get(signup_game))
        .route("/signup/game/{id}/notes", post(signup_game_notes))
        .route("/signup/game/{id}/yaml", post(signup_game_yaml))
        .route("/admin", get(admin_view))
        .route("/admin/seasons", get(seasons_view).post(seasons_create))
        .route(
            "/admin/seasons/import",
            post(seasons_import).layer(axum::extract::DefaultBodyLimit::max(2 << 30)),
        )
        .route("/admin/bundle", get(admin_bundle))
        .route("/admin/settings", get(settings_view).post(settings_save))
        .route("/admin/settings/ap/check", post(ap_check))
        .route("/admin/settings/ap/install", post(ap_install))
        .route("/admin/settings/ap/use", post(ap_use))
        .route("/admin/settings/ap/remove", post(ap_remove))
        .route("/admin/settings/load", get(settings_load))
        .route("/admin/settings/backups/now", post(backup_now))
        .route("/admin/settings/backups/download", get(backup_download))
        .route("/admin/settings/backups/delete", post(backup_delete))
        .route("/admin/settings/export", post(admin_export_token))
        .route("/admin/mods/add", post(mods_add))
        .route("/admin/mods/remove", post(mods_remove))
        .route("/admin/signups", post(admin_signups))
        .route("/admin/generate", post(admin_generate))
        .route("/admin/regenerate", post(admin_regenerate))
        .route("/admin/test-generate", post(admin_test_generate))
        .route("/admin/generation-log", get(admin_generation_log))
        .route("/admin/clear", post(admin_clear))
        .route("/admin/delete-player", post(admin_delete_player))
        .route("/admin/delete-apworld", post(admin_delete_apworld))
        .route("/admin/worlds/approve", post(admin_world_approve))
        .route("/admin/worlds/reject", post(admin_world_reject))
        .route("/admin/worlds/to-catalog", post(admin_world_to_catalog))
        .route("/admin/worlds/update", post(admin_world_update))
        .route("/admin/catalog", get(catalog_view))
        .route("/admin/audit", get(audit_view))
        .route(
            "/admin/catalog/add",
            post(catalog_upload).layer(upload_limit()),
        )
        .route("/admin/catalog/remove", post(catalog_remove))
        .route("/admin/catalog/notes", post(catalog_notes))
        .route("/admin/catalog/offer/promote", post(catalog_offer_promote))
        .route("/admin/catalog/offer/dismiss", post(catalog_offer_dismiss))
        .route("/admin/catalog/offer/download", get(catalog_offer_download))
        .route("/admin/catalog/approval", post(catalog_approval))
        .route("/admin/common-games", get(common_catalog_view))
        .route("/admin/common-games/new", post(common_catalog_new))
        .route(
            "/admin/common-games/{key}",
            get(common_setup_view).post(common_setup_save),
        )
        .route(
            "/admin/common-games/{key}/apworld",
            post(common_setup_apworld).layer(upload_limit()),
        )
        .route(
            "/admin/common-games/{key}/download",
            post(common_setup_download).layer(common_upload_limit()),
        )
        .route(
            "/admin/common-games/{key}/remove",
            post(common_setup_remove),
        )
        .route(
            "/admin/common-games/{key}/delete",
            post(common_setup_delete),
        )
        .route("/admin/console", post(admin_console))
        .route("/admin/connect-password", post(admin_connect_password))
        .route("/admin/minesweeper", post(admin_minesweeper))
        .route("/admin/minesweeper/hints", post(admin_mine_hints))
        .route("/admin/signups/limit", post(admin_games_limit))
        .route("/admin/privacy", post(admin_privacy))
        .route("/admin/cancel", post(admin_cancel))
        .route("/admin/season/delete", post(admin_delete_season))
        .route("/admin/common", post(admin_common))
        .route("/admin/common/{key}/allowlist", get(admin_common_allowlist))
        .route("/admin/output", get(admin_output))
        .route("/admin/archive-season", post(admin_archive_season))
        .route("/season", get(season_view))
        .route("/minesweeper", get(minesweeper_page))
        .route("/minesweeper/new", post(mine_new))
        .route("/minesweeper/reveal", post(mine_reveal))
        .route("/minesweeper/state", get(mine_state))
        .route("/minesweeper/pause", post(mine_pause))
        .route("/minesweeper/leaderboard", get(mine_leaderboard))
        .route("/api/me", get(api_me))
        .route("/api/home", get(api_home))
        .route("/api/notifications", get(api_notifications))
        .route("/api/notifications/read", post(api_notifications_read))
        .merge(account::routes())
        // Rate-limit auth + expensive endpoints (inside auth: knows the account).
        // After the routes: it only reaches those already added.
        .method_not_allowed_fallback(method_not_allowed)
        // The moderator log (inside auth: knows who's asking).
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::modlog::middleware,
        ))
        .layer(axum::middleware::from_fn_with_state(
            Arc::new(ratelimit::Limiter::new(trusted_proxies)),
            ratelimit::middleware,
        ))
        // Authenticate + enforce the route tiers before any handler runs.
        .layer(axum::middleware::from_fn_with_state(auth, auth::middleware))
        // The demo build turns some of it off, whoever asks (src/demo.rs).
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            demo_guard,
        ))
        // Small bodies everywhere (YAMLs are capped at 512 KiB); only the two
        // file-upload routes get `upload_limit`.
        .layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024))
        // Dynamic HTML/JSON must never be cached (or bfcache'd) by the browser:
        // a stale page would keep running old inline JS. `no-store` also disables
        // the back/forward cache. Applied only where a handler didn't already set
        // Cache-Control, so pack assets keep their explicit immutable/no-cache.
        .layer(SetResponseHeaderLayer::if_not_present(
            axum::http::header::CACHE_CONTROL,
            axum::http::HeaderValue::from_static("no-store"),
        ))
        // Baseline security headers (previously left to the reverse proxy).
        // No strict CSP: pages rely on inline scripts; framing is same-origin.
        .layer(SetResponseHeaderLayer::if_not_present(
            axum::http::header::X_CONTENT_TYPE_OPTIONS,
            axum::http::HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            axum::http::header::X_FRAME_OPTIONS,
            axum::http::HeaderValue::from_static("SAMEORIGIN"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            axum::http::header::CONTENT_SECURITY_POLICY,
            axum::http::HeaderValue::from_static(
                "frame-ancestors 'self'; base-uri 'self'; object-src 'none'",
            ),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            axum::http::header::REFERRER_POLICY,
            axum::http::HeaderValue::from_static("same-origin"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            axum::http::HeaderName::from_static("permissions-policy"),
            axum::http::HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[cfg(feature = "demo")]
use crate::demo::guard as demo_guard;
/// Any other build passes everything through.
#[cfg(not(feature = "demo"))]
async fn demo_guard(
    State(_): State<AppState>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    next.run(req).await
}

/// Body limit for a common game's client downloads, which can be large (a
/// modpack); they stream to disk.
pub(crate) fn common_upload_limit() -> axum::extract::DefaultBodyLimit {
    axum::extract::DefaultBodyLimit::max(1 << 30)
}

/// Body limit for the file-upload routes (apworlds, PopTracker packs).
pub(crate) fn upload_limit() -> axum::extract::DefaultBodyLimit {
    axum::extract::DefaultBodyLimit::max(32 * 1024 * 1024)
}
