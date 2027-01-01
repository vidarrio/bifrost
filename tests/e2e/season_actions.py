"""What a moderator can do to a season at each stage: delete it before
generation, cancel a live one back to signups, finish a live one by archiving it
or by deleting it without archiving, delete an archived one (sysadmins only),
and nothing that wipes part of a running season."""
import io
import json
import os
import re
import sys
import zipfile

import requests

from lib import Server, ap_servers, check, first_game, fixture, generate, get, new_season, post, summary, wait_for

YAML = b"name: %s\ngame: ChecksFinder\nChecksFinder: {}\n"
srv = Server("season_actions", port=18185, ap_ports="39208-39210")
srv.start()
try:
    root = srv.setup_sysadmin()
    mod, other, ann, cat, late = (srv.invite_user(root, n) for n in ("mod", "other", "ann", "cat", "late"))
    with srv.db() as db:
        db.execute("UPDATE account SET role = 'moderator' WHERE username IN ('mod', 'other')")
    dirs = lambda s: os.path.join(srv.data, "seasons", s)

    # Before generation.
    sid = new_season(mod, "Draft one")
    check("the season has a directory", os.path.isdir(dirs(sid)))
    page = get(mod, f"/s/{sid}/admin").text
    check("a draft doesn't offer archiving", "admin/archive-season" not in page)
    # Adding a co-moderator suggests who can be: enabled moderators and
    # sysadmins, not the owner, not players.
    def names(page):
        m = re.search(r"<script>bifModSuggest\((\[.*?\])\);</script>", page)
        return json.loads(m.group(1)) if m else None
    # (a disabled moderator isn't offered)
    with srv.db() as db:
        db.execute("INSERT INTO account (username, role, disabled, created_at) VALUES ('gone', 'moderator', 1, 0)")
    page = get(mod, f"/s/{sid}/admin").text
    offered = names(page)
    check("the co-moderator field suggests who can be added", offered is not None and set(offered) == {"other", "root"} and 'id="modmatches"' in page, offered)
    check("…and doesn't need the no-one-yet line", "No one else can be added yet" not in page)
    post(mod, f"/s/{sid}/admin/mods/add", data={"who": "other"})
    offered = names(get(mod, f"/s/{sid}/admin").text)
    check("…and stops suggesting someone once they're added", offered == ["root"], offered)
    with srv.db() as db:
        db.execute("UPDATE account SET role = 'user' WHERE username = 'root'")
    page = get(mod, f"/s/{sid}/admin").text
    check("with no one left to add, the field says why", names(page) == [] and "a sysadmin sets it under users" in page, page[page.find("modnames"):][:600])
    with srv.db() as db:
        db.execute("UPDATE account SET role = 'sysadmin' WHERE username = 'root'")
        db.execute("DELETE FROM account WHERE username = 'gone'")
    with srv.db() as db:
        other_id = db.execute("SELECT id FROM account WHERE username = 'other'").fetchone()[0]
    post(mod, f"/s/{sid}/admin/mods/remove", data={"account_id": str(other_id)})
    for path, text in (("/nosuchpage", "No such page"), (f"/s/{sid}/nosuchpage", "No such page"), ("/admin/users", "Sysadmins only")):
        r = get(mod, path)
        check(f"{path} says so on a page", "<h1>" in r.text and text in r.text, (r.status_code, r.text[:100]))
    r = get(mod, f"/s/{sid}/admin/generate")
    check("a form's address opened as a page says so", r.status_code == 405 and "<h1>" in r.text, (r.status_code, r.text[:100]))
    check("an API path just gets the status", get(mod, "/api/nosuch").status_code == 404 and not get(mod, "/api/nosuch").text)
    check("no partial wipes on offer", all(w not in page for w in ("Full reset", "Clear session save", "Clear generated world", "Clear current players")))
    r = post(mod, f"/s/{sid}/admin/season/delete", data=dict(name="wrong"))
    check("deleting needs the season's name", "type the season" in r.text and get(mod, f"/s/{sid}/admin").status_code == 200, r.text[-200:])
    post(ann, f"/s/{sid}/admin/season/delete", data=dict(name="Draft one"))
    check("a player can't delete it", os.path.isdir(dirs(sid)))
    r = post(other, f"/s/{sid}/admin/season/delete", data=dict(name="Draft one"))
    check("nor a moderator of other seasons", os.path.isdir(dirs(sid)) and "Admins only" in r.text, r.text[-200:])
    r = post(mod, f"/s/{sid}/admin/season/delete", data=dict(name="Draft one"))
    check("its moderator can", get(mod, f"/s/{sid}/admin").status_code == 404 and not os.path.exists(dirs(sid)), r.url)

    # A live season.
    sid = new_season(mod, "Live one")
    post(mod, f"/s/{sid}/admin/signups", data=dict(open="1"))
    post(ann, f"/s/{sid}/signup", files={"yaml": ("y.yaml", YAML % b"Ann")})
    check("the season's signup page links its admin page for its moderator, not a player",
          'href="admin">admin</a>' in get(mod, f"/s/{sid}/signup").text and 'href="admin">admin</a>' not in get(ann, f"/s/{sid}/signup").text)
    sgame = re.search(r'href="signup/game/([0-9a-z]+)">Ann<', get(ann, f"/s/{sid}/signup").text).group(1)
    check("…and so does a game's signup page, though not for the player hosting it",
          'href="admin">admin</a>' in get(mod, f"/s/{sid}/signup/game/{sgame}").text
          and 'href="admin">admin</a>' not in get(ann, f"/s/{sid}/signup/game/{sgame}").text)
    game = re.search(r'href="signup/game/([0-9a-z]+)">Ann<', get(ann, f"/s/{sid}/signup").text).group(1)
    url = f"/s/{sid}/signup/game/{game}"
    post(ann, f"{url}/notes", data=dict(notes="Kept notes"))
    post(ann, f"{url}/invite")
    token = re.search(r"/seat/([0-9a-f]+)", get(ann, url).text).group(1)
    post(cat, f"/s/{sid}/seat/{token}", data=dict(name="Cat"))
    # Withdrawing a signup is on its game page, not on the season's cards.
    cards = get(mod, f"/s/{sid}/signup").text
    check("the season's cards don't offer removing a signup", 'action="signup/delete"' not in cards and ">Remove<" not in cards)
    withdraw = lambda who: get(who, url).text
    page = withdraw(ann)
    check("its host can withdraw it from its page, after confirming",
          'action="signup/delete" onsubmit="return confirm(\'Withdraw this signup?' in page and f'name="id" value="{game}"' in page and ">Withdraw this signup<" in page)
    check("…the season's moderator can remove it there", ">Remove this signup<" in withdraw(mod))
    shown = {w: withdraw(c) for w, c in (("cat", cat), ("other", other))}
    check("…but not a partner, nor a moderator of another season, who still see the page",
          all("Kept notes" in p and 'action="signup/delete"' not in p for p in shown.values()), {w: p[-300:] for w, p in shown.items()})
    post(cat, f"/s/{sid}/signup", files={"yaml": ("c.yaml", YAML % b"Cat2")})
    gone = re.search(r'href="signup/game/([0-9a-z]+)">Cat2<', get(cat, f"/s/{sid}/signup").text).group(1)
    r = post(cat, f"/s/{sid}/signup/delete", data=dict(id=gone))
    check("withdrawing goes back to the season, without the game",
          r.url.endswith(f"/s/{sid}/signup") and ">Cat2<" not in r.text, r.url)
    apworld = os.path.join(srv.data, "seasons", sid, "worlds", "x.apworld")
    generate(mod, sid)
    check("the board comes up", wait_for(lambda: first_game(mod, sid) == game, 60, 2))
    # The season's pages link its admin page for those who run it, not players.
    link = 'href="admin">admin</a>'
    pages = {"board": f"/s/{sid}/board", "log": f"/s/{sid}/log", "slots": f"/s/{sid}/claim", "game": f"/s/{sid}/game/{game}"}
    wait_for(lambda: "isn't up yet" not in get(mod, pages["game"]).text, 60, 2)
    check("its pages link the admin page for its moderator",
          all(link in get(mod, p).text for p in pages.values()), [n for n, p in pages.items() if link not in get(mod, p).text])
    check("…but not for a player", all(link not in get(ann, p).text for p in pages.values()),
          [n for n, p in pages.items() if link in get(ann, p).text])
    live_url = f"/s/{sid}/game/{game}"
    a = get(mod, f"/s/{sid}/admin").text
    check("a live season's overview offers no signups to open", "Open signups" not in a and "Regenerating re-rolls" in a)
    check("a signup's page points to the live game's", f'href="game/{game}"' in get(ann, f"/s/{sid}/signup/game/{game}").text)
    check("…and no longer offers withdrawing it", all('action="signup/delete"' not in withdraw(w) for w in (ann, mod)))
    check("the home page lists a player's own games", f'href="/s/{sid}/game/{game}"' in get(ann, "/").text)
    wait_for(lambda: "Create an invite link" in get(ann, live_url).text, 60, 2)
    post(ann, f"{live_url}/invite")
    token = re.search(r"/seat/([0-9a-f]+)", get(ann, live_url).text).group(1)
    post(late, f"/s/{sid}/seat/{token}", data=dict(name="Late"))
    check("someone joined mid-season", "Late" in get(mod, f"/s/{sid}/claim").text)

    with srv.db() as db:
        db.execute("INSERT INTO world_request (season_id, file, sha256, uploaded_by, uploaded_at) VALUES (?, 'y.apworld', 'x', 'ann', 0)", (sid,))
    r = post(mod, f"/s/{sid}/admin/worlds/approve", data=dict(name="y.apworld"))
    check("approving one is locked too", "locked" in r.text and not os.path.exists(apworld.replace("x.apworld", "y.apworld")), r.text[-200:])
    with srv.db() as db:
        db.execute("DELETE FROM world_request WHERE season_id = ?", (sid,))
    open(apworld, "wb").close()
    r = post(mod, f"/s/{sid}/admin/delete-apworld", data=dict(name="x.apworld"))
    check("apworlds are locked once live", os.path.exists(apworld) and "locked" in r.text, r.text[-200:])
    r = post(mod, f"/s/{sid}/admin/clear", data=dict(what="apworlds"))
    check("…all of them", os.path.exists(apworld) and "locked" in r.text, r.text[-200:])
    os.remove(apworld)
    for what in ("players", "save", "world", "reset"):
        post(mod, f"/s/{sid}/admin/clear", data=dict(what=what))
    check("the old wipes do nothing", "Ann" in get(mod, f"/s/{sid}/claim").text and "Generated seed" in get(mod, f"/s/{sid}/admin").text)
    r = post(mod, f"/s/{sid}/admin/season/delete", data=dict(name="wrong"))
    check("deleting a live season needs its name", "type the season" in r.text and first_game(mod, sid) == game and os.path.isdir(dirs(sid)), r.text[-200:])
    check("its Archive tab offers both ways to finish it",
          all(x in get(mod, f"/s/{sid}/admin").text for x in ("admin/archive-season", "Or finish without archiving", ">Delete without archiving<")))
    r = post(mod, f"/s/{sid}/admin/cancel", data=dict(name="wrong"))
    check("cancelling needs the season's name", "type the season" in r.text and first_game(mod, sid) == game, r.text[-200:])
    post(ann, f"/s/{sid}/admin/cancel", data=dict(name="Live one"))
    check("a player can't cancel", first_game(mod, sid) == game)
    r = post(other, f"/s/{sid}/admin/cancel", data=dict(name="Live one"))
    check("nor a moderator of other seasons", first_game(mod, sid) == game and "Admins only" in r.text, r.text[-200:])
    r = post(other, f"/s/{sid}/admin/season/delete", data=dict(name="wrong"))
    check("who isn't told its stage either", "Admins only" in r.text and "live" not in r.text.lower().split("<main>")[-1], r.text[-200:])
    # Hanging up mid-request doesn't leave it half done.
    try:
        mod.post(mod.base + f"/s/{sid}/admin/cancel", data=dict(name="Live one"), timeout=0.05)
    except requests.RequestException:
        pass
    check("cancelling finishes even if the client hangs up", wait_for(lambda: "Cancelled" in get(mod, f"/s/{sid}/admin").text, 60, 1))
    page = get(ann, f"/s/{sid}/signup").text
    check("cancelling reopens signups", 'id="addgame"' in page, page[-300:])
    game_page = get(ann, url).text
    check("…keeping the signup and its notes", "Kept notes" in game_page)
    check("…and partners from before generation", "Cat" in game_page)
    check("…but not who joined mid-season", "Late" not in game_page)
    check("…the slots are gone", first_game(mod, sid) is None)
    output = os.path.join(dirs(sid), "output")
    check("…and the seed", not [n for n in os.listdir(output) if n.endswith(".zip")], os.listdir(output))
    with srv.db() as db:
        row = db.execute("SELECT state, seed, ap_port FROM season WHERE id = ?", (sid,)).fetchone()
    check("…and its claim on a port", row == ("signup", None, None), row)
    logs = os.path.join(dirs(sid), "logs")
    check("…and its logs", not os.path.isdir(logs) or not os.listdir(logs), os.listdir(logs) if os.path.isdir(logs) else None)
    check("the server has stopped", wait_for(lambda: not ap_servers(srv), 30, 1), ap_servers(srv))

    # It can go round again, then be archived.
    generate(mod, sid)
    check("it generates again, as the same game", wait_for(lambda: first_game(mod, sid) == game, 60, 2))
    check("the partner still has their seat", "Cat" in get(mod, f"/s/{sid}/claim").text)
    archived = wait_for(lambda: "isn't connected" not in post(mod, f"/s/{sid}/admin/archive-season", data=dict(name="Live one")).text, 60, 3)
    check("it archives", archived and "summary" in get(mod, "/admin/seasons").text)

    # Archived.
    page = get(mod, f"/s/{sid}/admin").text
    check("its moderator isn't offered deleting it", "Delete this season" not in page)
    post(mod, f"/s/{sid}/admin/season/delete", data=dict(name="Live one"))
    check("…and can't", os.path.isdir(dirs(sid)))
    check("a sysadmin is", "Delete this season" in get(root, f"/s/{sid}/admin").text)
    check("…from its admin page, linked from the Seasons console", f'href="/s/{sid}/admin">admin</a>' in get(root, "/admin/seasons").text)
    check("…which links it for its moderator too", f'href="/s/{sid}/admin">admin</a>' in get(mod, "/admin/seasons").text)
    check("…as does its summary, for those who run it, but not for a player",
          f'href="/s/{sid}/admin">admin</a>' in get(mod, f"/s/{sid}/season").text
          and f'/s/{sid}/admin"' not in get(ann, f"/s/{sid}/season").text)
    with srv.db() as db:
        seed = db.execute("SELECT seed FROM season WHERE id = ?", (sid,)).fetchone()[0]
    bundle = os.path.join(srv.data, "archives", f"{seed}.tar.gz")
    check("it has a bundle", os.path.isfile(bundle), bundle)
    check("…which its admin page links, to download before deleting", 'href="admin/bundle">download its bundle</a>' in get(root, f"/s/{sid}/admin").text)
    post(root, f"/s/{sid}/admin/season/delete", data=dict(name="Live one"))
    check("a sysadmin deletes it", get(root, f"/s/{sid}/season").status_code == 404 and not os.path.exists(dirs(sid)))
    check("…and its bundle", not os.path.exists(bundle))
    check("…and it's gone from the home page", "Live one" not in get(root, "/").text)

    # Finishing without archiving: a test season goes in one step, server and all.
    tid = new_season(mod, "Test run")
    post(mod, f"/s/{tid}/admin/signups", data=dict(open="1"))
    post(ann, f"/s/{tid}/signup", files={"yaml": ("t.yaml", YAML % b"Tess")})
    generate(mod, tid)
    check("a test season goes live", wait_for(lambda: first_game(mod, tid) is not None, 60, 2))
    with srv.db() as db:
        port = db.execute("SELECT ap_port FROM season WHERE id = ?", (tid,)).fetchone()[0]
    post(ann, f"/s/{tid}/admin/season/delete", data=dict(name="Test run"))
    check("a player can't delete it", first_game(mod, tid) is not None)
    r = post(mod, f"/s/{tid}/admin/season/delete", data=dict(name="Test run"))
    check("its moderator deletes it without archiving", r.url.endswith("/admin/seasons") and get(mod, f"/s/{tid}/board").status_code == 404, (r.url, r.status_code))
    check("…its files go", not os.path.exists(dirs(tid)))
    check("…its server stops", wait_for(lambda: not ap_servers(srv), 30, 1), ap_servers(srv))
    check("…its port is free again", wait_for(lambda: not __import__("socket").socket().connect_ex(("127.0.0.1", port)) == 0, 10, 1), port)
    home = get(mod, "/").text
    check("…and it's not under past seasons, nor anywhere on the home page", "Test run" not in home and "Test run" not in get(mod, "/past").text)

    # A YAML that passes its check but breaks generation (a world's own code
    # refusing it), as incompatible Don't Starve configs did: moderators see
    # the whole log, and can test-generate, leaving players out, to find it.
    def boom_world():
        src = zipfile.ZipFile(io.BytesIO(fixture("foo.apworld")))
        out = io.BytesIO()
        with zipfile.ZipFile(out, "w") as z:
            for item in src.infolist():
                data = src.read(item.filename)
                name = "boom/" + item.filename.removeprefix("foo/")
                if name == "boom/archipelago.json":
                    m = json.loads(data)
                    m.update(game="Boom Finder", world_version="1.0.0")
                    data = json.dumps(m).encode()
                if name.endswith(".py"):
                    # The game's name is the code's, not just the manifest's.
                    data = data.replace(b"Foo Finder", b"Boom Finder")
                if name == "boom/__init__.py":
                    data = data.decode().replace(
                        "    def create_regions(self):",
                        "    def generate_early(self):\n"
                        "        if self.player_name.startswith('Boom'):\n"
                        "            raise Exception('Boom: this world refuses ' + self.player_name)\n\n"
                        "    def create_regions(self):", 1).encode()
                z.writestr(name, data)
        return out.getvalue()
    sid = new_season(mod, "Boomtown")
    post(mod, f"/s/{sid}/admin/signups", data=dict(open="1"))
    j = post(ann, f"/s/{sid}/signup/apworld", files={"apworld": ("boom.apworld", boom_world())}).json()
    post(mod, f"/s/{sid}/admin/worlds/approve", data={"name": "boom.apworld"})
    post(ann, f"/s/{sid}/signup", files={"yaml": ("b.yaml", b"name: BoomAnn\ngame: Boom Finder\nBoom Finder: {}\n")},
         data={"is_custom": "1"})
    post(cat, f"/s/{sid}/signup", files={"yaml": ("c.yaml", YAML % b"Cat")})
    with srv.db() as db:
        subs = dict(db.execute("SELECT slot_name, id FROM submission WHERE season_id = ?", (sid,)).fetchall())
        held = db.execute("SELECT COUNT(*) FROM submission WHERE season_id = ? AND held_for IS NOT NULL", (sid,)).fetchone()[0]
    check("both signups are in, and pass their checks", set(subs) == {"BoomAnn", "Cat"} and held == 0, (subs, held))
    admin = lambda: get(mod, f"/s/{sid}/admin").text
    done = lambda: wait_for(lambda: (t := admin()) and "⏳" not in t and t, 300, 3)
    seeds = lambda: [n for n in os.listdir(os.path.join(dirs(sid), "output")) if n.startswith("AP_")] if os.path.isdir(os.path.join(dirs(sid), "output")) else []
    page = admin()
    check("a moderator is offered a test generation, with each signup to leave out",
          "admin/test-generate" in page and f'name="exclude" value="{subs["BoomAnn"]}"' in page)
    post(mod, f"/s/{sid}/admin/test-generate")
    page = done() or ""
    banners = re.findall(r'class="banner[^"]*">([^<]*)', page)
    check("a test with everyone fails, in red, saying only that",
          '<div class="banner bad">Test generation failed. The log below says why.</div>' in page
          and not any("Boom: this world" in t for t in banners), banners)
    log = re.search(r'<pre id="genlog"[^>]*>(.*?)</pre>', page, re.S)
    check("…its whole log is in a box, naming the culprit", log and "Boom: this world refuses BoomAnn" in log.group(1), (log.group(1)[-400:] if log else page[-600:]))
    check("…with copy and download buttons", 'id="genlogcopy"' in page and 'href="admin/generation-log"' in page)
    with srv.db() as db:
        state = db.execute("SELECT state FROM season WHERE id = ?", (sid,)).fetchone()[0]
    check("…and the season stays in signups", state == "signup", state)
    post(mod, f"/s/{sid}/admin/test-generate", data={"exclude": subs["BoomAnn"]})
    page = done() or ""
    check("leaving the culprit out, the test passes", "Test generation passed with 1 signup, leaving out BoomAnn" in page,
          re.findall(r'class="banner[^"]*">[^<]*', page))
    check("…throwing its seed away", seeds() == [], seeds())
    check("…and its log says who was left out", "left out: BoomAnn" in page)
    r = mod.get(srv.base + f"/s/{sid}/admin/generation-log")
    check("the log downloads as a file", r.status_code == 200 and "attachment" in r.headers.get("content-disposition", "") and len(r.content) > 0,
          (r.status_code, r.headers.get("content-disposition")))
    before = os.path.getmtime(os.path.join(dirs(sid), "generation.json"))
    r = post(ann, f"/s/{sid}/admin/test-generate")
    check("a player can't run a test", os.path.getmtime(os.path.join(dirs(sid), "generation.json")) == before and "⏳" not in admin(), r.url)
    r = ann.get(srv.base + f"/s/{sid}/admin/generation-log")
    check("…nor download the log", "attachment" not in r.headers.get("content-disposition", ""), r.headers.get("content-disposition"))
    # A run that stops before generation itself shows its own reason, not
    # the last run's log.
    with srv.db() as db:
        db.execute("UPDATE submission SET held_for = 'boom.apworld', held_err = 'held for the test' WHERE season_id = ? AND slot_name = 'Cat'", (sid,))
    post(mod, f"/s/{sid}/admin/generate")
    page = done() or ""
    log = re.search(r'<pre id="genlog"[^>]*>(.*?)</pre>', page, re.S)
    check("a run that stops before generating shows its own reason as the log",
          log and log.group(1).startswith("Generation didn't run:") and "held" in log.group(1) and "Boom: this world" not in log.group(1), (log.group(1)[:300] if log else page[-400:]))
    with srv.db() as db:
        db.execute("UPDATE submission SET held_for = NULL, held_err = NULL WHERE season_id = ? AND slot_name = 'Cat'", (sid,))
    post(mod, f"/s/{sid}/admin/generate")
    page = done() or ""
    log = re.search(r'<pre id="genlog"[^>]*>(.*?)</pre>', page, re.S)
    check("a real generation that fails shows its log too, and only there",
          '<div class="banner bad">Generation failed. The log below says why.</div>' in page and log and "Boom: this world refuses BoomAnn" in log.group(1),
          re.findall(r'class="banner[^"]*">[^<]*', page))

finally:
    srv.stop()

sys.exit(summary())
