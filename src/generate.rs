//! Admin "Generate" orchestration: stage the signups into the season dir, roll
//! the seed (via the AP adapter), map the result to Bifrost slots +
//! auto-claims, and deploy it as the season's `output/current.zip`. Writing
//! `current.zip` is what (re)starts the game: today an external watcher on that
//! file restarts the AP server; Bifrost never needs root.

use crate::clock::now;
use crate::id::Id;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::db::{Db, State};
use crate::meta::Meta;
use crate::runtime::Runtimes;
use crate::{ap_adapter, config};

/// The Universal Tracker apworld, shipped in the runtime's `vendor/` and staged
/// into the season's `worlds/` on every deploy so the in-logic feature always
/// has it even after clearing the custom worlds. No YAML references it,
/// so it's inert during generation.
const TRACKER_APWORLD: &str = "tracker.apworld";
/// (running, last message).
pub type GenState = Arc<Mutex<(bool, String)>>;

pub fn set(state: &GenState, running: bool, msg: impl Into<String>) {
    if let Ok(mut g) = state.lock() {
        g.0 = running;
        g.1 = msg.into();
    }
}

/// Remove files in `dir` with the given extension (e.g. "yaml").
async fn clear_ext(dir: &Path, ext: &str) -> Result<(), String> {
    let mut rd = tokio::fs::read_dir(dir)
        .await
        .map_err(|e| format!("read {}: {e}", dir.display()))?;
    while let Ok(Some(entry)) = rd.next_entry().await {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some(ext) {
            let _ = tokio::fs::remove_file(&p).await;
        }
    }
    Ok(())
}

/// Stage these signups' YAMLs into the season's Players/ (and nothing else
/// there), and clear earlier seed archives. Only the YAMLs: custom apworlds
/// are installed into worlds/ at signup time, so that's left alone.
async fn stage_players(season_id: Id, subs: &[crate::db::SubmissionRow]) -> Result<(), String> {
    let season = config::get().season(season_id);
    clear_ext(&season.players, "yaml").await?;
    clear_old_seeds(season_id).await;
    for sub in subs {
        // By id too: names that slugify alike mustn't overwrite each other.
        let dst = season.players.join(format!(
            "{}-{}.yaml",
            sub.id,
            crate::text::slug(&sub.slot_name)
        ));
        let src = config::get()
            .data_file(&sub.yaml_file)
            .ok_or_else(|| format!("{}'s YAML isn't in the data directory", sub.slot_name))?;
        tokio::fs::copy(&src, &dst)
            .await
            .map_err(|e| format!("staging {}'s YAML: {e}", sub.slot_name))?;
    }
    Ok(())
}

/// Ends a run's "running" state if the run panics, so the season isn't left
/// looking busy until a restart. Only then: a run that ended normally has
/// set its own outcome, and another run may have started since.
struct Running(GenState);
impl Drop for Running {
    fn drop(&mut self) {
        if std::thread::panicking()
            && let Ok(mut g) = self.0.lock()
            && g.0
        {
            *g = (false, "Failed: it stopped unexpectedly".into());
        }
    }
}

/// What the season's last generation run was, kept beside its log
/// (`generation.json` in the season's folder, which only Bifrost writes).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct GenRecord {
    /// "generate", "re-roll" or "test".
    pub kind: String,
    pub ok: bool,
    pub at: i64,
    /// What it said when it ended.
    pub message: String,
    /// A test's signups left out, by name.
    #[serde(default)]
    pub left_out: Vec<String>,
}

fn record_path(season: Id) -> PathBuf {
    config::get().season(season).root.join("generation.json")
}

/// Forget the last run's log as a new one starts: a run that stops before
/// generation itself (held signups, staging) mustn't show the old run's log.
async fn forget_log(season: Id) {
    let _ = tokio::fs::remove_file(ap_adapter::generation_log_path(
        &config::get().season(season),
    ))
    .await;
}

async fn record(season: Id, kind: &str, ok: bool, message: &str, left_out: Vec<String>) {
    // No log from this run: generation itself never ran.
    let log = ap_adapter::generation_log_path(&config::get().season(season));
    if !log.exists() {
        let text = format!("Generation didn't run: {message}\n");
        if let Err(e) = crate::atomic::write_async(log, text.into_bytes()).await {
            tracing::warn!("season {season}: keeping the generation log: {e}");
        }
    }
    let r = GenRecord {
        kind: kind.into(),
        ok,
        at: now(),
        message: message.into(),
        left_out,
    };
    let json = serde_json::to_vec(&r).expect("record serializes");
    if let Err(e) = crate::atomic::write_async(record_path(season), json).await {
        tracing::warn!("season {season}: keeping the generation record: {e}");
    }
}

/// The season's last generation run and its log, if one has run.
pub async fn last_generation(season: Id) -> Option<(GenRecord, String)> {
    let r: GenRecord =
        serde_json::from_slice(&tokio::fs::read(record_path(season)).await.ok()?).ok()?;
    let log = tokio::fs::read(ap_adapter::generation_log_path(
        &config::get().season(season),
    ))
    .await
    .map(|b| String::from_utf8_lossy(&b).into_owned())
    .unwrap_or_default();
    Some((r, log))
}

/// A test generation: roll the season's signups, but those in `left_out`
/// (by id), as a real generation would, then throw the seed away. Nothing
/// goes live and the season stays as it is; the log and the outcome are
/// kept for the admin page. Held signups are left out too (their worlds
/// aren't ready), and said so.
pub async fn test_run(db: Db, rts: Arc<Runtimes>, season: Id, left_out: Vec<Id>) {
    let state = rts.get(season).genstate.clone();
    let _running = Running(state.clone());
    forget_log(season).await;
    let res = test_inner(&db, &state, season, &left_out).await;
    let (ok, msg, names) = match res {
        Ok((msg, names)) => (true, msg, names),
        Err((e, names)) => (false, format!("Test failed: {e}"), names),
    };
    record(season, "test", ok, &msg, names).await;
    set(&state, false, msg);
}

async fn test_inner(
    db: &Db,
    state: &GenState,
    season: Id,
    left_out: &[Id],
) -> Result<(String, Vec<String>), (String, Vec<String>)> {
    if !matches!(
        db.season(season).await.map(|s| s.state()),
        Some(State::Draft | State::Signup)
    ) {
        return Err((
            "a test runs only before the season is generated".into(),
            vec![],
        ));
    }
    // As generating does: finish re-checks cut short first.
    if !db.stale_holds(season).await.is_empty() {
        set(state, true, "Test generation: checking held signups…");
        crate::worlds::recheck_stale(db, season).await;
    }
    let subs = db
        .submissions(season)
        .await
        .map_err(|e| (e.to_string(), vec![]))?;
    let (rolled, out): (Vec<_>, Vec<_>) = subs
        .into_iter()
        .partition(|s| !left_out.contains(&s.id) && !s.held());
    let mut names: Vec<String> = out.iter().map(|s| s.slot_name.clone()).collect();
    names.sort_by_key(|n| n.to_lowercase());
    let fail = |e: String| (e, names.clone());
    if rolled.is_empty() {
        return Err(fail("no signups left to roll".into()));
    }
    set(state, true, "Test generation: staging…");
    stage_players(season, &rolled).await.map_err(fail)?;
    stage_commons(db, season).await.map_err(fail)?;
    stage_tracker_apworld(season).await;
    set(
        state,
        true,
        "Test generation: generating… (this can take a minute)",
    );
    let res = roll(state, season).await;
    // The seed was only a test.
    clear_old_seeds(season).await;
    res.map_err(fail)?;
    let n = rolled.len();
    let mut msg = format!(
        "Test generation passed with {n} signup{}",
        if n == 1 { "" } else { "s" }
    );
    if !names.is_empty() {
        msg.push_str(&format!(", leaving out {}", names.join(", ")));
    }
    msg.push('.');
    Ok((msg, names))
}

/// Remove previously-generated seed archives (AP_*.zip), leaving current.zip.
async fn clear_old_seeds(season: Id) {
    if let Ok(mut rd) = tokio::fs::read_dir(config::get().season(season).output).await {
        while let Ok(Some(entry)) = rd.next_entry().await {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("AP_") && name.ends_with(".zip") {
                let _ = tokio::fs::remove_file(entry.path()).await;
            }
        }
    }
}

/// The newest AP_*.zip in output/, if any.
async fn newest_seed(season: Id) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    let mut rd = tokio::fs::read_dir(config::get().season(season).output)
        .await
        .ok()?;
    while let Ok(Some(entry)) = rd.next_entry().await {
        let name = entry.file_name().to_string_lossy().to_string();
        if !(name.starts_with("AP_") && name.ends_with(".zip")) {
            continue;
        }
        let Ok(t) = entry.metadata().await.and_then(|m| m.modified()) else {
            continue;
        };
        if best.as_ref().is_none_or(|(bt, _)| t > *bt) {
            best = Some((t, entry.path()));
        }
    }
    best.map(|(_, p)| p)
}

// ---- generated per-player output files (for the admin to hand out) ----

/// A distributable file inside the generated seed (`output/current.zip`): either
/// a per-player patch/output file or the spoiler. The `.archipelago` multidata
/// (the server file) is never exposed.
pub struct OutputFile {
    /// Exact zip member name — the download key, validated on the way back out.
    pub member: String,
    /// Slot name parsed from the filename (for the spoiler: "Spoiler").
    pub label: String,
    /// File extension (world-specific, e.g. `apbg3`, `apmc`), or `txt`.
    pub ext: String,
    pub is_spoiler: bool,
    /// A file in the seed that isn't the server file or the spoiler and whose
    /// name doesn't say which slot it's for: listed for admins only, to hand
    /// out by hand.
    pub unassigned: bool,
    pub size: u64,
    /// AP slot number parsed from `P<n>` — matches a file to its game page.
    /// `None` for the spoiler.
    pub player: Option<i64>,
}

/// List the player-facing files in the current seed zip: per-player output files
/// (see [`parse_player_file`] for the naming schemes handled, matched on the
/// file's name even inside a folder), the spoiler, and any other file as
/// `unassigned`. Excludes the `.archipelago` multidata (the server file).
/// Blocking — call from `spawn_blocking`. Empty if no seed has been generated
/// yet.
pub fn list_outputs(season: Id) -> Vec<OutputFile> {
    list_zip_outputs(&config::get().season(season).current_zip())
}

/// [`list_outputs`] for a seed zip at `path`.
fn list_zip_outputs(path: &Path) -> Vec<OutputFile> {
    let Ok(f) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let Ok(mut zip) = zip::ZipArchive::new(f) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let Ok(e) = zip.by_index(i) else { continue };
        let Ok(name) = e.name() else { continue };
        let name = name.to_string();
        let size = e.size();
        if e.is_dir() || name.ends_with(".archipelago") {
            continue; // folders; server multidata, not for players
        }
        let base = file_name(&name).to_string();
        if base.ends_with("_Spoiler.txt") {
            out.push(OutputFile {
                member: name,
                label: "Spoiler".into(),
                ext: "txt".into(),
                is_spoiler: true,
                unassigned: false,
                size,
                player: None,
            });
            continue;
        }
        if let Some((num, slot, ext)) = parse_player_file(&base) {
            out.push(OutputFile {
                member: name,
                label: slot,
                ext,
                is_spoiler: false,
                unassigned: false,
                size,
                player: Some(num),
            });
        } else {
            let ext = base
                .rsplit_once('.')
                .map(|(_, e)| e)
                .unwrap_or("")
                .to_string();
            out.push(OutputFile {
                member: name,
                label: base,
                ext,
                is_spoiler: false,
                unassigned: true,
                size,
                player: None,
            });
        }
    }
    // Players first (A→Z), then unassigned files by their path in the zip
    // (as the admin page shows them), spoiler last.
    let key = |o: &OutputFile| if o.unassigned { &o.member } else { &o.label }.to_lowercase();
    out.sort_by(|a, b| {
        (a.is_spoiler, a.unassigned)
            .cmp(&(b.is_spoiler, b.unassigned))
            .then_with(|| key(a).cmp(&key(b)))
    });
    out
}

/// Parse an AP per-player output filename into (slot number, slot label, ext).
/// Handles the standard `AP_<seed>_P<n>_<slot>.<ext>` AND world-specific variants
/// that use `-` as the separator and/or append `_<apversion>` before the ext —
/// e.g. shapez 2 writes `AP-<seed>-P<n>-<slot>_0.6.8.zip`. Seed and player number
/// are pure digits, so the boundaries stay unambiguous even when the slot name
/// itself contains underscores.
fn parse_player_file(name: &str) -> Option<(i64, String, String)> {
    let s = name.strip_prefix("AP")?;
    let s = strip_sep(s)?; // separator after the "AP" prefix
    let seed_end = s.find(|c: char| !c.is_ascii_digit())?;
    if seed_end == 0 {
        return None; // seed must be at least one digit
    }
    let s = strip_sep(&s[seed_end..])?; // separator after the seed
    let s = s.strip_prefix('P')?;
    let num_end = s.find(|c: char| !c.is_ascii_digit())?;
    let num: i64 = s[..num_end].parse().ok()?;
    let s = strip_sep(&s[num_end..])?; // separator after P<n>
    let dot = s.rfind('.')?;
    let ext = s[dot + 1..].to_string();
    let label = strip_version_suffix(&s[..dot]).to_string();
    Some((num, label, ext))
}

/// Strip a single leading `_` or `-` separator (AP output filenames use either).
fn strip_sep(s: &str) -> Option<&str> {
    let mut ch = s.chars();
    matches!(ch.next(), Some('_' | '-')).then(|| ch.as_str())
}

/// Drop a trailing `_<version>` tag some worlds append to the slot name (e.g.
/// shapez 2 adds `_0.6.8`). Only a tail of digits-and-dots containing a dot is
/// treated as a version, so a slot like `Player_2` is left intact.
fn strip_version_suffix(label: &str) -> &str {
    if let Some(idx) = label.rfind('_') {
        let tail = &label[idx + 1..];
        if tail.contains('.') && tail.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return &label[..idx];
        }
    }
    label
}

/// The AP slot number a per-player output file belongs to (`P<n>` in the name),
/// used to gate a claimant to only their own slot's files. `None` for the
/// spoiler or anything that isn't a per-player file.
pub fn member_player(name: &str) -> Option<i64> {
    parse_player_file(file_name(name)).map(|(n, _, _)| n)
}

/// A zip member's file name, without any folders before it.
fn file_name(member: &str) -> &str {
    member.rsplit('/').next().unwrap_or(member)
}

/// Read one member's bytes out of the current seed zip, but only if `member` is
/// actually a file in it (so a crafted query can't pull anything arbitrary), and
/// never the `.archipelago` server file. Blocking — call from `spawn_blocking`.
pub fn read_output(season: Id, member: &str) -> Option<Vec<u8>> {
    if member.ends_with(".archipelago") {
        return None;
    }
    let f = std::fs::File::open(config::get().season(season).current_zip()).ok()?;
    let mut zip = zip::ZipArchive::new(f).ok()?;
    let mut e = zip.by_name(member).ok()?; // errors if not a member
    let mut buf = Vec::with_capacity(e.size() as usize);
    std::io::Read::read_to_end(&mut e, &mut buf).ok()?;
    Some(buf)
}

// ---- admin maintenance actions (each writes only inside the season dir) ----

/// Remove every installed custom apworld from the season's worlds/.
pub async fn clear_apworlds(season: Id) -> Result<(), String> {
    let season = config::get().season(season);
    clear_ext(&season.worlds, "apworld").await?;
    ap_adapter::unpin_world(&season, None)
}

/// Stage the Universal Tracker apworld into the season's worlds/ from the
/// runtime's vendored copy. Called on every deploy so the in-logic feature
/// survives clearing the custom worlds. Non-fatal: if the
/// vendored copy is missing, the season still generates — UT in-logic just
/// won't update.
async fn stage_tracker_apworld(season: Id) {
    let cfg = config::get();
    let src = cfg.vendor_file(TRACKER_APWORLD);
    let dirs = cfg.season(season);
    let dst = dirs.worlds.join(TRACKER_APWORLD);
    let staged = match tokio::fs::read(&src).await {
        Ok(bytes) => crate::atomic::write_async(dst.clone(), bytes).await,
        Err(e) => Err(e),
    };
    if let Err(e) = staged {
        tracing::warn!(
            "staging Universal Tracker apworld ({} -> {}): {e}",
            src.display(),
            dst.display()
        );
    } else if let Err(e) = ap_adapter::pin_shipped(&dirs, TRACKER_APWORLD) {
        tracing::warn!("pinning the staged Universal Tracker apworld: {e}");
    }
}

/// Who uploaded a common game's apworld through the console, and when.
type Uploader = (String, i64);

/// Stage the season's common games for the roll: each setup's YAML into
/// `Players/`, and the apworld it ships, if any, into `worlds/`: pinned as
/// shipped when the host's operator put it in the catalog, or as an approved
/// custom world, which needs a sandbox like any upload, when it came in through
/// the console. Apworlds an earlier roll staged for a common game the season no
/// longer has are removed. Returns each one's (slot name, key).
async fn stage_commons(db: &Db, season: Id) -> Result<Vec<(String, String)>, String> {
    let dirs = config::get().season(season);
    // By file: its bytes, and who uploaded it through the console and when, if
    // someone did.
    let mut worlds: std::collections::BTreeMap<String, (Vec<u8>, Option<Uploader>)> =
        Default::default();
    let mut out = Vec::new();
    for c in db.season_commons(season).await {
        let setup =
            crate::common::load(&c.key).map_err(|e| format!("the common game {}: {e}", c.name))?;
        if !setup.slot.eq_ignore_ascii_case(&c.slot_name) {
            return Err(format!(
                "the common game {}'s setup names its slot {} now, not {}: remove it from the \
                 season and add it again",
                c.name, setup.slot, c.slot_name
            ));
        }
        let yaml = crate::common::file(&c.key, &setup.yaml)
            .and_then(|p| std::fs::read(p).map_err(|e| e.to_string()))
            .map_err(|e| format!("the common game {}'s YAML: {e}", c.name))?;
        tokio::fs::write(dirs.players.join(format!("common-{}.yaml", c.key)), yaml)
            .await
            .map_err(|e| format!("staging the common game {}'s YAML: {e}", c.name))?;
        if let Some(w) = &setup.apworld {
            let bytes = crate::common::file(&c.key, w)
                .and_then(|p| std::fs::read(p).map_err(|e| e.to_string()))
                .map_err(|e| format!("the common game {}'s apworld: {e}", c.name))?;
            if worlds.get(w).is_some_and(|(b, _)| *b != bytes) {
                return Err(format!(
                    "two of the season's common games ship different apworlds named {w}"
                ));
            }
            let uploaded = if crate::common::uploaded(&c.key, w) {
                // Unreadable details still mean uploaded.
                Some(crate::common::uploader(&c.key, w).unwrap_or_default())
            } else {
                worlds.get(w).and_then(|(_, u)| u.clone())
            };
            worlds.insert(w.clone(), (bytes, uploaded));
        }
        out.push((c.slot_name, c.key));
    }
    let pins = ap_adapter::world_pins(&dirs);
    for w in worlds.keys() {
        if dirs.worlds.join(w).exists() && !pins.get(w).is_some_and(|p| p.shipped || p.common) {
            return Err(format!(
                "the season has a custom world named {w}, which a common game ships too"
            ));
        }
    }
    for (file, pin) in &pins {
        if (pin.shipped || pin.common) && file != TRACKER_APWORLD && !worlds.contains_key(file) {
            let _ = tokio::fs::remove_file(dirs.worlds.join(file)).await;
            ap_adapter::unpin_world(&dirs, Some(file))?;
        }
    }
    for (w, (bytes, uploaded)) in &worlds {
        if let Some((who, at)) = uploaded {
            let who = if who.is_empty() { "a sysadmin" } else { who };
            let pin = ap_adapter::Pin {
                uploaded_by: who.to_string(),
                approved_by: format!("{who} (common game)"),
                uploaded_at: *at,
                common: true,
                ..ap_adapter::Pin::default()
            };
            ap_adapter::install_world(&dirs, w, bytes, pin)?;
        } else {
            crate::atomic::write_async(dirs.worlds.join(w), bytes.to_vec())
                .await
                .map_err(|e| format!("staging {w}: {e}"))?;
            ap_adapter::pin_shipped(&dirs, w)?;
        }
    }
    Ok(out)
}

/// Remove every staged player YAML from the season's Players/.
pub async fn clear_player_yamls(season: Id) -> Result<(), String> {
    clear_ext(&config::get().season(season).players, "yaml").await
}

/// Delete a season's logs, so a cancelled run's don't end up in its bundle.
pub async fn clear_logs(season: Id) {
    let dirs = config::get().season(season);
    // And the last generation's, with its record: a cancelled run's mustn't
    // show afterwards.
    let _ = tokio::fs::remove_file(ap_adapter::generation_log_path(&dirs)).await;
    let _ = tokio::fs::remove_file(record_path(season)).await;
    if let Err(e) = tokio::fs::remove_dir_all(&dirs.logs).await
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("season {season}: clearing its logs: {e}");
    }
    if let Err(e) = dirs.ensure() {
        tracing::warn!("season {season}: its directories: {e}");
    }
}

/// Delete the running session's save (a fresh start on the next server load).
pub async fn clear_save(season: Id) {
    let _ = tokio::fs::remove_file(config::get().season(season).current_save()).await;
}

/// Delete the deployed world (current.zip) and archived seeds (AP_*.zip).
pub async fn clear_world(season: Id) {
    let _ = tokio::fs::remove_file(config::get().season(season).current_zip()).await;
    clear_old_seeds(season).await;
}

/// Remove one installed apworld by file name (no path separators allowed).
pub async fn delete_apworld(season: Id, name: &str) -> Result<(), String> {
    if name.is_empty() || name.contains('/') || !name.ends_with(".apworld") {
        return Err("invalid apworld name".into());
    }
    let season = config::get().season(season);
    tokio::fs::remove_file(season.worlds.join(name))
        .await
        .map_err(|e| format!("remove {name}: {e}"))?;
    ap_adapter::unpin_world(&season, Some(name))
}

/// An installed apworld as the season admin page lists it.
pub struct Apworld {
    pub file: String,
    /// Provenance: shipped with Bifrost, or pinned hash + uploader + how it
    /// was approved — or flagged when unpinned/changed.
    pub detail: String,
    /// A custom world whose pin holds (so it could join the catalog).
    pub pinned: bool,
    /// Installed from the catalog.
    pub catalog: bool,
    /// Its SHA-256, when its pin holds.
    pub sha256: String,
    /// The catalog holds this very file (it may have been added there after
    /// this season installed it), so there's nothing to add.
    pub in_catalog: bool,
    /// The catalog's version of its game, when that's newer than this.
    pub update: Option<String>,
}

pub async fn list_apworlds(season: Id) -> Vec<Apworld> {
    let season = config::get().season(season);
    let custom = ap_adapter::custom_worlds(&season);
    let pins = ap_adapter::world_pins(&season);
    let mut out = Vec::new();
    if let Ok(mut rd) = tokio::fs::read_dir(&season.worlds).await {
        while let Ok(Some(entry)) = rd.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".apworld") {
                continue;
            }
            let mut w = Apworld {
                file: name.clone(),
                detail: String::new(),
                pinned: false,
                catalog: false,
                sha256: String::new(),
                in_catalog: false,
                update: None,
            };
            w.detail = if !custom.contains(&name) {
                "shipped with Bifrost".to_string()
            } else {
                let actual = tokio::fs::read(entry.path())
                    .await
                    .map(|b| crate::text::sha256_hex(&b));
                match (pins.get(&name), actual) {
                    (Some(p), Ok(h)) if p.sha256 == h => {
                        w.pinned = true;
                        w.catalog = p.catalog;
                        w.sha256 = h.clone();
                        format!(
                            "sha256 {}… · uploaded by {} · {}",
                            &h[..12],
                            p.uploaded_by,
                            p.provenance()
                        )
                    }
                    (Some(_), _) => "⚠ changed on disk since upload, so it won't run".to_string(),
                    (None, _) => "⚠ not installed through Bifrost, so it won't run".to_string(),
                }
            };
            out.push(w);
        }
    }
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

/// The seed's AP roster as (slot number, player name, game).
fn ap_slots(meta: &Meta) -> Vec<(i64, String, String)> {
    meta.slots
        .iter()
        .filter(|(_, s)| !s.name.is_empty())
        .map(|(num, s)| {
            let game = if s.game.is_empty() { "?" } else { &s.game };
            (*num, s.name.clone(), game.to_string())
        })
        .collect()
}

/// Decode a freshly rolled seed: its name and AP roster.
async fn read_seed(
    dirs: &config::SeasonDirs,
    seed_zip: &Path,
) -> Result<(String, Vec<(i64, String, String)>), String> {
    let meta = ap_adapter::decode_meta(dirs, seed_zip).await?;
    let seed_name = meta.seed.clone().ok_or("seed metadata missing its name")?;
    Ok((seed_name, ap_slots(&meta)))
}

/// Entry point: generate `season` from its signups, moving it through
/// `generating` to `live` (and starting its workers) — or back to where it was
/// on failure. Updates `state` as it goes.
pub async fn run(db: Db, rts: Arc<Runtimes>, season: Id) {
    let state = rts.get(season).genstate.clone();
    let _running = Running(state.clone());
    let Some(prev) = db.season(season).await.map(|s| s.state()) else {
        return set(&state, false, "Failed: no such season");
    };
    // A live season is re-rolled (which keeps claims), never generated afresh.
    if !matches!(prev, State::Draft | State::Signup) {
        return set(
            &state,
            false,
            "Failed: the season is already live; re-roll it instead",
        );
    }
    // Refuse up front rather than generate a world that can't go live (no
    // free AP port, or another season live on an external server).
    if let Err(e) = db.can_go_live(season).await {
        return set(&state, false, format!("Failed: {e}"));
    }
    {
        // A demo build caps live seasons; counting and moving to Generating
        // under one lock keeps requests sent together from all passing.
        #[cfg(feature = "demo")]
        let _gate = crate::demo::GO_LIVE.lock().await;
        // Not while a newer version of a world is replacing the old.
        let _replacing = crate::worlds::season_lock(season).await;
        #[cfg(feature = "demo")]
        if let Some(e) = crate::demo::live_full(&db).await {
            return set(&state, false, e);
        }
        if let Err(e) = db.transition(season, State::Generating, now()).await {
            return set(&state, false, format!("Failed: {e}"));
        }
    }
    forget_log(season).await;
    // (shown, told): what the page says, and what its moderators are told.
    let (shown, told) = match run_inner(&db, &rts, &state, season).await {
        Ok(msg) => match db.transition(season, State::Live, now()).await {
            Ok(()) => {
                rts.start_live(season).await;
                (msg.clone(), msg)
            }
            Err(e) => {
                let _ = db.transition(season, prev, now()).await;
                let msg = format!("Generated, but couldn't go live: {e}");
                (msg.clone(), msg)
            }
        },
        Err(e) => {
            let _ = db.transition(season, prev, now()).await;
            (format!("Failed: {e}"), format!("generation failed: {e}"))
        }
    };
    let ok = !told.starts_with("generation failed") && !told.starts_with("Generated, but");
    record(season, "generate", ok, &told, vec![]).await;
    // Its moderators hear how it went, wherever they are.
    crate::notify::generated(&db, season, &told).await;
    // Last: once the season shows idle, another run may start.
    set(&state, false, shown);
}

/// Re-roll a live season's lineup: reuse its staged Players/ + installed
/// worlds/, generate a fresh seed (and fresh save, picking up the current
/// host.yaml), and remap its slots + claims onto it. Doesn't touch
/// submissions.
pub async fn regenerate(db: Db, rts: Arc<Runtimes>, season: Id) {
    let state = rts.get(season).genstate.clone();
    let _running = Running(state.clone());
    if let Err(e) = db.transition(season, State::Generating, now()).await {
        return set(&state, false, format!("Failed: {e}"));
    }
    forget_log(season).await;
    let r = regen_inner(&db, &rts, &state, season).await;
    // Live either way: on failure the previous seed is still deployed.
    let _ = db.transition(season, State::Live, now()).await;
    let told = match &r {
        Ok(msg) => msg.clone(),
        Err(e) => format!("the re-roll failed, so the previous seed stays: {e}"),
    };
    record(season, "re-roll", r.is_ok(), &told, vec![]).await;
    crate::notify::generated(&db, season, &told).await;
    match r {
        Ok(msg) => set(&state, false, msg),
        Err(e) => set(&state, false, format!("Failed: {e}")),
    }
}

/// Roll with the active Archipelago install, then pin the season to it: from
/// here its server and helpers run the version that made its seed.
/// One generation at a time on the whole instance: each can take GBs of
/// memory, next to every live season's AP server.
static GENERATION: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

/// Generate with the active install; the season's dirs bound to that install
/// (to read the new seed with). Waits while another season generates.
async fn roll(state: &GenState, season: Id) -> Result<config::SeasonDirs, String> {
    let _turn = match GENERATION.try_acquire() {
        Ok(p) => p,
        Err(_) => {
            let msg = state.lock().map(|g| g.1.clone()).unwrap_or_default();
            set(
                state,
                true,
                "Waiting for another season's generation to finish…",
            );
            let p = GENERATION.acquire().await.map_err(|e| e.to_string())?;
            set(state, true, msg);
            p
        }
    };
    let ap = crate::apinstall::active();
    let dirs = config::get().season(season).with_install(ap);
    ap_adapter::generate(&dirs).await?;
    Ok(dirs)
}

/// Deploy the new seed with its season pinned to the install that generated
/// it (the server restarts on it); on failure the old seed stays deployed,
/// so the old pin comes back too.
async fn deploy(
    db: &Db,
    rts: &Runtimes,
    season: Id,
    dirs: &config::SeasonDirs,
    seed_zip: &Path,
) -> Result<(), String> {
    let version = dirs.install.as_ref().map(|i| i.version.clone());
    let before = db.season(season).await.and_then(|s| s.ap_version);
    let pin = |v: Option<String>| async move {
        db.set_season_ap_version(season, v.as_deref())
            .await
            .map_err(|e| e.to_string())?;
        crate::apinstall::pin(season, v);
        Ok::<(), String>(())
    };
    pin(version).await?;
    if let Err(e) = rts.redeploy(season, seed_zip).await {
        let _ = pin(before).await;
        return Err(e);
    }
    // Files the seed has that no game page will offer: worth a look, since a
    // world naming its files unusually means its players can't fetch them.
    let unassigned: Vec<String> = tokio::task::spawn_blocking(move || list_outputs(season))
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|o| o.unassigned)
        .map(|o| o.member)
        .collect();
    if !unassigned.is_empty() {
        tracing::warn!(
            "season {season}: the seed has files no game page offers (listed under Player files): {}",
            unassigned.join(", ")
        );
    }
    Ok(())
}

async fn regen_inner(
    db: &Db,
    rts: &Runtimes,
    state: &GenState,
    season: Id,
) -> Result<String, String> {
    // Must have a staged lineup to re-roll.
    let mut has_yaml = false;
    if let Ok(mut rd) = tokio::fs::read_dir(config::get().season(season).players).await {
        while let Ok(Some(e)) = rd.next_entry().await {
            if e.path().extension().and_then(|x| x.to_str()) == Some("yaml") {
                has_yaml = true;
                break;
            }
        }
    }
    if !has_yaml {
        return Err("no staged player YAMLs to re-roll; generate the season first".into());
    }

    set(
        state,
        true,
        "Re-rolling the current lineup… (this can take a minute)",
    );
    clear_old_seeds(season).await;
    // Always keep the Universal Tracker apworld present for the in-logic feature.
    stage_tracker_apworld(season).await;
    let dirs = roll(state, season).await?;

    let seed_zip = newest_seed(season).await.ok_or("no seed was produced")?;
    set(state, true, "Mapping slots to their players…");
    let (seed_name, ap_slots) = read_seed(&dirs, &seed_zip).await?;
    // The new seed is the season's from here, in one go with its slots: the
    // tracker accepts the restarted server, and data derived from the old seed
    // is dropped. If that fails, the season stays on its old seed.
    db.remap_season(season, &seed_name, &ap_slots)
        .await
        .map_err(|e| e.to_string())?;

    set(state, true, "Deploying…");
    deploy(db, rts, season, &dirs, &seed_zip).await?;

    Ok(format!(
        "Regenerated seed {seed_name} with {} AP slots. Players keep their games, and the game server is restarting on a fresh save.",
        ap_slots.len()
    ))
}

async fn run_inner(
    db: &Db,
    rts: &Runtimes,
    state: &GenState,
    season: Id,
) -> Result<String, String> {
    if !db.stale_holds(season).await.is_empty() {
        set(state, true, "Checking held signups…");
        crate::worlds::recheck_stale(db, season).await;
    }
    let subs = db.submissions(season).await.map_err(|e| e.to_string())?;
    if subs.is_empty() {
        return Err("no submissions to generate from".into());
    }
    let held: Vec<&str> = subs
        .iter()
        .filter(|s| s.held())
        .map(|s| s.slot_name.as_str())
        .collect();
    if !held.is_empty() {
        return Err(format!(
            "these signups are held, for an apworld that isn't approved yet or because they failed \
             their check: {}. Approve or reject the apworld, replace the YAML or dismiss the signup",
            held.join(", ")
        ));
    }

    set(state, true, "Staging submissions…");
    let season_id = season;
    stage_players(season_id, &subs).await?;

    // Always: it also removes what an earlier roll staged for common games
    // the season no longer has.
    set(state, true, "Staging the common games…");
    let commons = stage_commons(db, season_id).await?;

    // Always keep the Universal Tracker apworld present for the in-logic feature.
    stage_tracker_apworld(season_id).await;

    set(
        state,
        true,
        "Generating the multiworld… (this can take a minute)",
    );
    let dirs = roll(state, season_id).await?;

    let seed_zip = newest_seed(season_id).await.ok_or("no seed was produced")?;
    set(state, true, "Mapping slots and claims…");
    let (seed_name, ap_slots) = read_seed(&dirs, &seed_zip).await?;
    // Each common game's slot, by its name in the seed.
    let mut common_slots: Vec<(&str, &str)> = Vec::new();
    for (want, key) in &commons {
        let Some((_, name, _)) = ap_slots
            .iter()
            .find(|(_, n, _)| n.eq_ignore_ascii_case(want))
        else {
            return Err(format!(
                "the common game {key}'s YAML doesn't name its player {want}, as its game.toml says"
            ));
        };
        common_slots.push((name, key));
    }
    db.set_season_seed(season_id, &seed_name)
        .await
        .map_err(|e| e.to_string())?;
    // A fresh world: nothing from an earlier, failed attempt carries over.
    db.clear_all_slots(season_id)
        .await
        .map_err(|e| e.to_string())?;
    db.clear_seed_data(season_id)
        .await
        .map_err(|e| e.to_string())?;
    db.seed_from_submissions(season_id, &ap_slots, &subs, &common_slots)
        .await
        .map_err(|e| e.to_string())?;

    set(state, true, "Deploying…");
    deploy(db, rts, season_id, &dirs, &seed_zip).await?;

    let common = if commons.is_empty() {
        String::new()
    } else {
        format!(
            " It includes {} common game{}: set up each one's server with its file from the Common games section.",
            commons.len(),
            if commons.len() == 1 { "" } else { "s" }
        )
    };
    Ok(format!(
        "Generated seed {seed_name}: {} AP slots. The game is restarting. Signups are now closed.{common}",
        ap_slots.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::{list_zip_outputs, member_player, parse_player_file};

    #[test]
    fn lists_player_files_unassigned_files_and_the_spoiler() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("bifrost-outputs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("seed.zip");
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            for name in [
                "AP_123_P1_Ann.apbp",
                "AP_123.archipelago",
                "AP_123_Spoiler.txt",
                "patches/AP_123_P2_Bob.apz5",
                "OddWorld_Cleo_save.dat",
            ] {
                zip.start_file(name, opts).unwrap();
                zip.write_all(b"x").unwrap();
            }
            zip.add_directory("patches/", opts).unwrap();
            zip.finish().unwrap();
        }
        let outs = list_zip_outputs(&path);
        let _ = std::fs::remove_dir_all(&dir);
        let row = |m: &str| outs.iter().find(|o| o.member == m);
        // Player files, also inside a folder, go to their slot's game page.
        let ann = row("AP_123_P1_Ann.apbp").unwrap();
        assert_eq!((ann.player, ann.unassigned), (Some(1), false));
        let bob = row("patches/AP_123_P2_Bob.apz5").unwrap();
        assert_eq!((bob.player, bob.label.as_str()), (Some(2), "Bob"));
        // Anything else is listed for admins, not dropped.
        let odd = row("OddWorld_Cleo_save.dat").unwrap();
        assert!(odd.unassigned && odd.player.is_none() && odd.ext == "dat");
        assert!(row("AP_123_Spoiler.txt").unwrap().is_spoiler);
        // Never the server file, and no folder entries.
        assert!(row("AP_123.archipelago").is_none() && row("patches/").is_none());
        assert_eq!(outs.len(), 4);
        // Players first, then unassigned, spoiler last.
        let order: Vec<_> = outs.iter().map(|o| o.member.as_str()).collect();
        assert_eq!(
            order,
            [
                "AP_123_P1_Ann.apbp",
                "patches/AP_123_P2_Bob.apz5",
                "OddWorld_Cleo_save.dat",
                "AP_123_Spoiler.txt"
            ]
        );
        // A claimant's download check uses the file name too.
        assert_eq!(member_player("patches/AP_123_P2_Bob.apz5"), Some(2));
    }

    #[test]
    fn parses_the_standard_underscore_name() {
        let (num, slot, ext) =
            parse_player_file("AP_94805671998530581428_P12_MissMandalyn.apcivvi").unwrap();
        assert_eq!(
            (num, slot.as_str(), ext.as_str()),
            (12, "MissMandalyn", "apcivvi")
        );
    }

    #[test]
    fn parses_the_common_game_apmc() {
        let (num, slot, ext) =
            parse_player_file("AP_94805671998530581428_P3_Commons.apmc").unwrap();
        assert_eq!((num, slot.as_str(), ext.as_str()), (3, "Commons", "apmc"));
    }

    #[test]
    fn parses_shapez2_dash_and_version_variant() {
        // shapez 2: dash separators + a trailing `_<apversion>` before `.zip`.
        let (num, slot, ext) =
            parse_player_file("AP-94805671998530581428-P14-Nid_0.6.8.zip").unwrap();
        assert_eq!((num, slot.as_str(), ext.as_str()), (14, "Nid", "zip"));
        assert_eq!(
            member_player("AP-94805671998530581428-P14-Nid_0.6.8.zip"),
            Some(14)
        );
    }

    #[test]
    fn keeps_underscores_in_a_slot_name() {
        let (num, slot, _) = parse_player_file("AP_123_P2_Some_Long_Name.apbg3").unwrap();
        assert_eq!((num, slot.as_str()), (2, "Some_Long_Name"));
    }

    #[test]
    fn does_not_strip_a_non_version_underscore_tail() {
        // A trailing `_2` (no dot) is part of the name, not a version tag.
        let (_, slot, _) = parse_player_file("AP_123_P2_Player_2.zip").unwrap();
        assert_eq!(slot, "Player_2");
    }

    #[test]
    fn rejects_non_player_files() {
        assert_eq!(parse_player_file("AP_123_Spoiler.txt"), None);
        assert_eq!(parse_player_file("AP_123.archipelago"), None);
        assert_eq!(parse_player_file("random.txt"), None);
    }
}
