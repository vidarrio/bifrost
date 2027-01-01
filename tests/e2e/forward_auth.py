"""Behind a forward-auth proxy: who a season's pages believe. No real proxy; the
requests carry what one would pass on."""
import sys

import requests

from lib import Server, check, summary

ENV = {
    "BIFROST_TRUSTED_PROXIES": "127.0.0.1/32",
    "BIFROST_FWD_ROLE_GROUPS": "sysadmin=adm,user=players",
}
SECRET, OPEN, HIDDEN = "abcdefghjkmnpqrs", "bcdefghjkmnpqrst", "cdefghjkmnpqrstv"
ADMIN = {"x-auth-request-user": "alice", "x-auth-request-groups": "adm"}


def server(tag_env, fresh=False):
    return Server("fwdauth", port=18194, ap_ports="39202-39204", fresh=fresh, extra_env={**ENV, **tag_env})


def status(srv, path, headers=None):
    return requests.get(srv.base + path, headers=headers or {}, allow_redirects=False, timeout=10).status_code


srv = server({}, fresh=True).start()
try:
    srv.stop()
    r = srv.cli("auth", "mode", "forward-auth")
    check("switches to forward auth", r.returncode == 0, r.stderr)
    with srv.db() as db:
        # Secret archived after Open, so it comes first on Past seasons.
        db.execute("INSERT INTO season (id, name, state, created_at, archived_at, private_live) VALUES (?, 'Secret', 'archived', 0, 200, 1)", (SECRET,))
        db.execute("INSERT INTO season (id, name, state, created_at, archived_at, private_live, summary) VALUES (?, 'Open', 'archived', 0, 100, 0, NULL)", (OPEN,))

    srv = server({}).start()
    check("without season_pages, headers on a season page are ignored", status(srv, f"/s/{SECRET}/board", ADMIN) == 401)
    check("…on the log", status(srv, f"/s/{SECRET}/log", ADMIN) == 401)
    check("…and on the summary", status(srv, f"/s/{SECRET}/season", ADMIN) == 401)
    with srv.db() as db:
        alice = db.execute("SELECT COUNT(*) FROM account WHERE username = 'alice'").fetchone()[0]
    check("…so nobody can be provisioned there", alice == 0)
    check("an open season's page needs no identity", status(srv, f"/s/{OPEN}/log") == 200)
    for bare in (f"/s/{SECRET}", f"/s/{SECRET}/"):
        r = requests.get(srv.base + bare, headers=ADMIN, allow_redirects=False, timeout=10)
        check(f"{bare} only redirects, whoever's asking", r.status_code == 303 and r.headers["location"].endswith("/board"), r.status_code)
    check("the home page doesn't believe headers", "Secret" not in requests.get(srv.base + "/", headers=ADMIN, timeout=10).text)

    # The home page loads the seasons you're in from /api/home, where the
    # proxy has signed you in, private ones too.
    CAROL = {"x-auth-request-user": "carol", "x-auth-request-groups": "players"}
    DAVE = {"x-auth-request-user": "dave", "x-auth-request-groups": "players"}
    for who in (CAROL, DAVE):
        requests.get(srv.base + "/api/me", headers=who, timeout=10)
    with srv.db() as db:
        carol = db.execute("SELECT id FROM account WHERE username = 'carol'").fetchone()[0]
        db.execute("INSERT INTO season (id, name, state, created_at, private_live) VALUES (?, 'Hidden', 'live', 0, 1)", (HIDDEN,))
        db.execute("INSERT INTO submission (id, season_id, account_id, slot_name, game, yaml_file, created_at) VALUES "
                   "('dfghjkmnpqrstvwx', ?, ?, 'Caz', 'ChecksFinder', 'x.yaml', 0)", (HIDDEN, carol))
    home = requests.get(srv.base + "/", headers=CAROL, timeout=10).text
    check("the home page lists no private season, and asks /api/home for them",
          "Hidden" not in home and "<script>bifHomeSeasons()</script>" in home and 'id="homeseasons"' in home and 'id="homepastlink"' in home)
    api = lambda who=None: requests.get(srv.base + "/api/home", headers=who or {}, allow_redirects=False, timeout=10)
    r = api(CAROL)
    check("/api/home lists a private season to its player", r.status_code == 200 and f'/s/{HIDDEN}/board' in r.json()["seasons"], r.text[:400])
    check("…but not to someone outside it", "Hidden" not in api(DAVE).json()["seasons"])
    check("…nor without a sign-in", api().status_code == 401, api().status_code)
    j = api(ADMIN).json()
    check("…and a sysadmin's past seasons include a private one, newest archived first",
          "Secret" in j["past"] and "Open" in j["past"] and j["past"].index("Secret") < j["past"].index("Open"), j["past"][:400])
    check("an instance page has one address: /s/<id>/past isn't one", status(srv, f"/s/{OPEN}/past") == 404)
    # In a browser behind the proxy (every request carries its headers), the
    # page swaps the cards in.
    import web
    with web.browser() as b:
        ctx = b.new_context(extra_http_headers=CAROL)
        pg = ctx.new_page()
        pg.goto(srv.base + "/")
        card = pg.locator("#homeseasons a", has_text="Hidden")
        try:
            card.first.wait_for(timeout=10000)
        except web.TimeoutError:
            pass
        check("in the browser, the home page shows the private season the player is in",
              card.count() >= 1 and ("You play" in (t := pg.locator("#homeseasons").inner_text()) or "You're in" in t), pg.locator("#homeseasons").inner_html()[:400])
        ctx.close()
        # Signed out (no headers): /api/home is refused, and the page keeps
        # what it had.
        ctx = b.new_context()
        pg = ctx.new_page()
        with pg.expect_response(lambda r: r.url.endswith("/api/home")) as resp:
            pg.goto(srv.base + "/")
        pg.wait_for_timeout(300)
        check("signed out, the request is refused and the page keeps only open seasons",
              resp.value.status == 401 and "Hidden" not in pg.locator("#homeseasons").inner_text(), resp.value.status)
        ctx.close()
        # The Past seasons page sees no identity either: it lists the open
        # archived season, then loads the private one from /api/home.
        past = requests.get(srv.base + "/past", headers=ADMIN, timeout=10).text
        check("the Past seasons page lists only open seasons itself", "Open" in past and "Secret" not in past, past[-600:])
        ctx = b.new_context(extra_http_headers=ADMIN)
        pg = ctx.new_page()
        pg.goto(srv.base + "/past")
        secret = pg.locator("#pastgrid a", has_text="Secret")
        try:
            secret.first.wait_for(timeout=10000)
        except web.TimeoutError:
            pass
        check("…and in the browser, a sysadmin's private one appears too",
              secret.count() == 1 and pg.locator("#pastgrid a", has_text="Open").count() == 1, pg.locator("#pastgrid").inner_html()[:400])
        ctx.close()
        # With only a private archived season, the home page hides its Past
        # seasons link, and the script shows it for someone who can see it.
        with srv.db() as db:
            db.execute("UPDATE season SET private_live = 1 WHERE id = ?", (OPEN,))
        home = requests.get(srv.base + "/", timeout=10).text
        check("with only private past seasons, the home page hides the link", 'id="homepastlink" href="/past" hidden>' in home)
        ctx = b.new_context(extra_http_headers=ADMIN)
        pg = ctx.new_page()
        pg.goto(srv.base + "/")
        link = pg.locator("#homepastlink")
        try:
            link.wait_for(state="visible", timeout=10000)
        except web.TimeoutError:
            pass
        check("…and shows it to a sysadmin, from /api/home", link.is_visible())
        ctx.close()
        ctx = b.new_context()
        pg = ctx.new_page()
        with pg.expect_response(lambda r: r.url.endswith("/api/home")):
            pg.goto(srv.base + "/")
        pg.wait_for_timeout(300)
        check("…but not signed out", not pg.locator("#homepastlink").is_visible())
        ctx.close()
        with srv.db() as db:
            db.execute("UPDATE season SET private_live = 0 WHERE id = ?", (OPEN,))
    srv.stop()

    srv = server({"BIFROST_FWD_SEASON_PAGES": "1"}).start()
    check("with season_pages, a member of the proxy's admins gets in", status(srv, f"/s/{SECRET}/log", ADMIN) == 200)
    check("…a player who isn't in the season doesn't",
          status(srv, f"/s/{SECRET}/log", {"x-auth-request-user": "bob", "x-auth-request-groups": "players"}) == 404)
    check("…and with no identity it's a sign-in", status(srv, f"/s/{SECRET}/log") == 401)
    check("the login path isn't a season page", status(srv, "/login") != 401)
finally:
    srv.stop()

sys.exit(summary())
