# Bifrost quickstart

The short version: the steps each role takes, and nothing more. The
[user guide](USER_GUIDE.md) has the details behind every step.

- [Players](#players): sign up, connect, play.
- [Moderators](#moderators): run a season.
- [Sysadmins](#sysadmins): install Bifrost and invite people.

## Players

1. **Get an account.** Open the invite link you were given and pick a username
   and password. (If your server signs in through an identity provider, use
   **sign in** in the header instead.)
2. **See what you can play.** **Games on this server**, from the home page,
   lists every game and its version.
3. **Sign up.** **Sign up for a season** on the home page, and pick the season.
   Pick your game, then upload your options YAML. Download the starting YAML
   offered there if you don't have one. Its `name:` is your slot name: one
   plain name of at most 16 characters. Your YAML is checked on the spot, and
   nothing is saved until it passes and you submit.
4. **Bring a friend (optional).** On your game's page, create an invite link
   so a partner can play the same slot with you.
5. **Wait for generation.** When a moderator generates the season, your slot
   is yours: the home page shows your game on the season's card.
6. **Connect.** Open the season from the home page. Its **How to join** tab
   gives the address, the password and the Archipelago version. Connect that
   version's client with your slot name. If your game needs a patch or mod
   file, it's on your game page.
7. **Play.** Your game page has your hints (with item search), Universal
   Tracker's in-logic list, PopTracker maps, and your game's log. The live
   board shows everyone's progress.

More: [Players](USER_GUIDE.md#players) in the user guide.

## Moderators

1. **Create a season.** **admin** in the header, then the form on the
   **Seasons** console. It starts as a draft.
2. **Open signups.** On the season's admin page (**Overview**).
3. **Approve uploads.** If your server has uploads wait for approval, approve
   or reject a player's custom world on the **Signups & apworlds** tab.
   Signups for it wait until then. The envelope in the header tells you when
   one is waiting.
4. **Test it (optional).** Open **Test generation** on **Overview** and press
   **Run a test generation**: it rolls a seed without going live. If it fails,
   the log below says why, and you can leave players out to find the one that
   breaks it.
5. **Generate.** **Generate the season** rolls the seed, gives everyone their
   slot, starts the server and closes signups.
6. **When it's over, archive it.** On the **Archive** tab. It stays on the
   *Past seasons* page, linked from the home page. A test season you don't
   want to keep can be deleted there instead, without archiving.

More: [Moderators](USER_GUIDE.md#moderators) in the user guide.

## Sysadmins

1. **Install.** The container is the easy way:

   ```sh
   podman run -d --name bifrost --stop-timeout 30 --security-opt unmask=/proc/* \
       -p 8080:8080 -p 38281-38300:38281-38300 -v bifrost-data:/var/lib/bifrost \
       ghcr.io/vidarrio/bifrost:latest
   podman logs bifrost
   ```

   With Docker, use `docker` and replace `--security-opt unmask=/proc/*` with
   `--security-opt systempaths=unconfined --security-opt seccomp=unconfined`
   (and `--security-opt apparmor=unconfined` on hosts with AppArmor). There's
   also a single-file Linux build, and Windows runs either under WSL2: see
   [Installing](USER_GUIDE.md#installing) and
   [Running on Windows](USER_GUIDE.md#running-on-windows).
2. **Put it behind HTTPS.** Use a reverse proxy in front of port 8080. If the
   proxy is on the same machine, publish the web port as
   `-p 127.0.0.1:8080:8080` so nothing reaches Bifrost around it. Players'
   Archipelago clients connect to the port range (38281–38300) directly.
3. **Create the first sysadmin.** The log prints a one-time `/setup?token=…`
   path. Open it on your HTTPS address (sign-in cookies only work over HTTPS).
4. **Set the connect host.** **Console → Settings**: the address players'
   clients use. Season boards show it with each season's port.
5. **Invite people.** **Console → Users & links**: a single-use invite per
   person, or a community link for your group's chat. Make your season runners
   moderators there.
6. **Optionally, vet custom worlds.** **Console → Apworlds**: keep a catalog of
   apworlds you trust, and choose whether other uploads wait for approval.

Bifrost tells you when a new version is out. More:
[Sysadmins](USER_GUIDE.md#sysadmins) in the user guide, including updating,
backups and sign-in through an identity provider.
