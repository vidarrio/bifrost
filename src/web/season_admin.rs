//! The season console: lifecycle, players, worlds, moderators, connection, archive.

use super::*;
use crate::id::Id;

/// Gather everything the admin page shows and render it.
pub(crate) async fn render_admin(
    ctx: &scope::SeasonCtx,
    st: &AppState,
    me: &auth::Me,
) -> Html<String> {
    let (connected, seed, acdata) = ctx
        .rt
        .with_board(|b| {
            (
                b.connected,
                b.seed.clone(),
                b.autocomplete_data().to_string(),
            )
        })
        .unwrap_or((false, None, "{}".into()));
    let signups_open = ctx.state().accepts_signups();
    let minesweeper_on = ctx.row.minesweeper_enabled;
    let commons = common_admin(st, ctx).await;
    let connect_pw = if config::get().ap_managed {
        st.db
            .ap_passwords(ctx.id)
            .await
            .map(|p| p.0)
            .unwrap_or_default()
    } else {
        ctx.rt.ap_cfg().map(|c| c.password).unwrap_or_default()
    };
    let (running, gen_msg) = ctx
        .rt
        .with_genstate(|g| (g.0, g.1.clone()))
        .unwrap_or((false, "unknown".into()));
    let subs = st.db.submissions(ctx.id).await.unwrap_or_default();
    let mut apworlds = generate::list_apworlds(ctx.id).await;
    {
        let dirs = config::get().season(ctx.id);
        let catalog = st.db.catalog().await;
        for w in &mut apworlds {
            w.update = worlds::catalog_update(&dirs, &catalog, &w.file).map(|c| c.version.clone());
            w.in_catalog = !w.sha256.is_empty() && catalog.iter().any(|c| c.sha256 == w.sha256);
        }
    }
    // Per-player files the generator produced, with each slot's game resolved
    // from the Bifrost slots for the current seed (filename carries the slot
    // name; db carries name→game).
    let id = ctx.id;
    let outputs = tokio::task::spawn_blocking(move || generate::list_outputs(id))
        .await
        .unwrap_or_default();
    let out_slots = st.db.slots(ctx.id).await.unwrap_or_default();
    let archived = (ctx.state() == db::State::Archived).then(|| ctx.row.name.clone());
    let owner = match ctx.row.created_by {
        Some(id) => st.db.username(id).await,
        None => None,
    };
    let co_mods = st.db.co_mods(ctx.id).await;
    // Who could be added: enabled moderators and sysadmins who aren't the
    // owner or a co-moderator already.
    let candidates = st
        .db
        .accounts()
        .await
        .into_iter()
        .filter(|a| !a.disabled && auth::Role::parse(&a.role) >= auth::Role::Moderator)
        .filter(|a| Some(a.id) != ctx.row.created_by && !co_mods.iter().any(|(id, _)| *id == a.id))
        .map(|a| a.username)
        .collect();
    let mods = render::SeasonMods {
        owner,
        co_mods,
        candidates,
        idp_roles: st.auth.mode == auth::AuthMode::ForwardAuth
            && !st.auth.fwd.role_groups.is_empty(),
    };
    render::admin_page(
        &ctx.row,
        &mods,
        connected,
        seed.as_deref(),
        signups_open,
        minesweeper_on,
        &commons,
        &connect_pw,
        running,
        &gen_msg,
        &subs,
        &apworlds,
        &st.db.world_requests(ctx.id).await,
        me.can(auth::Action::ManageInstance),
        &acdata,
        archived.as_deref(),
        &outputs,
        &out_slots,
        st.seasons
            .connect_address(&ctx.row, &st.db.instance().await.domain)
            .as_deref(),
        config::get().ap_managed,
        crate::generate::last_generation(ctx.id).await.as_ref(),
    )
}

pub(crate) async fn admin_view(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
) -> Response {
    let (_me, is_admin) = ctx.ident(&me);
    if !is_admin {
        return render::notice("Admins only.", false, "board").into_response();
    }
    render_admin(&ctx, &st, &me).await.into_response()
}

#[derive(Deserialize)]
pub(crate) struct SignupsForm {
    pub(crate) open: String,
}

/// Open (draft → signup) or close (signup → draft) the season's signups.
pub(crate) async fn admin_signups(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<SignupsForm>,
) -> Response {
    let (_me, is_admin) = ctx.ident(&me);
    if is_admin {
        let to = if f.open == "1" {
            db::State::Signup
        } else {
            db::State::Draft
        };
        if ctx.state() != to
            && let Err(e) = st.db.transition(ctx.id, to, crate::clock::now()).await
        {
            return render::notice(&e.to_string(), false, "admin").into_response();
        }
    }
    Redirect::to(&ctx.url("/admin")).into_response()
}

pub(crate) async fn admin_generate(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
) -> Redirect {
    let (_me, is_admin) = ctx.ident(&me);
    if is_admin {
        let start = ctx.rt.with_genstate(|g| {
            if g.0 {
                return false;
            }
            g.0 = true;
            g.1 = "Starting…".into();
            true
        }) == Some(true);
        if start {
            let (db, rts, id) = (st.db.clone(), st.seasons.clone(), ctx.id);
            tokio::spawn(async move { generate::run(db, rts, id).await });
        }
    }
    Redirect::to(&ctx.url("/admin"))
}

/// Run a test generation, leaving out the signups ticked (`exclude`).
pub(crate) async fn admin_test_generate(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    body: axum::body::Bytes,
) -> Response {
    // The ticked boxes, if any (no box ticked can mean no body at all).
    let fields: Vec<(String, String)> = serde_urlencoded::from_bytes(&body).unwrap_or_default();
    let (_me, is_admin) = ctx.ident(&me);
    if !is_admin {
        return render::notice("Admins only.", false, "board").into_response();
    }
    if !matches!(ctx.state(), db::State::Draft | db::State::Signup) {
        return render::notice(
            "A test generation runs only before the season is generated.",
            false,
            "admin",
        )
        .into_response();
    }
    let left_out: Vec<Id> = fields
        .iter()
        .filter(|(k, _)| k == "exclude")
        .filter_map(|(_, v)| v.parse().ok())
        .collect();
    let start = ctx.rt.with_genstate(|g| {
        if g.0 {
            return false;
        }
        g.0 = true;
        g.1 = "Test generation: starting…".into();
        true
    }) == Some(true);
    if start {
        let (db, rts, id) = (st.db.clone(), st.seasons.clone(), ctx.id);
        tokio::spawn(async move { generate::test_run(db, rts, id, left_out).await });
    }
    Redirect::to(&ctx.url("/admin")).into_response()
}

/// The last generation's log, as a text file.
pub(crate) async fn admin_generation_log(ctx: scope::SeasonCtx, me: auth::Me) -> Response {
    let (_me, is_admin) = ctx.ident(&me);
    if !is_admin {
        return render::notice("Admins only.", false, "board").into_response();
    }
    match generate::last_generation(ctx.id).await {
        Some((_, log)) => {
            download_response(&format!("generation-{}.log", ctx.id), log.into_bytes())
        }
        None => render::notice("No generation has run yet.", false, "admin").into_response(),
    }
}

pub(crate) async fn admin_regenerate(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
) -> Redirect {
    let (_me, is_admin) = ctx.ident(&me);
    if is_admin {
        // A re-roll replaces a live season's seed.
        if !ctx.state().is_live() {
            ctx.rt.with_genstate(|g| {
                if !g.0 {
                    g.1 = "Regenerate re-rolls a live season. Generate it first.".into();
                }
            });
            return Redirect::to(&ctx.url("/admin"));
        }
        let start = ctx.rt.with_genstate(|g| {
            if g.0 {
                return false;
            }
            g.0 = true;
            g.1 = "Starting…".into();
            true
        }) == Some(true);
        if start {
            // Looked at again now it's claimed: a cancel may have finished just before.
            if !st
                .db
                .season(ctx.id)
                .await
                .is_some_and(|r| r.state().is_live())
            {
                ctx.rt.with_genstate(|g| {
                    g.0 = false;
                    g.1 = "Regenerate re-rolls a live season. Generate it first.".into();
                });
                return Redirect::to(&ctx.url("/admin"));
            }
            let (db, rts, id) = (st.db.clone(), st.seasons.clone(), ctx.id);
            tokio::spawn(async move { generate::regenerate(db, rts, id).await });
        }
    }
    Redirect::to(&ctx.url("/admin"))
}

/// Delete the season's signup queue: its `submission` rows and their files.
pub(crate) async fn clear_signups(st: &AppState, season: Id) {
    if let Ok(files) = st.db.clear_submissions(season).await {
        for f in files {
            remove_yaml(&f).await;
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct ClearForm {
    pub(crate) what: String,
}

pub(crate) async fn admin_clear(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<ClearForm>,
) -> Response {
    let (_me, is_admin) = ctx.ident(&me);
    if !is_admin {
        return render::notice("Admins only.", false, "board").into_response();
    }
    let id = ctx.id;
    let pre_gen = matches!(ctx.state(), db::State::Draft | db::State::Signup);
    match f.what.as_str() {
        // A re-roll needs a live season's worlds.
        "apworlds" if !pre_gen => {
            return render::notice(LOCKED_WORLDS, false, "admin").into_response();
        }
        "apworlds" => {
            let _ = generate::clear_apworlds(id).await;
            worlds::clear_pending(&st.db, id).await;
        }
        // Once generated the games are in the seed, and their players stay.
        "signups" if !pre_gen => {
            return render::notice(
                "The season is generated, so its signups stay.",
                false,
                "admin",
            )
            .into_response();
        }
        "signups" => clear_signups(&st, id).await,
        _ => {}
    }
    Redirect::to(&ctx.url("/admin")).into_response()
}

#[derive(Deserialize)]
pub(crate) struct ArchiveForm {
    pub(crate) name: Option<String>,
}

/// Archive a live season (live → archived): freeze its roster, per-game
/// standings (goaled + checks) and minesweeper leaderboards for the Past
/// Seasons page, write the raw replayable bundle, and stop its workers.
pub(crate) async fn admin_archive_season(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<ArchiveForm>,
) -> Response {
    let (_me, is_admin) = ctx.ident(&me);
    if !is_admin {
        return render::notice("Admins only.", false, "admin").into_response();
    }
    // Snapshot the live board under one lock: seed, per-slot figures, and the
    // AP slot -> primary player name map (to put the lead seat first).
    let Some((snap, ap_names, board_seed)) = ctx.rt.with_board(|b| {
        let names: HashMap<i64, String> =
            b.slots.iter().map(|(k, s)| (*k, s.name.clone())).collect();
        (b.snapshot(), names, b.seed.clone())
    }) else {
        return render::notice("Board is busy. Try again.", false, "admin").into_response();
    };
    if !ctx.state().is_live() {
        return render::notice("Only a live season can be archived.", false, "admin")
            .into_response();
    }
    let Some(_claim) = SeasonClaim::take(&ctx, None) else {
        return season_busy();
    };
    let seed = ctx.row.seed.clone().unwrap_or_default();
    // The standings come from the live board: refuse until it has seen this
    // season's room (just after a restart, or while the server is down or
    // loading, every game would be frozen at 0 checks — and archiving is final).
    if seed.is_empty() || board_seed.as_deref() != Some(seed.as_str()) || ap_names.is_empty() {
        return render::notice(
            "The live board isn't connected to this season's game yet. Try again once it shows the game's progress.",
            false,
            "admin",
        )
        .into_response();
    }
    let slots = st.db.slots(ctx.id).await.unwrap_or_default();
    if slots.is_empty() {
        return render::notice(
            "No slots to archive for the current season.",
            false,
            "admin",
        )
        .into_response();
    }

    // Group the season's Bifrost slots by AP slot (one game each; co-op slots
    // share an ap_slot), gathering the seat names and final standing.
    let mut games: Vec<season::SeasonGame> = Vec::new();
    let mut order: Vec<i64> = Vec::new();
    let mut by_slot: HashMap<i64, (String, Vec<String>)> = HashMap::new();
    for s in &slots {
        let e = by_slot.entry(s.ap_slot).or_insert_with(|| {
            order.push(s.ap_slot);
            (s.game.clone(), Vec::new())
        });
        e.1.push(s.name.clone());
    }
    let mut player_total = 0usize;
    for ap_slot in &order {
        let (game, mut names) = by_slot.remove(ap_slot).unwrap();
        names.sort_by_key(|n| n.to_ascii_lowercase());
        // Primary (the AP slot's own player) first.
        if let Some(lead) = ap_names.get(ap_slot)
            && let Some(pos) = names.iter().position(|n| n.eq_ignore_ascii_case(lead))
        {
            let p = names.remove(pos);
            names.insert(0, p);
        }
        player_total += names.len();
        let live = snap.ap.get(ap_slot);
        let checks = live.map(|a| a.sent).unwrap_or(0);
        let total = live.map(|a| a.world_size).unwrap_or(0);
        let pct = if total > 0 {
            ((checks * 100) / total as u64) as u32
        } else {
            0
        };
        // Same three-way status the live board shows (goaled / released / —),
        // so a dropped-out player reads "released" on the archive too.
        let (status, label) = live.map(render::card_status).unwrap_or(("idle", "—"));
        games.push(season::SeasonGame {
            game,
            players: names,
            status: status.to_string(),
            label: label.to_string(),
            checks,
            total,
            pct,
        });
    }
    games.sort_by(|a, b| {
        a.game
            .to_ascii_lowercase()
            .cmp(&b.game.to_ascii_lowercase())
    });

    // Freeze this season's minesweeper leaderboards (same shape as the live
    // seasonal board: top 10, rate needs ≥5 games).
    let mut minesweeper = Vec::new();
    for (kind, label) in [("standard", "Normal"), ("expert", "Expert")] {
        let time = st.db.mine_leaders_time(Some(ctx.id), kind, 10).await;
        let rate = st.db.mine_leaders_rate(Some(ctx.id), kind, 5, 10).await;
        minesweeper.push(season::MineBoard {
            kind: kind.to_string(),
            label: label.to_string(),
            time,
            rate,
        });
    }

    let name = f
        .name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| ctx.row.name.clone());
    let now = crate::clock::now();
    let summary = season::SeasonSummary {
        name: name.clone(),
        seed: seed.clone(),
        finalized_at: now,
        player_count: player_total,
        games,
        minesweeper,
    };
    let json = serde_json::to_string(&summary).unwrap_or_default();
    if name != ctx.row.name {
        let _ = st.db.rename_season(ctx.id, &name).await;
    }
    if let Err(e) = st.db.set_season_summary(ctx.id, &json).await {
        return render::notice(&format!("Archive failed: {e}"), false, "admin").into_response();
    }

    // Also produce the raw replayable bundle (multidata, save, YAMLs, apworlds,
    // journal, roster) — Bifrost owns the dump; the host script only imports it
    // to Nextcloud. Best-effort: the displayable archive already succeeded.
    let season_txt = {
        let mut t = format!(
            "name: {}\nseed: {}\narchived_utc: {}\n\nroster (game: status, players):\n",
            summary.name,
            summary.seed,
            fmt_utc(now),
        );
        for g in &summary.games {
            t.push_str(&format!(
                "  {}: {}, {}\n",
                g.game,
                g.label,
                g.players.join(" & ")
            ));
        }
        t
    };
    let manifest = archive::Manifest::new(&ctx.row, &summary.name, &seed, now);
    match archive::bundle_season(ctx.id, &seed, &season_txt, &manifest, &summary).await {
        Ok(path) => tracing::info!("season bundle written: {path}"),
        Err(e) => tracing::warn!("season bundle failed (summary saved): {e}"),
    }
    if let Err(e) = st.db.transition(ctx.id, db::State::Archived, now).await {
        return render::notice(
            &format!("Summary saved, but archiving failed: {e}"),
            false,
            "admin",
        )
        .into_response();
    }
    st.seasons.stop(ctx.id).await;
    apinstall::pin(ctx.id, None);

    Redirect::to(&ctx.url("/season")).into_response()
}

#[derive(Deserialize)]
pub(crate) struct ModAddForm {
    /// The account to add. The field is `who`, not `username`, so password
    /// managers don't take it for a login; `username` still works.
    #[serde(alias = "username")]
    pub(crate) who: String,
}

/// Add a co-moderator (an account with the moderator role or higher).
pub(crate) async fn mods_add(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<ModAddForm>,
) -> Response {
    if !ctx.can_manage(&me) {
        return render::notice("Only this season's moderators can do that.", false, "admin")
            .into_response();
    }
    let target = st.db.account_by_name(f.who.trim()).await;
    match target {
        Some(a) if auth::Role::parse(&a.role) >= auth::Role::Moderator && !a.disabled => {
            let _ = st.db.add_co_mod(ctx.id, a.id).await;
            Redirect::to(&ctx.url("/admin")).into_response()
        }
        Some(_) => render::notice(
            "That account isn't a moderator. A sysadmin can change its role under users & links.",
            false,
            "admin",
        )
        .into_response(),
        None => render::notice("No such account.", false, "admin").into_response(),
    }
}

#[derive(Deserialize)]
pub(crate) struct ModRemoveForm {
    pub(crate) account_id: i64,
}

pub(crate) async fn mods_remove(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<ModRemoveForm>,
) -> Response {
    if !ctx.can_manage(&me) {
        return render::notice("Only this season's moderators can do that.", false, "admin")
            .into_response();
    }
    let _ = st.db.remove_co_mod(ctx.id, f.account_id).await;
    Redirect::to(&ctx.url("/admin")).into_response()
}

pub(crate) async fn admin_delete_player(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<DelForm>,
) -> Redirect {
    let my_id = me.id();
    let (_me, is_admin) = ctx.ident(&me);
    if is_admin
        && let Ok(Some(yaml_file)) = st.db.delete_submission(ctx.id, f.id, my_id, true).await
    {
        remove_yaml(&yaml_file).await;
    }
    Redirect::to(&ctx.url("/admin"))
}

#[derive(Deserialize)]
pub(crate) struct ApworldForm {
    pub(crate) name: String,
    /// On approval, by a sysadmin: add it to the catalog too.
    #[serde(default)]
    pub(crate) catalog: Option<String>,
    /// On approval: replace the season's world for the game even if this
    /// isn't declared newer.
    #[serde(default)]
    pub(crate) force: Option<String>,
}

const LOCKED_WORLDS: &str = "A generated season's apworlds are locked: a re-roll needs them.";

pub(crate) async fn admin_delete_apworld(
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<ApworldForm>,
) -> Response {
    let (_me, is_admin) = ctx.ident(&me);
    if is_admin && !matches!(ctx.state(), db::State::Draft | db::State::Signup) {
        return render::notice(LOCKED_WORLDS, false, "admin").into_response();
    }
    if is_admin {
        let _ = generate::delete_apworld(ctx.id, &f.name).await;
    }
    Redirect::to(&ctx.url("/admin")).into_response()
}

/// Approve a pending apworld upload (season moderator or sysadmin).
pub(crate) async fn admin_world_approve(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<ApworldForm>,
) -> Response {
    let (who, is_admin) = ctx.ident(&me);
    if !is_admin {
        return render::notice("Admins only.", false, "board").into_response();
    }
    if !matches!(ctx.state(), db::State::Draft | db::State::Signup) {
        return render::notice(LOCKED_WORLDS, false, "admin").into_response();
    }
    let req = match worlds::approve_with(&st.db, ctx.id, &f.name, &who, f.force.is_some()).await {
        Ok(req) => req,
        Err(e) => return render::notice(&e, false, "admin").into_response(),
    };
    crate::notify::world_decided(&st.db, ctx.id, &req.uploaded_by, &req.file, true, &who).await;
    // A sysadmin's approval can add it to the catalog at once; a season
    // moderator's offers it to the sysadmins instead.
    if !me.can(auth::Action::ManageInstance) {
        worlds::offer_approved(&st.db, ctx.id, &req, &who).await;
        return Redirect::to(&ctx.url("/admin")).into_response();
    }
    if f.catalog.is_none() {
        return Redirect::to(&ctx.url("/admin")).into_response();
    }
    match worlds::catalog_add_installed(&st.db, ctx.id, &req.file, &who).await {
        Ok(added) => render::notice(
            &format!("Approved {}. {}", req.file, added.message()),
            true,
            "admin",
        )
        .into_response(),
        Err(e) => render::notice(
            &format!(
                "Approved {}, but it wasn't added to the catalog: {e}",
                req.file
            ),
            false,
            "admin",
        )
        .into_response(),
    }
}

pub(crate) async fn admin_world_reject(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<ApworldForm>,
) -> Response {
    let (who, is_admin) = ctx.ident(&me);
    if !is_admin {
        return render::notice("Admins only.", false, "board").into_response();
    }
    match worlds::reject(&st.db, ctx.id, &f.name, &who).await {
        Ok(req) => {
            crate::notify::world_decided(&st.db, ctx.id, &req.uploaded_by, &req.file, false, &who)
                .await;
            Redirect::to(&ctx.url("/admin")).into_response()
        }
        Err(e) => render::notice(&e, false, "admin").into_response(),
    }
}

/// Update an installed world to the catalog's newer version of its game.
pub(crate) async fn admin_world_update(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<ApworldForm>,
) -> Response {
    let (who, is_admin) = ctx.ident(&me);
    if !is_admin {
        return render::notice("Admins only.", false, "board").into_response();
    }
    if !matches!(ctx.state(), db::State::Draft | db::State::Signup) {
        return render::notice(LOCKED_WORLDS, false, "admin").into_response();
    }
    match worlds::update_from_catalog(&st.db, ctx.id, &f.name, &who).await {
        Ok(msg) => render::notice(&msg, true, "admin").into_response(),
        Err(e) => render::notice(&e, false, "admin").into_response(),
    }
}

/// Add a world installed in this season to the instance catalog (sysadmin).
pub(crate) async fn admin_world_to_catalog(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<ApworldForm>,
) -> Response {
    if !me.can(auth::Action::ManageInstance) {
        return render::notice("Sysadmins only.", false, "admin").into_response();
    }
    let (who, _) = ctx.ident(&me);
    match worlds::catalog_add_installed(&st.db, ctx.id, &f.name, &who).await {
        Ok(added) if added.replaced.is_empty() => Redirect::to(&ctx.url("/admin")).into_response(),
        Ok(added) => render::notice(&added.message(), true, "admin").into_response(),
        Err(e) => render::notice(&e, false, "admin").into_response(),
    }
}

// ---- the apworld catalog (instance, sysadmin) ----

#[derive(Deserialize)]
pub(crate) struct ConsoleForm {
    pub(crate) cmd: String,
}

/// Run a server command as admin and return its output as JSON, so the admin
/// page can append it to a live log without a page reload.
pub(crate) async fn admin_console(
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<ConsoleForm>,
) -> Json<serde_json::Value> {
    let (_me, is_admin) = ctx.ident(&me);
    if !is_admin {
        return Json(serde_json::json!({"ok": false, "output": "Admins only."}));
    }
    let cmd = f.cmd.trim().to_string();
    #[cfg(feature = "demo")]
    if crate::demo::is_protected(&ctx.id) && !crate::demo::console_ok(&cmd) {
        return Json(serde_json::json!({
            "cmd": cmd,
            "ok": false,
            "output": "On the demo's own seasons the console only runs /help, /players, /status and /license. Make a season of your own to try the rest."
        }));
    }
    // A plain `/send <player> <item>` grants a duplicate and leaves the item's
    // location (and any hint) untouched. If that item has an active hint, deliver
    // it from its real location instead (`/send_location`), which also marks the
    // hint found — matching the expectation that sending an item resolves it.
    let effective = ctx
        .rt
        .with_board(|b| {
            let rest = cmd.strip_prefix("/send ")?.trim();
            let (player, item) = rest.split_once(char::is_whitespace)?;
            let (finder, loc) = b.send_to_location(player.trim(), item.trim())?;
            Some(format!("/send_location {finder} {loc}"))
        })
        .flatten()
        .unwrap_or_else(|| cmd.clone());
    let output = match ctx.rt.ap_cfg().as_ref() {
        Some(cfg) => {
            match ap::send_admin(
                &cfg.url,
                &cfg.slot,
                &cfg.password,
                &cfg.admin_password,
                &effective,
            )
            .await
            {
                Ok(lists) => {
                    let text = ctx
                        .rt
                        .with_board(|b| {
                            lists
                                .iter()
                                .map(|p| ap::resolve_parts(b, p))
                                .collect::<Vec<_>>()
                                .join("\n")
                        })
                        .unwrap_or_default();
                    if text.trim().is_empty() {
                        // Several server commands (/hint, /send, /option, /collect,
                        // /release …) succeed silently — they act on the room and
                        // broadcast to players but return no console text. An empty
                        // reply here is normal, not a failure.
                        "(command accepted but gave no console output; some commands like /hint and /send are silent on success and just broadcast to the room)".to_string()
                    } else {
                        text
                    }
                }
                Err(e) => format!("error: {e}"),
            }
        }
        None => "AP connection not configured.".to_string(),
    };
    Json(serde_json::json!({"ok": true, "cmd": cmd, "output": output}))
}

#[derive(Deserialize)]
pub(crate) struct ConnPwForm {
    /// The new connect password. The field is `connect_pw`, not `password`,
    /// so a password manager doesn't fill in the moderator's own account
    /// password (or offer to save this as a login); `password` still works.
    /// Either name is kept out of the moderator log.
    #[serde(alias = "password")]
    pub(crate) connect_pw: String,
}

pub(crate) async fn admin_connect_password(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<ConnPwForm>,
) -> Response {
    let managed = config::get().ap_managed;
    // Managed: the password is the season's own; external: it's the shared
    // server's, an instance setting.
    let allowed = if managed {
        ctx.can_manage(&me)
    } else {
        me.can(auth::Action::ManageInstance)
    };
    if !allowed {
        return render::notice("Admins only.", false, "board").into_response();
    }
    let pw = f.connect_pw.trim().to_string();
    if !(3..=64).contains(&pw.len())
        || !pw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return render::notice(
            "Password must be 3–64 characters: letters, numbers, - or _ only.",
            false,
            "admin",
        )
        .into_response();
    }
    if managed {
        // Stored with the season (used whenever its server starts) and applied
        // to the running server's console right away — no restart.
        if let Err(e) = st.db.set_ap_password(ctx.id, &pw).await {
            return render::notice(&format!("Couldn't save it: {e}"), false, "admin")
                .into_response();
        }
        st.seasons.set_connect_password(ctx.id, &pw);
        let cmd = format!("/option password {pw}");
        let applied = st.seasons.console(ctx.id, &cmd).await;
        let msg = if applied {
            "Connect password updated on the running server."
        } else {
            "Connect password saved. It applies when this season's server starts."
        };
        return render::notice(msg, true, "admin").into_response();
    }
    let Some(cfg) = ctx.rt.ap_cfg() else {
        return render::notice("AP connection isn't configured.", false, "admin").into_response();
    };
    // Is a season actually live right now (tracker connected to a running
    // server)? Between seasons there's nothing to set the password ON — the
    // value just needs persisting so the next generated/loaded season uses it.
    let live = ctx.rt.with_board(|b| b.connected).unwrap_or(false);
    // Best-effort set it on the running server first (bifrost's env is still the
    // old one, so this connection still authenticates). If a season IS live and
    // this fails, bail WITHOUT persisting — otherwise bifrost would restart with
    // the new password in its env and be unable to reconnect to the still-running
    // old-password server. If no season is live, a failure here is expected
    // (nothing to connect to), so fall through and persist for the next season.
    if let Err(e) = ap::send_admin(
        &cfg.url,
        &cfg.slot,
        &cfg.password,
        &cfg.admin_password,
        &format!("/option password {pw}"),
    )
    .await
        && live
    {
        return render::notice(
            &format!("Couldn't set it on the running server: {e}"),
            false,
            "admin",
        )
        .into_response();
    }
    // Persist after a short delay so this response reaches the browser before the
    // root helper restarts bifrost (writing the request file triggers it: a
    // host-side path unit persists it to host.yaml + the service env).
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        let line = format!("{pw}\n");
        let _ = tokio::fs::write(config::get().connpw_request_file(), line).await;
    });
    let msg = if live {
        "Connect password updated. Bifrost is restarting to apply it everywhere. Give it a few seconds, then reload."
    } else {
        "No season is live, so the connect password was saved to the server config. It'll apply to the next season you generate. Bifrost is restarting; give it a few seconds, then reload."
    };
    render::notice(msg, true, "admin").into_response()
}

pub(crate) async fn admin_minesweeper(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<SignupsForm>,
) -> Redirect {
    let (_me, is_admin) = ctx.ident(&me);
    if is_admin {
        let _ = st.db.set_minesweeper_enabled(ctx.id, f.open == "1").await;
    }
    Redirect::to(&ctx.url("/admin"))
}

#[derive(Deserialize)]
pub(crate) struct MineHintsForm {
    pub(crate) hints: String,
}

#[derive(Deserialize)]
pub(crate) struct GamesLimitForm {
    games: String,
}

/// Set how many games a player may sign up with (0 = no limit).
pub(crate) async fn admin_games_limit(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<GamesLimitForm>,
) -> Response {
    let (_me, is_admin) = ctx.ident(&me);
    if !is_admin {
        return Redirect::to(&ctx.url("/admin")).into_response();
    }
    let max = db::MAX_GAMES_LIMIT;
    match f.games.trim().parse::<i64>() {
        Ok(n) if (0..=max).contains(&n) => {
            let _ = st.db.set_max_games(ctx.id, n).await;
            Redirect::to(&ctx.url("/admin")).into_response()
        }
        _ => render::notice(
            &format!("The games limit must be a whole number from 0 (no limit) to {max}."),
            false,
            "admin",
        )
        .into_response(),
    }
}

/// Set the season's cap on minesweeper bonus hints (0 = no cap).
pub(crate) async fn admin_mine_hints(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<MineHintsForm>,
) -> Response {
    let (_me, is_admin) = ctx.ident(&me);
    if !is_admin {
        return Redirect::to(&ctx.url("/admin")).into_response();
    }
    let max = db::MAX_DAILY_HINTS;
    match f.hints.trim().parse::<i64>() {
        Ok(n) if (0..=max).contains(&n) => {
            let _ = st.db.set_mine_daily_hints(ctx.id, n).await;
            Redirect::to(&ctx.url("/admin")).into_response()
        }
        _ => render::notice(
            &format!("The bonus-hint limit must be a whole number from 0 (no limit) to {max}."),
            false,
            "admin",
        )
        .into_response(),
    }
}

#[derive(Deserialize)]
pub(crate) struct OutputQuery {
    pub(crate) file: String,
}

/// Stream one generated per-player file (or the spoiler) out of the current
/// seed zip as a download. Admin-only (also behind the admin-gated Traefik
/// router); `generate::read_output` validates the member is really in the zip.
pub(crate) async fn admin_output(
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Query(q): Query<OutputQuery>,
) -> Response {
    let (_me, is_admin) = ctx.ident(&me);
    if !is_admin {
        return render::notice("Admins only.", false, "board").into_response();
    }
    let member = q.file.clone();
    let id = ctx.id;
    let bytes = tokio::task::spawn_blocking(move || generate::read_output(id, &member))
        .await
        .ok()
        .flatten();
    let Some(data) = bytes else {
        return render::notice("No such output file in the current seed.", false, "admin")
            .into_response();
    };
    download_response(&q.file, data)
}

#[derive(Deserialize)]
pub(crate) struct PrivacyForm {
    what: String,
    private: String,
}

/// Who can see the season: its pages after generation, and its signups. Turning
/// private signups on, or doing so again, makes a new link.
pub(crate) async fn admin_privacy(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<PrivacyForm>,
) -> Redirect {
    let (_me, is_admin) = ctx.ident(&me);
    let private = match f.private.as_str() {
        "0" => false,
        "1" => true,
        _ => return Redirect::to(&ctx.url("/admin")),
    };
    if is_admin {
        let res = match f.what.as_str() {
            "live" => st.db.set_private_live(ctx.id, private).await,
            "signup" => st.db.set_private_signup(ctx.id, private).await,
            _ => Ok(()),
        };
        if let Err(e) = res {
            tracing::warn!("season {} privacy: {e}", ctx.id);
        }
    }
    Redirect::to(&ctx.url("/admin"))
}

#[derive(Deserialize)]
pub(crate) struct TypedNameForm {
    #[serde(default)]
    name: String,
}

fn name_mismatch() -> Response {
    render::notice(
        "To confirm, type the season's name exactly.",
        false,
        "admin",
    )
    .into_response()
}

/// The season, claimed against generation, re-rolls, archiving and each other.
/// Dropping it gives the claim up, however the holder ended.
struct SeasonClaim(Arc<runtime::SeasonRt>);

impl SeasonClaim {
    /// `None` if something else has the season. `doing`, if given, is what the admin
    /// page shows meanwhile.
    fn take(ctx: &scope::SeasonCtx, doing: Option<&str>) -> Option<Self> {
        ctx.rt
            .with_genstate(|g| {
                if g.0 {
                    return false;
                }
                g.0 = true;
                if let Some(d) = doing {
                    g.1 = d.to_string();
                }
                true
            })
            .unwrap_or(false)
            .then(|| SeasonClaim(ctx.rt.clone()))
    }

    fn say(&self, msg: &str) {
        self.0.with_genstate(|g| g.1 = msg.to_string());
    }
}

impl Drop for SeasonClaim {
    fn drop(&mut self) {
        self.0.with_genstate(|g| g.0 = false);
    }
}

fn season_busy() -> Response {
    render::notice("It's busy: wait for that to finish.", false, "admin").into_response()
}

fn typed_name_matches(ctx: &scope::SeasonCtx, typed: &str) -> bool {
    typed.trim() == ctx.row.name.trim()
}

/// Cancel generation: a live season goes back to signups, as if never generated.
/// The server stops first, so nothing writes to what's being cleared.
pub(crate) async fn admin_cancel(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<TypedNameForm>,
) -> Response {
    if !ctx.can_manage(&me) {
        return render::notice("Admins only.", false, "board").into_response();
    }
    if !typed_name_matches(&ctx, &f.name) {
        return name_mismatch();
    }
    if !ctx.state().is_live() {
        return render::notice("Only a live season can be cancelled.", false, "admin")
            .into_response();
    }
    let Some(claim) = SeasonClaim::take(&ctx, Some("Cancelling…")) else {
        return season_busy();
    };
    // On its own task: a client hanging up mustn't leave it half done.
    let who = me.username();
    let done = tokio::spawn(async move {
        st.seasons.stop(ctx.id).await;
        match st.db.cancel_generation(ctx.id).await {
            Ok(true) => {}
            Ok(false) => {
                claim.say("idle");
                return render::notice("Only a live season can be cancelled.", false, "admin")
                    .into_response();
            }
            Err(e) => {
                // Nothing changed, so it's still live: bring it back up.
                tracing::warn!("cancelling season {}: {e}", ctx.id);
                st.seasons.start_live(ctx.id).await;
                claim.say("idle");
                return render::notice("Couldn't cancel it.", false, "admin").into_response();
            }
        }
        generate::clear_save(ctx.id).await;
        generate::clear_world(ctx.id).await;
        generate::clear_logs(ctx.id).await;
        if let Err(e) = generate::clear_player_yamls(ctx.id).await {
            tracing::warn!("cancelling season {}: staged YAMLs: {e}", ctx.id);
        }
        ptrack::remove_season(ctx.id);
        apinstall::pin(ctx.id, None);
        claim.say("Cancelled: back to signups.");
        tracing::info!("season {} cancelled back to signups by {who}", ctx.id);
        Redirect::to(&ctx.url("/admin")).into_response()
    });
    done.await
        .unwrap_or_else(|_| render::notice("Couldn't cancel it.", false, "admin").into_response())
}

/// Delete a season and everything of it. Its moderators can before generation,
/// and while it's live (finishing it without archiving, a test season say); a
/// finished season is history, so that's for sysadmins.
pub(crate) async fn admin_delete_season(
    State(st): State<AppState>,
    ctx: scope::SeasonCtx,
    me: auth::Me,
    Form(f): Form<TypedNameForm>,
) -> Response {
    if !ctx.can_manage(&me) {
        return render::notice("Admins only.", false, "board").into_response();
    }
    let sysadmin = me.can(auth::Action::ManageInstance);
    match ctx.state() {
        db::State::Draft | db::State::Signup => {}
        db::State::Archived if sysadmin => {}
        db::State::Archived => {
            return render::notice(
                "Only a sysadmin can delete a finished season.",
                false,
                "admin",
            )
            .into_response();
        }
        // Finishing without archiving: a test season, say.
        db::State::Live => {}
        db::State::Generating => {
            return render::notice("It's generating: wait for that to finish.", false, "admin")
                .into_response();
        }
    }
    if !typed_name_matches(&ctx, &f.name) {
        return name_mismatch();
    }
    let Some(claim) = SeasonClaim::take(&ctx, Some("Deleting…")) else {
        return season_busy();
    };
    // On its own task: a client hanging up mustn't leave it half done.
    let who = me.username();
    let live = ctx.state().is_live();
    // An archive or a cancel may have finished between reading the season and
    // taking the claim: go by its state now.
    if st.db.season(ctx.id).await.map(|r| r.state()) != Some(ctx.state()) {
        claim.say("idle");
        return render::notice("The season changed meanwhile: look again.", false, "admin")
            .into_response();
    }
    let done = tokio::spawn(async move {
        // A live season's server stops first, and comes back if the delete fails.
        if live {
            st.seasons.stop(ctx.id).await;
        }
        let deleted = if live {
            st.db.delete_live_season(ctx.id).await
        } else {
            st.db.delete_season(ctx.id, sysadmin).await
        };
        match deleted {
            Ok(true) => {}
            outcome => {
                if let Err(e) = &outcome {
                    tracing::warn!("deleting season {}: {e}", ctx.id);
                }
                // A database error changed nothing, so it's still live: bring it back.
                if live && outcome.is_err() {
                    st.seasons.start_live(ctx.id).await;
                }
                claim.say("idle");
                return render::notice("Couldn't delete it.", false, "admin").into_response();
            }
        }
        st.seasons.forget(ctx.id).await;
        if let Err(e) = tokio::fs::remove_dir_all(&ctx.dirs().root).await
            && e.kind() != std::io::ErrorKind::NotFound
        {
            // The season is gone by now; say what's left for the operator to remove.
            tracing::warn!("season {} deleted, but not its files: {e}", ctx.id);
        }
        ptrack::remove_season(ctx.id);
        apinstall::pin(ctx.id, None);
        if let Some(p) = ctx.row.seed.as_deref().and_then(archive::bundle_path) {
            let _ = tokio::fs::remove_file(p).await;
        }
        tracing::info!("season {} “{}” deleted by {who}", ctx.id, ctx.row.name);
        Redirect::to("/admin/seasons").into_response()
    });
    done.await
        .unwrap_or_else(|_| render::notice("Couldn't delete it.", false, "admin").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renamed_fields_still_take_their_old_names() {
        let new: ConnPwForm = serde_urlencoded::from_str("connect_pw=a").unwrap();
        let old: ConnPwForm = serde_urlencoded::from_str("password=b").unwrap();
        assert_eq!(
            (new.connect_pw.as_str(), old.connect_pw.as_str()),
            ("a", "b")
        );
        let new: ModAddForm = serde_urlencoded::from_str("who=c").unwrap();
        let old: ModAddForm = serde_urlencoded::from_str("username=d").unwrap();
        assert_eq!((new.who.as_str(), old.who.as_str()), ("c", "d"));
    }
}
