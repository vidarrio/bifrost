<p align="center">
  <img src="static/logo.svg" alt="" width="128">
</p>

<h1 align="center">Bifrost</h1>

<p align="center">
  <a href="https://github.com/vidarrio/bifrost/actions/workflows/ci.yml?query=branch%3Amain+event%3Apush"><img src="https://github.com/vidarrio/bifrost/actions/workflows/ci.yml/badge.svg?branch=main&event=push" alt="CI"></a>
  <a href="https://github.com/vidarrio/bifrost/releases"><img src="https://badgen.net/github/tag/vidarrio/bifrost?label=release" alt="Release"></a>
  <a href="LICENSE"><img src="https://badgen.net/github/license/vidarrio/bifrost" alt="License: MIT"></a>
  <a href="https://demo.bifrost.vidarr.io"><img src="https://badgen.net/badge/demo/live/7b8cff" alt="Live demo"></a>
</p>

> [!WARNING]
> Bifrost is in very early development. Expect breaking changes between versions,
> and read the [changelog](CHANGELOG.md) before you update.

A self-hosted season manager for [Archipelago](https://archipelago.gg)
multiworlds. It's built for a friend group or community running recurring
seasons. One program runs the whole thing: signups with live YAML checks, seed
generation, the Archipelago servers, a live board with hints and trackers, and
an archive of past seasons.

- **[Live demo](https://demo.bifrost.vidarr.io)**: try it as a player, a
  moderator or a sysadmin, no account needed. It resets every so often.
- **[Quickstart](docs/QUICKSTART.md)**: the few steps each role takes, on
  one page.
- **[User guide](docs/USER_GUIDE.md)**: how to play, run seasons and operate an
  instance, in depth.
- **[AI disclaimer](AI_DISCLAIMER.md)**: Bifrost is largely AI-written. Read
  this before you deploy it.
- **[Changelog](CHANGELOG.md)** and **[contributing](CONTRIBUTING.md)**: what
  changed, and how changes and releases are made.

## Features

- **Seasons.** Each season goes draft → signups → live → archived, and several
  can be live at once. Every live season gets its own Archipelago server on a
  stable port. A season's signups and pages can be private to its members.
- **Signups.** A two-step wizard: pick a game (core, a vetted catalog world,
  or a custom upload), then upload a YAML, which must pass Archipelago's own
  checks. A signup for a world still waiting for approval is held and checked
  once it's approved. Players can sign up with several games, and invite co-op
  partners to a game by link. A Games page lists what can be played, with
  versions, before anyone signs up.
- **Custom worlds, safely.** Sysadmins keep a catalog of vetted apworlds. Other
  uploads can wait for a moderator's approval. Every world is hash-pinned, and
  all apworld code runs in a bubblewrap sandbox.
- **Generation.** One click rolls the seed, gives each signup's players their
  slot, and starts the server. Re-rolls keep everyone's slots.
- **Live board and game pages.** Slot status, goals and item flow, hints with
  item search and prioritization, Universal Tracker's in-logic list,
  PopTracker maps in the browser, and minesweeper for bonus hints. Each
  player's patch or output files from the generated seed are waiting on their
  game page, ready to download.
- **Common games.** Shared co-op games the sysadmin hosts, such as a Minecraft
  or Factorio server, which a whole season plays as one slot, with players'
  in-game names registered and allowlists to download.
- **Roles.** Players, moderators who run their own seasons, and sysadmins who
  run the instance. Accounts are invite-only with built-in passwords, or come
  from your identity provider through forward-auth.
- **Archipelago updates.** Install new releases from the settings page; each
  must pass a test generation before it's used. A live season keeps the
  version it was generated with until it's re-rolled. Releases come from Bifrost's
  [Archipelago fork](packaging/archipelago/), which carries small
  compatibility patches.
- **Operations.** Nightly backups with retention, live load monitoring, and
  season bundles you can download and import on another instance.
- **Updates.** A banner when a new Bifrost is out, a backup before
  each upgrade with the command to go back, and `bifrost update` for the
  single-file build.

## Quick start

```sh
podman run -d --name bifrost --stop-timeout 30 --security-opt unmask=/proc/* \
    -p 8080:8080 -p 38281-38300:38281-38300 -v bifrost-data:/var/lib/bifrost \
    ghcr.io/vidarrio/bifrost:latest
podman logs bifrost                  # prints the first-run /setup link
```

Docker works too, with different security flags; see
[Installing](docs/USER_GUIDE.md#installing).

Open the `/setup?token=…` link to create the first sysadmin. Then set the
connect host under *Console → Settings* and create a season. The
[quickstart](docs/QUICKSTART.md) walks through these steps, and the ones
players and moderators take.

Each [release](https://github.com/vidarrio/bifrost/releases) also has a
single native Linux executable. On Windows, either one runs under WSL2 (see
[Running on Windows](docs/USER_GUIDE.md#running-on-windows)). See the
[user guide](docs/USER_GUIDE.md#installing) for both options, building them
yourself, what the container flags do, and running behind a reverse proxy,
and [Updating Bifrost](docs/USER_GUIDE.md#updating-bifrost) for keeping it
current.

## Development

Bifrost is written in Rust (axum, SQLite via sqlx). Its Python helpers run
under Archipelago's own interpreter.

```sh
cargo test --workspace               # unit tests
node --test tests/js/*.test.mjs      # page script tests
cargo build && BIFROST_DATA=./data BIFROST_AP_DIR=/path/to/Archipelago \
    BIFROST_RUNTIME_DIR=. BIFROST_INSECURE_COOKIES=1 target/debug/bifrost
```

`BIFROST_AP_DIR` must point at an Archipelago checkout with a `venv/`
(`BIFROST_AP_PYTHON` overrides the interpreter). `bifrost config example`
prints every setting. The end-to-end suites, lints and the rest of the process
are in [CONTRIBUTING.md](CONTRIBUTING.md).

```
src/
  main.rs           startup and shutdown
  web/              HTTP handlers and the route table, one file per area of the site
  config.rs         settings and the data-dir layout
  db.rs, db/        SQLite: seasons, accounts, slots, seats, signups, catalog, common
                    games, settings, and schema migrations
  auth.rs           sessions, roles, forward-auth, CSRF (account.rs: sign-in, invites, users)
  cli.rs            the `bifrost …` commands
  scope.rs          season-scoped URLs (/s/<id>/…)
  runtime.rs        per-season boards and workers (apserver.rs: the AP server supervisor)
  ap.rs             Archipelago client and live board state
  ap_adapter.rs     the one door to Archipelago internals (sandboxed helper scripts)
  sandbox.rs        bubblewrap / resource-limit isolation (seccomp.rs: the syscall filter)
  apinstall.rs      which AP install each season runs (apupdate.rs: installing releases)
  worlds.rs         apworld catalog, uploads and approval
  checker.rs        YAML checks
  generate.rs       generation and re-rolls
  inlogic.rs        Universal Tracker's in-logic list
  ptrack.rs         PopTracker packs (engine in crates/poptracker)
  mine.rs           no-guess minesweeper
  common.rs         common games (common_edit.rs: editing them from the console)
  activity.rs       the activity log
  season.rs         archived-season summaries (archive.rs: season bundles and import)
  backup.rs         backups and retention (bundle.rs: the single-file runtime)
  load.rs           live load sampling and warnings
  selfupdate.rs     `bifrost update` (release_check.rs: the new-release banner)
  demo.rs           the public demo build (`--features demo`)
  render/           all HTML: shared page shell in mod.rs, one file per area of the site
crates/poptracker/  PopTracker pack engine
scripts/            Python helpers run under Archipelago's interpreter
static/             the home page template and the logo
vendor/             bundled apworlds (Universal Tracker)
packaging/          the native bundle build, the Archipelago fork's patches and the
                    demo's seed
docs/               the user guide and example common games
tests/              end-to-end suites on real instances (e2e/) and page script
                    tests (js/)
```

## License

MIT; see [LICENSE](LICENSE).
