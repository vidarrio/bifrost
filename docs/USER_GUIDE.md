# Bifrost user guide

Bifrost runs recurring [Archipelago](https://archipelago.gg) multiworld seasons
for a group: signups, seed generation, the Archipelago servers, a live board
with hints, and an archive of past seasons, all from one web app.

New here? The [quickstart](QUICKSTART.md) has the few steps each role takes,
on one page. This guide is the full reference, with a part for each role:

- [Players](#players): signing up, co-op partners, connecting, hints and tracking.
- [Moderators](#moderators): creating and running seasons.
- [Sysadmins](#sysadmins): installing and operating the instance.

## Roles

| Role | Can |
|---|---|
| **User** (player) | Sign up for seasons, invite co-op partners, hint, track, play minesweeper. |
| **Moderator** | Everything a user can, plus create seasons and run the ones they created or co-moderate. |
| **Sysadmin** | Everything, on every season, plus users, invites, the apworld and common-game catalogs, Archipelago versions, backups and instance settings. |

The home page is public. A season before generation is for
signed-in users. After generation, a new season's board, log and pages are for its
players, its moderators and sysadmins, unless a moderator opens them to anyone.
Everything else needs you to be signed in.

### Seasons

A season moves through four states:

1. **Draft**: created, signups closed.
2. **Signups**: players submit their games.
3. **Live**: generated; its Archipelago server is running.
4. **Archived**: finished. Its summary stays on the *Past seasons* page.

While a seed is being rolled, the season shows as *generating*.

Several seasons can be live at once. Each live season has its own server on
its own port. The home page lists the seasons you can see that aren't
archived, live ones first, with your own games on their cards. A draft is
listed only for those who run it. When a page isn't tied to a particular
season (`/board`, `/signup`), it means the live season. If none is live, it
means the newest season in progress, and failing that the most recently
archived one.
Every season also has its own addresses under `/s/<id>/…`, such as
`/s/4kzp9mwq2xhtc7jn/board`. Its id is generated, so an address says nothing about
what other seasons exist.

---

## Players

### Getting an account

Bifrost is invite-only. A sysadmin gives you an invite link, either a personal
one or a community link posted in your group's chat. Open it and pick a
username and password. If you forget your password, ask a sysadmin for a
reset link; there's no email recovery.

On instances that sign in through an identity provider (an external login
service such as kanidm or Authentik), there is no Bifrost password. Use the
*sign in* link in the header.

### Signing up for a season

To see what you can play before you sign up, open **Games on this server**
from the home page (`/worlds`). It lists the core games of the Archipelago
version new seasons use, with each world's own version where it declares one,
the custom games the server's admins have vetted, with their versions and
any note the admins left for players, and the common games the server hosts.
It's as public as the home page.

Open **Sign up for a season** from the home page and pick a season from those
open for signup. Its page shows the games so far and who's playing them. If you
have no game there yet, the signup wizard is on the page too, with two steps:

1. **Pick the game.** One list holds every game the season can play, with
   the version the server has, and a search box to narrow it: the core
   (officially supported) games of the season's Archipelago version, the
   custom games the admins have vetted, and custom games already installed in
   the season, all alike. Its last entry uploads another custom world's
   `.apworld` file. Custom games are listed only if the server allows them;
   otherwise the page says they're turned off.

   If you upload a game the server already has, the server's version is
   used: the season's own copy if it has one (a season keeps one world per
   game), else the catalog's, and a core game needs nothing installed. If
   yours is newer than the catalog's, it's passed to the server's admins to
   consider.

   If yours is newer than the season's own copy, and the season hasn't been
   generated yet, it can replace that copy. It's installed right away if it's
   the catalog's own version; otherwise it waits for a moderator's approval,
   even on a server that approves uploads automatically, and your signup is
   held until then. If either copy declares no version that can be compared,
   a moderator decides whether yours replaces the season's. Every signup for
   that game is then checked again against the new version. Those that pass
   carry on; those that don't are flagged, as a held signup is, until the
   player replaces the YAML or a moderator removes the signup. If the new version is rejected,
   the signups held for it are checked against the season's copy instead.
   Once the season is generated, it keeps the version its seed was made
   with. If the catalog has the game at least as new as your upload,
   the catalog's version is used instead.

   Once you've picked a game, step 2 offers a **starting YAML** for it to
   download: Archipelago's own template, with every option, its default and
   what it does, from the season's Archipelago version. An upload still
   waiting for approval has none until it's approved.
2. **Upload your options YAML.** It is checked against the season's installed
   worlds with Archipelago's own code, and has to pass before you can
   continue. Its `name:` has to be one plain name of at most 16 characters, without
   placeholders such as `{number}`, as that's how your slot is found once the seed is
   rolled. Errors are shown as Archipelago reports them. Nothing is saved
   until you submit, so while signups are open you can use this step to try
   out options.

Signing up takes you to your game's page, where you can invite co-op partners.

Each game on the season's page has a card that opens its own page, with notes
from its host, such as "Limiting myself to no double jump". On your own game's
page you can edit the notes until the season is generated, and replace the YAML
while signups are open. A new YAML is checked like a new signup, and is also how
you change your slot name. Until the season is generated, **Withdraw this
signup** at the bottom of the game's page takes it out of the season (after
asking); that also removes your partners from the game. Replacing the YAML
keeps them. The season's moderators can remove a signup there too.

A season's moderators can edit any game's notes at any time, and replace its YAML
until the season is generated, for example if it breaks generation.

### Co-op partners

On your game's page, **Create an invite link** for each partner, as many as you
need, and send it to them. They need an account here. The link opens a page
saying who's inviting them to what. They pick a seat name, which has to be
unique in the season, and claim the seat. Each link works once, and you can
revoke an unused one.

Before generation you can remove a partner, and partners can leave, rename their
seat and edit the game's notes with you. Once the season is live, seat names are
locked and nobody can be removed, so that the logs stay consistent. Someone who
stops playing keeps their seat while the others finish the game; if everyone on
a game has gone, a moderator can use **Mark finished** on its page to release it.

You can still invite someone to a live game, from its page on the live board.

You can play several games in a season. Once you have a signup, the page shows
**Add another game** instead of the form. Each game needs its own YAML, with its own
slot name and one player in the file. A season's moderators can limit how many games a
player can sign up with.

On some servers, uploading a world that isn't in the catalog makes it wait for
a moderator's approval. Your signup then shows as *held*. Its YAML can't be fully
checked until then, as that would run the world's code, so at upload it's only checked
for what can be read without it: valid YAML, one player, a free name, and the right
game. You can replace it while it waits. It's checked properly once the world is
approved. If that fails, or the world is rejected, the season's page says so: replace
the YAML from your game's page, or withdraw the signup there. A moderator can do either too,
because the season can't be generated until it's sorted out.

### After generation: your slot

When the season is generated, your signup's slot is yours, and your partners'
seats are theirs. Only a slot's players can hint on it. Slots can't be claimed or
given up by players. In a live season whose slots have no signup behind them, a
moderator assigns each one to an account from its game page (under
*Players*), or from the season's Slots page at `/s/<id>/claim`.

### Connecting

Open the season from the home page: a live season opens on its board. Its
**Live board** tab shows the season's progress, each game's location count,
how many of its items are still to find, what it has sent and received, when it
last checked a location, and recent activity. Each game's status is what its
client reports (connected, ready, playing, goaled), "released" once every one of
its locations is checked, and "—" when no client is connected. Many clients never report playing, so a connected game that checked
a location in the last 15 minutes shows as playing too. **full log →** opens the
season's whole activity log, which you can filter by sender and receiver. Its
**How to join** tab gives the season's address (`host:port`), its
connect password if one is set, the Archipelago version its server runs, which
can differ from season to season, and links to your own games. The password
only shows to the season's players, its moderators and sysadmins. Under forward
auth that needs `season_pages`: without it the board has no identity, so it
says who the password is for and doesn't show it. Install that version's
client, and connect it to that address using your slot name.

If your game needs a patch or output file (a ROM patch, a mod file, a save to
load), it's usually waiting on your slot's game page: see
[Your game files](#your-game-files) below. Most games connect directly and
need no file.

### Your game page

Click your slot on the live board to open its game page. It has four tabs:

- **Hints.** Your hint points and what a hint costs in this world. Search your
  item pool and hint an item. Hints already found for your items are listed;
  mark the ones you care about as **prioritized** so other players see them
  first. Hint points come from Archipelago: you earn them by checking
  locations.
- **Universal Tracker.** Which of your locations are in logic right now,
  recomputed a few seconds after your items or checks change.
- **PopTracker.** Upload a PopTracker pack (`.zip`) for your game to get its
  map and auto-tracking in the browser. A pack's code runs sandboxed and is
  stopped after 30 seconds (`pack_timeout_secs`); a pack that runs longer is
  refused, or shows an error on its tab.
- **Log.** This game's activity: items sent and received, hints, goal.

#### Your game files

When a season is generated, Archipelago produces a patch or output file for
each game that needs one. Bifrost picks out each slot's files from the seed
(by the slot number in Archipelago's usual file names) and lists them on that
slot's game page under **Your game files**, with a download link, the file
type and its size. Download them there and use them with your game's client
or patcher.

- Only the slot's players (its host and every partner's seat, for a co-op
  slot) and the season's moderators and sysadmins can see and download them.
- After a re-roll, the page offers the new seed's files; the old ones no
  longer fit the new game.
- The spoiler log and the server's own file are never offered to players.
- A common game's page shows how to join its server instead, with any
  client files it needs.
- If your game needs a file and none is listed, ask the season's moderators.
  A world that names its files unusually can't be matched to a slot; the
  moderators see such files in the season console's *Player files* tab and
  can hand yours over.

### Bonus hints: minesweeper

If the season's moderators turned it on, **minesweeper**, linked from your game page's
hint tab, earns bonus hints. Each board you clear without hitting a mine earns one
bonus hint, up to a daily limit the moderators set for the season (five
unless they change it; the minesweeper page says what it is), counted over
any 24 hours. Every board can be solved without guessing. Bonus hints are
spent automatically when you're out of hint points.

A season's minesweeper is for its players. The minesweeper linked from the home
page is for any account, and is free play: it counts toward the
all-time leaderboard but earns no hints.

### Common games

A season can include **common games**: co-op games the sysadmin hosts, such as
a Minecraft or Factorio server, that anyone with a game this season can join.
Each one is a single slot the whole group plays. It has its own hint points,
earned as the group checks its locations, which any player with a game of their
own can spend.

A common game's page gives its server's address, and its **How to join** tab
says how to join, with any client files it
needs. If the server only lets in the season's players, the page also asks for
the name you play it under, such as your Minecraft username. Register it there
before joining. One name covers every setup of its kind, so your Minecraft
username serves every Minecraft server, and nobody else can register it.

### Notifications

The envelope in the header, once you're signed in, is your mailbox. It glows
while there's something you haven't read; click it for your recent
notifications (read ones stay listed, up to the last 50), which marks them
read. You're told when:

- someone prioritizes a hint for an item that's in your world, so you know
  what they're waiting on;
- your signup needs attention: its YAML failed a check (say, after a newer
  version of its world was installed), or the world it was waiting for was
  rejected;
- a moderator approves or rejects a world you uploaded.

Moderators are also told, for the seasons they run, when an upload is waiting
for their approval, when a signup needs attention, when generating finishes or
fails, and when the season's game server stops unexpectedly (at most once in
six hours while it keeps stopping). Sysadmins are told when a world is offered
for the catalog, when a newer Bifrost is out, when a nightly backup fails, and
when installing an Archipelago version fails.

### Past seasons

Archived seasons stay on the *Past seasons* page (`/past`), linked next to the
home page's *Seasons* heading once there is one, newest first. Each card opens
the season's page, with tabs for its final standings, its minesweeper
leaderboards and its activity log, which you can page through and filter.

---

## Moderators

Moderators reach administration through the **admin** link in the header,
which opens the **Seasons** console. It lists every season. You get admin
links for the seasons you run, plus a form to create a new one.

### Creating a season

Give it a name. It starts in **Draft**. Open its admin page (the season
console) to set it up.

### The season console

The season console has six tabs:

- **Overview.** The season's state and lifecycle actions:
  - **Open / close signups.**
  - **Generate.** Stages the queued signups, rolls a seed, gives each signup's
    players their slot, starts the season's Archipelago server, and closes
    signups.
  - **Re-roll.** Regenerates the current lineup with a fresh seed and save.
    Players keep their slots; the game restarts.
  - **Moderators.** Add co-moderators (moderator accounts only; the field
    suggests them as you type, Tab or Enter fills in the highlighted name,
    and under single sign-on someone appears once they've signed in).

  Generation refuses while any signup is held, and names them. A warning shows
  when the server is short on memory for another live season.

  After a generation, the page keeps its whole log in a box that scrolls
  (opened at its end, where an error is), with **Copy** and **Download**
  buttons. It's open when the run failed, and after a test. A YAML can pass its check and still
  break generation: a world's own code only runs when the season is
  generated. To find which signup does, use **Test generation** (before
  generation only). It rolls the signups as generating would, but nothing goes
  live, the season stays as it is and the test seed is thrown away. Tick the
  players to leave out, and narrow it down until the test passes; signups that
  are held are left out anyway.
- **Signups & apworlds.** The roster with each signup's check result, the
  season's installed custom worlds and where each came from, and **apworlds
  waiting for approval**. A signup that failed its check is listed at the top
  under **Signups that need attention**, to replace its YAML or dismiss it.
  Approving installs the world and re-checks the signups held for it, and is
  possible only before generation. Rejecting leaves them flagged. Before
  generation you can also delete a signup or an installed world, or clear
  them all. Sysadmins can promote an installed world into the catalog from
  here, and a sysadmin's approve button adds the world to the catalog too
  (its **and add to the catalog** box, ticked by default). A moderator's
  approval passes the world to the sysadmins to consider for the catalog
  instead. When the catalog has a newer version of an installed world's game,
  the world gets an **update to the catalog's** button, which replaces it and
  checks every signup for the game against the new version. An upload that
  doesn't declare a newer version than the season's copy (say, neither
  declares one) can be approved with **replace anyway**.
- **Player files.** The per-player output files in the current seed, for
  download, plus the seed's spoiler log (for admins only). Players get their
  own files on their game page, so there's usually no need to send them out by
  hand. A file whose name doesn't say which slot it's for is listed here too,
  marked as not matched to a slot: hand that one to the right player
  yourself. Bifrost also logs such files after each generation.
- **Connection.** The season's **connect password**, and a **server console**
  for Archipelago server commands, such as `/send`, with auto-completion. A new
  password applies to the running server straight away. With an external
  Archipelago server the password belongs to that shared server, so only a
  sysadmin can change it. It applies to every season, and Bifrost restarts
  briefly once the host's helper (which reads `connect_password.request`) has
  set it. The address players connect to is shown above the
  tabs.
- **Options.** Choose who can see the season. A new season's pages after
  generation are for its players, moderators and admins, and you can open them to
  anyone. Its signups are open to any signed-in user, and you can make them private:
  only people with the link shown there can reach them. Non-members don't see a
  private season on the home page or in past seasons. Imported seasons stay
  open until you change them.
  Turn the season's minesweeper on or off,
  and set how many bonus hints a player can earn from minesweeper in any
  24 hours (5 by default; 0 means no limit). Also set how many games a player
  can sign up with (0, the default, means no limit); signups already made stay.
  Under **Common games**, add any of the catalog's common games before
  generating (see [Common games](#common-games-1)), and set the address each
  one's players join at. Once generated, the season keeps its common games, and
  each one's **allowlist** can be downloaded here, as text or JSON: the names
  this season's players registered for it.
- **Archive.** What you can do depends on the stage. Destructive actions ask you
  to type the season's name.
  - **Before generation: delete this season.** Removes it and everything in it.
  - **Live: archive this season.** Finishes it: the server is stopped, a summary is
    written for *Past seasons*, and the season's files are packed into a bundle. You
    can give it a final name as you archive it. The game must be connected (its
    board loaded) to archive.
  - **Live: or finish without archiving.** For a season that shouldn't be kept,
    such as a test: stops the server and deletes the season and everything in it,
    in one step. It doesn't appear under *Past seasons*. With an external
    Archipelago server, Bifrost can't stop it, so stop that server yourself.
  - **Live: cancel generation.** Stops the server and goes back to signups, as if the
    season had never been generated. All game progress is lost, and anyone who joined
    after generation needs a new invite link. Signups, YAMLs, notes, apworlds and
    partners from before generation stay.
    With an external Archipelago server, Bifrost can't stop it, so stop that server
    yourself.
  - **Archived: delete this season.** Sysadmins only. Removes it, its summary and its
    bundle.

A season's apworlds are locked once it's generated, as a re-roll needs them.

On a game page, the season's admins also see **Mark finished**. It registers
the player's goal (announcing it) and collects or releases their items
according to the server settings. It can't be undone from Bifrost.

### Season bundles

An archived season's admins can download its **bundle** from the Seasons
console. The bundle contains the summary, seed, save, YAMLs and worlds.
Another Bifrost instance can import it (see
[Importing past seasons](#importing-past-seasons)).

### Archipelago settings for a season

Hint cost, release and collect modes, and the other Archipelago generation
settings come from the instance's `host.yaml` (see
[Configuration](#configuration)). Each new season starts from a copy of it.

---

## Sysadmins

### Installing

**Container (recommended).** The image, published on `ghcr.io` with every
release (`latest`, or a version like `0.4.3`), contains Bifrost, a pinned
Archipelago build and bubblewrap:

```sh
podman run -d --name bifrost --stop-timeout 30 --security-opt unmask=/proc/* \
    -p 8080:8080 -p 38281-38300:38281-38300 -v bifrost-data:/var/lib/bifrost \
    ghcr.io/vidarrio/bifrost:latest    # or docker run
podman logs bifrost                  # the first-run /setup link
```

- `--security-opt unmask=/proc/*` lets the sandbox mount its own `/proc`.
  Without it, Bifrost falls back to a weaker sandbox and refuses custom
  apworlds. Docker needs `--security-opt systempaths=unconfined` for the same,
  plus `--security-opt seccomp=unconfined`, because Docker's default seccomp
  filter blocks the namespace calls bubblewrap makes (Podman's allows them),
  and `--security-opt apparmor=unconfined` on hosts that use AppArmor. Those
  turn Docker's own filters off for the whole container, Bifrost included,
  leaving bubblewrap and Bifrost's own syscall filter to isolate the apworld
  code; Podman needs neither. The console's settings page shows which sandbox
  tier is active.
- `--stop-timeout 30` gives live servers time to save on shutdown.
- Publish the whole Archipelago port range. Its size caps how many seasons can
  be live at once.
- To build the image yourself instead: `podman build -t bifrost .` in a
  checkout, then run `bifrost` in place of the published image.

**Native single file (Linux x86_64).** A static binary with its own Python and
Archipelago appended. It unpacks them into the data directory on first run.
Download `bifrost-<version>-x86_64-linux` and `SHA256SUMS` from a
[release](https://github.com/vidarrio/bifrost/releases), then:

```sh
sha256sum -c SHA256SUMS
chmod +x bifrost-<version>-x86_64-linux
./bifrost-<version>-x86_64-linux
```

To keep it, install it under a plain name, such as `/opt/bifrost/bifrost`, and
run it from a service (there's a systemd unit under
[Running on Windows](#running-on-windows) that works on any Linux). For it to
update itself, the user Bifrost runs as must own the file and be able to write
to its folder (`bifrost update` writes the new file next to it), so a
root-owned folder like `/usr/local/bin` won't do.
`bifrost update` keeps whatever name the file has, so a name with a version in
it would go stale.

To build it yourself instead: `packaging/bundle/build.sh` in a checkout puts it
in `dist/`.

Both the image and the file carry build provenance from the release workflow;
`gh attestation verify <file> -R vidarrio/bifrost` (or
`gh attestation verify oci://ghcr.io/vidarrio/bifrost:<version> -R vidarrio/bifrost`)
checks that they were built by this repository from the release's tag.

Without `BIFROST_DATA`, it keeps its data in `$XDG_DATA_HOME/bifrost` (usually
`~/.local/share/bifrost`), or in `/var/lib/bifrost` when run as root. Install
`bubblewrap` on the host for the strong sandbox, which custom apworlds need.

Put Bifrost behind a reverse proxy that terminates HTTPS. Session cookies are
marked `Secure`. Add the proxy's address to `trusted_proxies` so per-client
rate limiting sees real client addresses. Bifrost listens on every interface
by default; with the proxy on the same host, set `bind = "127.0.0.1"`
(`BIFROST_BIND`) so nothing reaches Bifrost around the proxy. In the
container, leave `bind` alone and publish the web port on the host's loopback
instead (`-p 127.0.0.1:8080:8080`). The Archipelago port range still has to be
reachable by players.

### Running on Windows

Bifrost needs Linux, but a Windows PC can host it through
[WSL2](https://learn.microsoft.com/windows/wsl/), which runs a real Linux
kernel. These steps haven't been tested on Windows by the project yet; please
report what does or doesn't work in an issue. Whichever route you take, check
afterwards that **Console → Settings** shows the bubblewrap sandbox tier,
which custom apworlds need.

Install WSL2 from an administrator PowerShell, then restart:

```powershell
wsl --install            # Ubuntu by default
```

**Container, through Docker Desktop.** Install
[Docker Desktop](https://docs.docker.com/desktop/setup/install/windows-install/)
with its WSL2 backend, turn on *Start Docker Desktop when you sign in*, and
run in PowerShell:

```powershell
docker run -d --name bifrost --restart unless-stopped --stop-timeout 30 `
    --security-opt seccomp=unconfined --security-opt systempaths=unconfined `
    -p 8080:8080 -p 38281-38300:38281-38300 -v bifrost-data:/var/lib/bifrost `
    ghcr.io/vidarrio/bifrost:latest
docker logs bifrost      # the first-run /setup link
```

The two `--security-opt` flags let bubblewrap run inside the container (see
[Installing](#installing)). The data stays in the named volume, inside Docker
Desktop's Linux VM. The container only runs while someone is signed in to
Windows, since Docker Desktop is a desktop app. Podman Desktop also runs the
image (with the Podman flags from [Installing](#installing)), but on Windows
it publishes ports on `127.0.0.1` only, so other machines can't reach it.

**Native single file, inside the WSL2 distro.** This route runs without anyone
signed in and needs Windows 11 22H2 or later to be reachable from other
machines (see below). In the Ubuntu shell, systemd must be on: it is in a fresh
Ubuntu from `wsl --install`; otherwise put `[boot]` / `systemd=true` in
`/etc/wsl.conf` and run `wsl --shutdown` from PowerShell. Then download the
release straight into Ubuntu and install it as a service:

```sh
v=0.4.3    # the release you want
curl -LO https://github.com/vidarrio/bifrost/releases/download/v$v/bifrost-$v-x86_64-linux
curl -LO https://github.com/vidarrio/bifrost/releases/download/v$v/SHA256SUMS
sha256sum -c SHA256SUMS
sudo apt update && sudo apt install bubblewrap
sudo useradd --system --home-dir /var/lib/bifrost --shell /usr/sbin/nologin bifrost
sudo install -d -o bifrost -m 700 /var/lib/bifrost
sudo install -d -o bifrost /opt/bifrost
sudo install -o bifrost -m 755 bifrost-$v-x86_64-linux /opt/bifrost/bifrost
sudo tee /etc/systemd/system/bifrost.service >/dev/null <<'UNIT'
[Unit]
Description=Bifrost
Wants=network-online.target
After=network-online.target

[Service]
User=bifrost
Environment=BIFROST_DATA=/var/lib/bifrost
ExecStart=/opt/bifrost/bifrost
Restart=on-failure
# Stop Bifrost first and let it shut the Archipelago servers down (they save);
# systemd's default would stop them all at once.
KillMode=mixed
TimeoutStopSec=30

[Install]
WantedBy=multi-user.target
UNIT
sudo systemctl enable --now bifrost
journalctl -u bifrost     # the first-run /setup link
```

The same unit works on any Linux with systemd. Keep the data directory on the
Linux side (as above), not under `/mnt/c`: files on the Windows drive are much
slower from WSL, and Linux permissions don't hold there.

**Reaching it from other machines.** Docker Desktop publishes the ports on
Windows itself. WSL2's own network sits behind NAT by default, so for the
native file turn on mirrored networking in `%UserProfile%\.wslconfig`, then
run `wsl --shutdown`:

```ini
[wsl2]
networkingMode=mirrored
```

Mirrored networking needs Windows 11 22H2 or later. On older Windows, use the
Docker Desktop route instead. Either way, allow the web port and the whole
Archipelago port range through the Windows firewall, from an administrator
PowerShell:

```powershell
New-NetFirewallRule -DisplayName Bifrost -Direction Inbound -Protocol TCP `
    -LocalPort 8080,38281-38300 -Action Allow
# Native file with mirrored networking: WSL's own firewall too
New-NetFirewallHyperVRule -Name Bifrost -DisplayName Bifrost -Direction Inbound `
    -VMCreatorId '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}' -Protocol TCP `
    -LocalPorts 8080,38281-38300 -Action Allow
```

Players outside your network also need those ports forwarded on your router.
Set the **connect host** under *Console → Settings* to the address they reach,
and put Bifrost behind a reverse proxy for HTTPS as on Linux.

**Keeping it running.** WSL2 starts with the first `wsl` command, not with
Windows, and stops a little while after its last one exits. To start the
native service with Windows and keep it up, add a Task Scheduler task that
runs at startup, with *Run whether user is logged on or not*:

```text
wsl.exe -d Ubuntu --exec sleep infinity
```

Turn off sleep in Windows' power settings too: a sleeping PC disconnects every
player and pauses the seasons.

### First run

The log prints a one-time `/setup?token=…` link. Open it to create the first
sysadmin. Then:

1. **Console → Settings**: set the **connect host** players' Archipelago
   clients use; season boards show it with each season's port. Optionally
   set the **site address**, Bifrost's own address, which the home page shows
   next to its title. Left empty, the home page uses the address in
   `server.public_url` (`BIFROST_PUBLIC_URL`), without its scheme, if that's
   set. You can also set a home link for the header pill and what the pill
   says (HOME unless you name it), and Discord servers for the home page.
2. **Console → Users & links**: mint invites.
3. **Console → Seasons**: create a season and open its signups. Or hand that
   job to a moderator.

### Updating Bifrost

Bifrost's version numbers follow [semantic versioning](https://semver.org/).
Before 1.0, a new minor version (`0.5.0`) can bring new features or breaking
changes, and a patch version (`0.4.3`) brings fixes, and sometimes new
documentation, but no new features or behaviour changes. Each release's notes
are on the [releases page](https://github.com/vidarrio/bifrost/releases) and
in the [changelog](../CHANGELOG.md). Sysadmins see a banner in the console
when a newer release is out (see [Configuration](#configuration)).

**Running as root.** Bifrost refuses to run as root, including its commands, so use
`sudo -u bifrost env BIFROST_DATA=/var/lib/bifrost` for those. To run as root anyway,
set `BIFROST_ALLOW_ROOT=1` in the environment (`config.toml` can't set it). Game code then
runs as root, so only do this with worlds you trust: bubblewrap, if you have it, limits it,
but what it writes in the season's folder is then root's, and Bifrost reads from there. The
data directory is `/var/lib/bifrost` by default, and run as root, Bifrost won't start if
another user could change it, anything in it, a folder above it or a link on the way to
it. That doesn't tell you what's already there: don't `chown` a directory another user
has had to root and run from it.

**Permissions.** Bifrost keeps its data directory to its own user, as it holds password
hashes, tokens, spoilers and Archipelago passwords. Each start, it tightens the directory
to at most `0711` and its own files in it to at most `0700` (it won't touch files another
user owns, such as a `config.toml` you own, or do this when run as root). A host's
service that reads `connect_password.request`, for an external server, needs to run as
Bifrost's user, or as root.

**Copying the data directory.** The database runs in write-ahead mode, so while
Bifrost runs, recent changes live in `bifrost.db-wal` beside `bifrost.db`. Keep the data
directory on a local filesystem, not a network share. To copy the database, use
`bifrost backup`, or stop Bifrost first. To go back to a backup, use `bifrost backup
restore`, not a copied file.

**What an update does.** Updating means stopping Bifrost, swapping the image
or file, and starting it again. Unless the changelog says otherwise, everything
else carries over. Bifrost is in very early development, so a version can break
things: read the changelog first.

- **The data directory and database.** On its first start the new version
  takes a pre-upgrade backup and then upgrades the database (see
  [Backups](#backups)). It logs the exact command to go back.
- **From 0.2 or earlier.** There is no upgrade path: Bifrost refuses a data
  directory from before 0.3.0, so start 0.3.0 or later with an empty one.
- **Live seasons.** Their Archipelago servers save and stop with Bifrost, and
  start again with it. Players' clients reconnect on their own after a few
  seconds, and the web pages work again once Bifrost is back. Give the container
  a stop timeout (`--stop-timeout 30`) or the service manager a stop delay, so
  the servers have time to save.
- **Archipelago versions.** Each season stays on the Archipelago version it
  was generated with, even when a new Bifrost bundles a newer one. If that
  version's install is gone (say, a new image no longer bundles it), Bifrost
  reinstalls it on start; only if that fails does the season start on the
  active version instead, with a warning in the log. New seasons use whichever
  version is active on the settings page.

Pick a quiet moment, such as between seasons or when few players are
connected, but there's no need to wait for a season to end.

**Container image.** Each release is tagged `X.Y.Z`, `X.Y` and `latest`
(a pre-release gets only its `X.Y.Z-…` tag).
Pinning `X.Y` (say `ghcr.io/vidarrio/bifrost:0.4`) gets fixes but no
surprise minor versions. To update, pull the image and recreate the container
with the same volume and flags:

```sh
podman pull ghcr.io/vidarrio/bifrost:0.4
podman stop bifrost && podman rm bifrost
podman run -d --name bifrost … ghcr.io/vidarrio/bifrost:0.4   # as before
```

To update automatically, run the container under systemd (a Quadlet
`.container` file) with the label `io.containers.autoupdate=registry`, and
enable `podman-auto-update.timer`. Podman then pulls the tag daily and
restarts the container when it moved. With Docker, Watchtower does the same.

**Native single file.** Update it in place:

```sh
sudo -u bifrost env BIFROST_DATA=/var/lib/bifrost /opt/bifrost/bifrost update        # the newest release
sudo -u bifrost env BIFROST_DATA=/var/lib/bifrost /opt/bifrost/bifrost update 0.4.3  # or a given version
sudo systemctl restart bifrost
```

`bifrost update` downloads the release's file and checks it against the
release's `SHA256SUMS`, whose signature must verify against the release key
built into Bifrost. It then puts the file in place of the running one and
keeps the old one next to it as `<name>.previous`. Run it as the user that
owns the file, with the service's data directory (`BIFROST_DATA`): it uses
the Python unpacked there, and with another data directory it would unpack a
fresh copy first. Bifrost keeps running the old version until you restart it.
The signature is made by the release workflow with a key only the project
holds, so a file swapped into a release, or a release published without that
key, is refused. Releases from before signing started (0.1.0 to 0.1.2) can't
be installed this way. To check a file's build provenance,
download it yourself and verify it as described under
[Installing](#installing).

**Going back.** If a new version misbehaves, stop it, restore the
pre-upgrade backup it took, and start the old version. The new version's log
gives the restore command with the backup's full path; `bifrost backup list`
lists the backups by name (find `…-pre-upgrade-from-<old version>.zip`), and
they live in the backup directory (`$BIFROST_DATA/backups` unless moved).
Pass `restore` the full path:

```sh
bifrost backup restore /var/lib/bifrost/backups/bifrost-…-pre-upgrade-from-0.4.2.zip
```

With the container stopped, run the restore in a one-off container on the
same volume, then start the old image tag:

```sh
podman run --rm -v bifrost-data:/var/lib/bifrost ghcr.io/vidarrio/bifrost:0.4.2 \
    backup restore /var/lib/bifrost/backups/bifrost-…-pre-upgrade-from-0.4.2.zip
```

For the single file, move `<name>.previous` back into place. An older Bifrost
refuses a data directory whose database a newer one has moved to a newer
schema, so restore the backup first.

### Users and invites

**Console → Users & links**:

- **Single-use invites**: one account, then the link is dead. Each lasts the
  number of days you pick (7 by default).
- **Community invites**: multi-use links that last the number of hours you
  pick (48 by default), for posting in a group chat. Revocable early; each
  shows how many accounts it created.
- **Reset links**: give one to a user who forgot their password. Any reset
  ends their existing sessions.
- **Roles**: user, moderator, sysadmin. You can also disable accounts.

### The moderator log

The console's **Moderator log** tab (sysadmins only) lists the changes
moderators and sysadmins make in season or instance administration, newest
first: approvals and rejections, generating and re-rolling, removing signups
and worlds, adding moderators, assigning slots, role changes, settings, and
every command typed into a season's server console. It also lists what they
do with a moderator's powers on players' pages: replacing or removing
someone's signup, finishing a slot, PopTracker packs, prioritizing as admin.

Each entry says who did it, in which season, the form they sent (passwords
and tokens left out, a password set from the console too) and how it went:

- *ok*: Bifrost answered without refusing. A few refusals on players' pages
  send you back where you were instead of showing an error, so they show as
  *ok*; the form they sent is in the entry all the same.
- *refused*: an error page or reply.
- *unfinished*: the request never completed. Each entry is written before
  the action runs, so one that's cut short is still there.

Filter it by moderator, season and action. It's split into numbered pages,
each holding as many entries as fit your window (at least one), so a page
doesn't need scrolling; resizing the window refits it. Each entry is one line,
cut short where it's long: press it (or tab to it and press Enter) to see all
of it. Entries are kept for a year, and they stay when the season or account
is deleted (marked *gone*). Players' own actions, such as signing up or
hinting, aren't in it.

### The apworld catalog and approval

**Console → Apworlds** holds the **catalog**: custom worlds you have vetted.
Players can pick them at signup. The game and version are read from the
world's `archipelago.json`, and you can override them. Each entry has two
notes: a **public note**, which players see beside the game on the Games page
(say, which edition of the game it needs), and an **admin note** only
sysadmins see (say, where it came from and who vetted it). Edit them from the
entry's notes link on the catalog page.

The catalog holds one version of each game, and a player's upload of a game
the server already has uses the server's version. A season keeps one world
per game: an upload of a game it has uses that copy, unless it's newer and the
season isn't generated yet, in which case it replaces that copy once it's
approved (see [Signing up for a season](#signing-up-for-a-season)). Otherwise
an upload of a
catalog game installs the catalog's version, and an upload of a core game
installs nothing (Archipelago always loads its own core worlds, so a core game
can't be replaced).

If the upload is newer than the catalog's version, it's listed under **Worlds
offered for the catalog**, with its file to download. So is a world a season
moderator (not a sysadmin) approves, if the catalog doesn't have its game at
least as new, marked with who approved it. A sysadmin approving an upload in a
season can add it to the catalog straight away instead: the approve button's
**and add to the catalog** box is ticked by default. The game and version
there are what the upload claims, so vet its code before you **replace the
catalog's version** with it (or **add to the catalog**, for a game it doesn't
have): catalog worlds are trusted on every season. Or
**dismiss** it. Each player keeps at most one offer per game (a newer upload
replaces theirs), and at most 20 wait at once.

Adding a world whose game is already in the catalog, from the form or with a
season's **add to catalog** button, replaces that game's entry, but only with
a newer version: to go back to an older one, remove the entry first. Seasons
that installed the old version keep it.

The **approval toggle** decides what happens to other uploads:

- **Manual** (default): uploads wait for a season moderator's approval. Until
  then, Archipelago never loads them.
- **Automatic**: uploads of new games install straight away. A newer version
  of a game a season already has still waits for a season moderator, since it
  would change the code everyone signed up with that game plays. So does an
  upload that might be a game the season has: one whose manifest names no
  game, or any upload while one of the season's worlds names no game (the
  approval list says which). Removing that world, or replacing it with a
  version whose manifest names its game, lets new games install right away
  again.

Every installed world is pinned by its SHA-256. A world file that changes
after upload, or appears without going through Bifrost, is refused.

### Common games

A **common game** is a co-op game you host yourself, such as a Minecraft,
Factorio or Terraria server, that a season includes as one slot everyone plays.
You keep a catalog of them, and each season's moderators pick from it. A season
can have several, including two setups of one game, such as a vanilla
Minecraft server and a modpack one.

Each setup is a folder under `common/` in the data directory, named by its key:
lower-case letters, digits, `.`, `_` or `-`, such as `vanilla.26.2` or
`atm10`. It holds a `game.toml`:

```toml
name = "Minecraft 26.2"         # shown on the board and the game page
slot = "Vanilla"                # the player name its YAML declares
yaml = "player.yaml"            # its player options (this is the default)
apworld = "minecraft.apworld"   # only for a world Archipelago doesn't ship
address = "mc.example:25565"    # where players join; a season can change it
guide = "guide.md"              # how to join, in Markdown (this is the default)

[identifier]                    # if the server only lets in the season's players
kind = "minecraft"              # setups of one kind share players' names
label = "Minecraft username"
pattern = "[A-Za-z0-9_]{3,16}"  # a regular expression the whole name must match
hint = "3 to 16 letters, digits or underscores"

[[download]]                    # client files the game page offers, if any
file = "client/aprandomizer-2.2.1-26.2.jar"
label = "Archipelago Randomizer mod"
```

- The YAML's `name:` has to be the `slot` it says. Once a season adds a setup,
  that name is reserved in the season, so no signup or seat can take it.
- An apworld you put in a setup's folder is trusted like Bifrost's own, and
  uploads can't use its file name. One uploaded through the console isn't: it's
  a custom world, so it only runs where custom worlds can (see
  [Isolation](#isolation)), and the console only takes one there. The console
  marks such an apworld in the setup's `.uploaded-apworld`. To trust a file you
  put in place of one, delete that file.
- The guide is shown on the game page. `{address}` and `{slot}` in it are filled
  in with the season's address and the slot's name. HTML in it is shown as
  text, and links only go to web pages or within Bifrost.
- Downloads are only the files the setup lists, from inside its folder.
- The season console flags a setup it can't read and says why. Bifrost reads the
  catalog as it goes, so there's nothing to restart.

**Console → Common games** does the same from the browser, for sysadmins. It
lists each setup with the seasons using it. You can make a setup, edit its
fields, allowlist name, guide and YAML, upload or remove its apworld and
downloads, and delete it once no season that isn't archived includes it. Each
change is checked like a setup on disk and refused, leaving the files as they
were, if the setup wouldn't load after it. Downloads can be up to 1 GiB, and an
apworld up to 32 MiB. A setup that can't be read can be
fixed there too. Saving rewrites `game.toml`, so comments in it are lost.
A season keeps the slot name it added a setup with: if you change a setup's
slot, the season's moderators remove it and add it again before generating.

[docs/examples/common](examples/common) has a Minecraft setup to start from.

Bifrost never reaches the game's server. Once a season is generated:

1. Set the server up with the slot's file from the season console's **Player
   files** tab, such as the `.apmc` for Minecraft.
2. Apply the **allowlist** from the season console's options, and update it
   when players register. Players see the address the season gives.

To do this with a script of your own instead, make an **export token** under
**Settings → Common-game export**. It's shown once, and only its hash is kept;
replace it to stop the old one working, or revoke it to turn the export off.
It only reads, and only these:

- `GET /export/commons`: every live season's common games as JSON, each with
  its season's id and seed name, its key, name, slot, address, its allowlist's
  URL and count, and its slot's files with their URLs. The seed name changes
  when a season is re-rolled, which is when the server needs its new file.
- `GET /export/<season>/<key>/allowlist`: one name per line, or a JSON array
  with `?format=json`.
- `GET /export/<season>/<key>/file?name=<name>`: one of the slot's files, by
  the `name` the index gives it (its path in the seed; `filename` is just its
  file name). Each file's `url` in the index already has it.

Send the token as a bearer token:

```sh
printf 'Authorization: Bearer %s\n' "$TOKEN" > bifrost-export.hdr    # chmod 600
curl -H @bifrost-export.hdr https://bifrost.example/export/commons
```

Behind forward auth, `/export` is one of the public paths: leave it out of the
proxy's sign-in, and let the `Authorization` header through.

[docs/examples/common/sync](examples/common/sync) shows two ways to go about
it: copying the allowlist into place on a timer, and applying it to a running
Minecraft server over RCON.

### Archipelago versions

The image and bundle ship a pinned Archipelago. **Settings → Archipelago**
manages further versions:

- **Check for releases.** Lists recent releases of Bifrost's Archipelago fork.
  GitHub limits anonymous lookups to 60 an hour per address; set
  `GITHUB_TOKEN` in Bifrost's environment to lift that.
  The fork is upstream Archipelago plus small compatibility patches, such as
  silencing join and leave announcements for Bifrost's own connections.
- **Install.** Builds the release with its own Python environment. It can only
  be used once a sandboxed test generation passes with it.
- **Use for new seasons.** Signup checks and new generations use this version.
  A live season keeps the version it was generated with until it's re-rolled
  or archived, so switching never changes a running game.
- **Remove.** Refused for the bundled version, the active one, and any version
  a season still uses.

### Backups

Backups run nightly (04:00 UTC by default), and on demand with **Settings →
Back up now**. Retention keeps the newest backup of each of the last 7 days,
4 weeks and 3 months, within 5 GiB by default. The settings page lists backups
for download or deletion. Each backup is a zip of the database plus the data
directory. The Archipelago installs aren't included because they can be
reinstalled. A backup is skipped, with a warning in the log, when the disk is
nearly full.

To restore, stop Bifrost first, then run:

```sh
bifrost backup restore <backup.zip>
```

The current contents are moved aside to `.pre-restore-<time>/`, not deleted.
Prefer a backup directory on another disk (`[backup] dir`).

Bifrost also backs up on the first start after an upgrade (or a downgrade),
before the new version touches the database, and logs the command to go back.
These are named after the version they go back to
(`…-pre-upgrade-from-0.4.2.zip`), and the newest three are kept regardless of
the retention settings. If that backup fails, Bifrost doesn't start when
the upgrade would change the database; free up space and start it again. An
older Bifrost refuses a data directory whose database a newer one has moved to
a newer schema: run the newer version, or restore the pre-upgrade backup.

Only starting the server upgrades a data directory. Commands such as
`bifrost auth status` leave it as it is, and refuse to run on one whose
database schema isn't this version's. If it's older, start the server once
to upgrade it; if it's newer, use the newer version's commands.
A new, empty data directory is set up by any command, and `bifrost backup
list`, `bifrost backup restore` and `bifrost config example` always work.

### Live load

**Settings → Load** shows host memory, CPU and disk over the last hour, and
what each live season's server and the sandboxed helpers use. It warns when
memory, CPU or disk run short. A season's console also warns before go-live
if another server probably wouldn't fit.

### Importing past seasons

Upload a season bundle (`.tar.gz`) under **Console → Seasons → Import a
finished season**, or on the host run:

```sh
bifrost season import <bundle.tar.gz>
```

The season appears under *Past seasons*. A season whose seed is already
present is refused.

### Sign-in modes

**Native** (default): usernames and passwords managed by Bifrost.

**Forward-auth**: an identity provider authenticates users through your
reverse proxy (for example oauth2-proxy with Traefik), and Bifrost reads the
identity headers the proxy sets. The mode is exclusive: in forward-auth mode
there are no Bifrost passwords. Switch with:

```sh
bifrost auth mode forward-auth       # or: native. Either way, restart Bifrost to apply
```

Switching ends every session, so everyone signs in again afterwards.

Configure it under `[forward_auth]`:

- Bifrost trusts identity headers only from a configured proxy: a shared
  secret header the proxy adds (`secret_header` + `secret`), and/or the proxy's
  address in `trusted_proxies`. Every configured check must pass. With neither
  configured, nobody is trusted. Prefer the secret header: in some container
  and NAT setups every client appears to come from the same gateway address,
  and if that address is in `trusted_proxies`, a client that reaches Bifrost
  directly is trusted too. Binding Bifrost to `127.0.0.1` (see
  [Installing](#installing)) closes that path when the proxy runs on the same
  host.
- `role_groups` maps groups to roles, for example
  `sysadmin=archipelago_admins,moderator=archipelago_moderators,user=archipelago_users`.
  When it's set, the identity provider decides roles, and users in none of the
  groups are refused. Without it, new accounts are users and roles are set
  in the console. There's no `/setup` link under forward auth, so make the
  first sysadmin with `bifrost admin set-role <username> sysadmin` after
  their first sign-in.
- Bifrost reads the user's id from `X-Auth-Request-User`, their name from
  `X-Auth-Request-Preferred-Username` and their groups from
  `X-Auth-Request-Groups`, as oauth2-proxy sends them with
  `--set-xauthrequest`. For other names set `subject_header`,
  `username_header` or `groups_header` (`BIFROST_FWD_SUBJECT_HEADER`,
  `BIFROST_FWD_USERNAME_HEADER`, `BIFROST_FWD_GROUPS_HEADER`).
- `sign_in_url` / `sign_out_url` are used for the header's links.

Private seasons need the proxy's identity on their pages too, so `/board`, `/log`
and `/season` belong in the rule below. Once they're covered, set `season_pages =
true` under `[forward_auth]` (`BIFROST_FWD_SEASON_PAGES`). Only then does Bifrost
believe identity headers on those pages; with it set and the paths not covered,
anyone could claim to be anyone there. Without it, nobody can read a private
season's pages, or any season's before generation, sysadmins included, and since
new seasons are private that means every new season once it's generated. Open
seasons' pages work without it, as long as the proxy lets those paths through. The
home page and the Past seasons page see no identity under forward auth, so they
first list only seasons open to anyone, then load the seasons the signed-in user
can see, private ones included, from `/api/home`, which the proxy covers like the
rest of `/api`.

The proxy must run forward-auth on every signed-in path. That includes the
season-scoped forms under `/s/<id>/`, not only the plain prefixes. Otherwise a
client can send its own identity headers through the proxy. The signed-in
prefixes are `/admin`, `/board`, `/log`, `/season`, `/claim`, `/hint`, `/signup`, `/seat`, `/game`, `/prioritize`,
`/minesweeper`, `/api` and `/common`. Everything else is public. A Traefik rule
covering both forms looks like:

```
PathRegexp(`^(/s/[^/]*/+|/)(admin|board|log|season|claim|hint|signup|seat|game|prioritize|minesweeper|api|common)`)
```

Match any season id there, not just digits, so that no spelling of a season
URL slips past the rule. Bifrost itself only accepts a generated id there.

### Isolation

Anything that runs apworld code or an uploaded PopTracker pack's Lua runs
sandboxed. That covers YAML checks, generation, seed decoding, the Archipelago
servers and PopTracker packs. With bubblewrap available, the sandbox gives each
helper:

- no network (the servers excepted; the in-logic tracker reaches its season's
  server through a relayed socket);
- a read-only system;
- write access only to the season's own output;
- a syscall filter that refuses what Python has no use for and what widens the
  kernel's attack surface (new namespaces, mounts, kernel keyrings, BPF,
  `ptrace`, io_uring and the like, and sockets other than Unix, IP and netlink
  ones).

Without bubblewrap, Bifrost applies resource limits and the syscall filter
only, and refuses custom apworlds unless you explicitly set
`allow_unsandboxed_custom_worlds`. The settings page shows which tier is
active. Resource limits for checks and generation are under `[sandbox]`, and
`[sandbox] mode` (`BIFROST_SANDBOX`) forces a tier: `bwrap` refuses to start
without working bubblewrap, and `none` keeps only the resource limits.
PopTracker packs are allowed on either tier, since their Lua has no file or
network access of its own; each runs under a 1 GiB memory limit and
`pack_timeout_secs`. A pack that hits a limit isn't run again for a minute, then
longer each time up to about an hour, or until it's replaced. Viewers of a slot
share one run, which repeats only when something changed, and a slow pack's
tracker updates less often, so that it runs at most a quarter of the time.

Every sandboxed job is also capped in processes and open files. The process
cap counts all of Bifrost's user's processes, so run Bifrost as a dedicated,
non-root user (the image and the systemd unit above do). For a firmer bound,
give Bifrost a cgroup process limit as well: `TasksMax=` in its systemd unit,
or `--pids-limit` on the container.

### Configuration

Settings come from the environment or from `$BIFROST_DATA/config.toml`. The
environment wins. Print a commented template of every setting with:

```sh
bifrost config example
```

Keep `config.toml` at `chmod 600`, since it can hold secrets. Page-level
settings, such as the connect host, home page, Discords, apworld approval and
Archipelago versions, are set in the console instead.

Once a day Bifrost asks GitHub whether a newer Bifrost has been released, and
sysadmins see a banner in the console when one has (**Settings** shows the
running version and what the last check found). It downloads nothing. Turn it
off with `[updates] check = false` (`BIFROST_UPDATE_CHECK=off`). Set
`GITHUB_TOKEN` to avoid GitHub's anonymous rate limit.

By default Bifrost runs each live season's Archipelago server itself. With
`[archipelago] mode = "external"` (`BIFROST_AP_MODE`) it uses a server you run
yourself instead, set by `url`, `slot`, `password` and `admin_password` in the
same section (see `bifrost config example`).

Archipelago's own generation settings (hint cost, release and collect modes,
and so on) come from `$BIFROST_DATA/host.yaml` if you put one there. Each new
season starts from a copy of it. Archipelago's defaults apply otherwise.

### Command line

The CLI works on the data directory directly. It is also the break-glass path
when nobody can sign in. The admin commands print a link's path only; set
`public_url` (`BIFROST_PUBLIC_URL`) for them to print whole links.

```
bifrost auth status                       show the sign-in mode and accounts
bifrost auth mode native|forward-auth     switch sign-in mode (restart to apply)
bifrost admin reset-link <username>       mint a 24 h password-reset link
bifrost admin create-sysadmin <username>  create a sysadmin + reset link
bifrost admin set-role <username> <role>  user|moderator|sysadmin
bifrost backup now | list | restore <zip> backups (restore with Bifrost stopped)
bifrost season import <bundle.tar.gz>     add a finished season from a bundle
bifrost config example                    print the configuration template
bifrost update [<version>]                replace the single-file build with the
                                          newest release (or <version>)
```

### Data directory

Everything mutable lives in one data directory: the database, seasons,
catalog, Archipelago installs, archives and backups (unless moved). Back it
up, or let the nightly backups do it, and keep it on persistent storage.
