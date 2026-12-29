//! The public pages: home, health, favicon, `/api/me`, season summaries.

use super::*;

pub(crate) async fn health() -> &'static str {
    "ok"
}

pub(crate) async fn favicon() -> impl IntoResponse {
    (
        [
            (axum::http::header::CONTENT_TYPE, "image/svg+xml"),
            // Every page header shows it, so let browsers keep it for a day.
            (axum::http::header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        render::FAVICON,
    )
}

/// Identity for the header bar, filled client-side. `/api` is a signed-in
/// tier, so anonymous callers get the middleware's 401 JSON (with `sign_in`).
pub(crate) async fn api_me(State(st): State<AppState>, me: auth::Me) -> Json<serde_json::Value> {
    let (user, _) = me.ident();
    // The header's optional "home" pill (instance settings).
    let inst = st.db.instance().await;
    Json(serde_json::json!({
        "user": user,
        "home": inst.home_url,
        "home_label": inst.home_label(),
        // Moderators and up: the header's way into season administration.
        "admin": me.can(auth::Action::CreateSeason),
        "sign_in": st.auth.sign_in_url(),
        "sign_out": st.auth.sign_out_url(),
        // The header's mailbox: whether to make it glow.
        "unread": if me.id() == 0 { 0 } else { st.db.unread_notifications(me.id()).await },
    }))
}

/// The signed-in account's notifications, newest first (the header's mailbox).
pub(crate) async fn api_notifications(
    State(st): State<AppState>,
    me: auth::Me,
) -> Json<serde_json::Value> {
    let list = if me.id() == 0 {
        Vec::new()
    } else {
        st.db.notifications(me.id()).await
    };
    Json(serde_json::json!({ "notifications": list }))
}

#[derive(Deserialize)]
pub(crate) struct ReadForm {
    /// The newest notification the viewer saw.
    upto: i64,
}

/// Mark the account's notifications read, up to the newest it saw.
pub(crate) async fn api_notifications_read(
    State(st): State<AppState>,
    me: auth::Me,
    Form(f): Form<ReadForm>,
) -> Json<serde_json::Value> {
    if me.id() != 0 {
        st.db.mark_notifications_read(me.id(), f.upto).await;
    }
    Json(serde_json::json!({ "ok": true }))
}

/// The home page's seasons and past seasons, as `viewer` may see them:
/// (the season cards, the past seasons' cards for the Past seasons page,
/// newest first; empty when there are none).
async fn home_sections(st: &AppState, me: &auth::Me) -> (String, String) {
    // Only what this viewer can see: a private season stays off the page.
    let mut seen = Vec::new();
    for season in st.db.seasons().await {
        let mods = st.db.season_mods(season.id).await;
        if scope::can_view(st, &season, &mods, me).await {
            let manage = me.can(auth::Action::ManageSeason { mods: &mods });
            seen.push((season, manage));
        }
    }
    // The signed-in player's own games in live seasons, linked from their cards.
    let mut mine = if me.id() == 0 {
        Vec::new()
    } else {
        st.db.live_games_of(me.id()).await
    };
    let mut cards = Vec::new();
    // A draft isn't open to anyone yet, so only those who run it see its card.
    let current = seen.iter().filter(|(s, manage)| match s.state() {
        db::State::Archived => false,
        db::State::Draft => *manage,
        _ => true,
    });
    for (s, _) in current {
        let subs = st.db.submissions(s.id).await.unwrap_or_default();
        let players = subs
            .iter()
            .map(|s| s.account_id)
            .collect::<std::collections::HashSet<_>>()
            .len();
        let href = match s.state() {
            db::State::Live => format!("/s/{}/board", s.id),
            db::State::Draft => format!("/s/{}/admin", s.id),
            _ => format!("/s/{}/signup", s.id),
        };
        let member = me.id() != 0 && st.db.is_season_member(s.id, me.id()).await;
        let (own, rest): (Vec<_>, Vec<_>) = mine.into_iter().partition(|g| g.0 == s.id);
        mine = rest;
        cards.push(render::SeasonCard {
            id: s.id,
            name: s.name.clone(),
            state: s.state(),
            href,
            games: subs.len(),
            players,
            member,
            mine: own
                .into_iter()
                .map(|(season, game_id, slot, game)| render::MyGame {
                    season,
                    game_id,
                    slot,
                    game,
                })
                .collect(),
        });
    }
    // Live first, then what's coming; the newest first within each.
    let rank = |s: db::State| match s {
        db::State::Live => 0,
        db::State::Generating => 1,
        db::State::Signup => 2,
        _ => 3,
    };
    let created: std::collections::HashMap<Id, i64> =
        seen.iter().map(|(s, _)| (s.id, s.created_at)).collect();
    cards.sort_by_key(|c| (rank(c.state), std::cmp::Reverse(created[&c.id])));
    // A visitor who can still sign in may turn out to be in a private season.
    let sign_in = (me.principal().is_none() && st.auth.mode == auth::AuthMode::Native)
        .then(|| st.auth.sign_in_url());
    let mut past: Vec<(Id, String, i64)> = seen
        .iter()
        .map(|(s, _)| s)
        .filter(|s| s.state() == db::State::Archived)
        .cloned()
        .map(|s| (s.id, s.name, s.archived_at.unwrap_or(s.created_at)))
        .collect();
    past.sort_by_key(|p| std::cmp::Reverse(p.2));
    (
        render::landing_seasons(&cards, sign_in),
        render::past_seasons_cards(&past),
    )
}

/// The home page's seasons for the signed-in viewer. Under forward auth the
/// home page itself never sees an identity (it isn't behind the proxy's
/// sign-in), so it lists only open seasons and then loads these from here,
/// where the proxy has signed the request in.
pub(crate) async fn api_home(State(st): State<AppState>, me: auth::Me) -> Json<serde_json::Value> {
    let (seasons, past) = home_sections(&st, &me).await;
    Json(serde_json::json!({ "seasons": seasons, "past": past }))
}

pub(crate) async fn landing(State(st): State<AppState>, me: auth::Me) -> Html<String> {
    let (seasons_html, past_cards) = home_sections(&st, &me).await;
    // Under forward auth the page has no identity: its script asks /api/home.
    let refresh = if st.auth.mode == auth::AuthMode::ForwardAuth {
        r#"<script>bifHomeSeasons()</script>"#
    } else {
        ""
    };

    // Everything operator-specific comes from the instance settings.
    let inst = st.db.instance().await;
    Html(
        LANDING
            // Constant first, so no data inserted below can be read as it.
            .replace("/*THEMECSS*/", render::THEME_CSS)
            .replace("<!--IDENTITYJS-->", render::IDENTITY_JS)
            .replace("<!--SEASONS-->", &seasons_html)
            // The Past seasons link, once there's one to see (under forward
            // auth, the script may show it after asking /api/home).
            .replace(
                "<!--PASTHIDDEN-->",
                if past_cards.is_empty() { " hidden" } else { "" },
            )
            .replace("<!--HOMESEASONS-->", refresh)
            .replace("<!--HOMEPILL-->", &render::home_pill(&inst))
            .replace(
                "<!--TAG-->",
                &render::landing_tag(&super::settings::shown_site_address(&inst)),
            )
            .replace("<!--DISCORDS-->", &render::landing_discords(&inst.discords)),
    )
}

/// The Past seasons page: every archived season the viewer can see.
pub(crate) async fn past_view(State(st): State<AppState>, me: auth::Me) -> Html<String> {
    let (_, past_cards) = home_sections(&st, &me).await;
    Html(render::past_seasons_page(
        &past_cards,
        st.auth.mode == auth::AuthMode::ForwardAuth,
    ))
}

/// Render an archived season's detail page.
/// An archived season's frozen summary + its replayed activity log.
pub(crate) async fn season_view(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Query(q): Query<LogQuery>,
) -> Response {
    let Some(json) = st.db.season_summary(ctx.id).await else {
        return render::notice("This season hasn't been archived yet.", false, "board")
            .into_response();
    };
    match serde_json::from_str::<season::SeasonSummary>(&json) {
        Ok(summary) => {
            // The season's activity log, replayed with "x ago" frozen to the
            // season-end time rather than now.
            let kinds = selected_kinds(&q);
            let classes = selected_classes(&q);
            let filter = act_filter(&q, &kinds, &classes);
            let total = st.db.activity_count(ctx.id, &filter).await;
            let (rpp, page, pages, offset) = paginate(&q, total);
            let rows = st.db.activity_page(ctx.id, &filter, offset, rpp).await;
            let participants = st.db.activity_participants(ctx.id).await;
            let qs = filter_qs(&q);
            let lf = log_filter(&q, &participants, &qs);
            let admin = ctx.can_manage(&me).then(|| ctx.url("/admin"));
            render::season_page(&summary, &rows, page, pages, rpp, &lf, admin.as_deref())
                .into_response()
        }
        Err(_) => {
            render::notice("That season's archive is unreadable.", false, "/").into_response()
        }
    }
}
