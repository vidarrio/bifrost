"""The header's "home" pill comes from the instance settings (no built-in
operator link): absent by default, present on every page once set, labelled
HOME unless the sysadmin names it. The home page shows the site address (not the
AP connect host) next to its title."""
import re
import sys

from lib import Server, check, get, post, summary

srv = Server("homepill", port=18191, ap_ports="39169-39171",
             extra_env={"BIFROST_PUBLIC_URL": "https://pub.example.org/bifrost/"})
srv.start()
try:
    root = srv.setup_sysadmin()
    page = get(root, "/admin/seasons").text
    check("no hard-coded home link in the page header", "vidarr" not in page and 'id="homeslot"' in page)
    check("no home link by default", get(root, "/api/me").json().get("home") == "")
    post(root, "/admin/settings", data=dict(domain="", home_url="https://home.example.org/", discords=""))
    check("/api/me carries the configured home link", get(root, "/api/me").json().get("home") == "https://home.example.org/")
    check("landing shows it too", 'href="https://home.example.org/"' in get(root, "/").text)
    check("…labelled HOME by default, with no arrow", '>HOME</a>' in get(root, "/").text and "↗" not in get(root, "/").text)
    check("/api/me carries the default label", get(root, "/api/me").json().get("home_label") == "HOME")
    post(root, "/admin/settings", data=dict(domain="", home_url="https://home.example.org/", home_label=" Our <site> ", discords=""))
    check("the label is its own setting", get(root, "/api/me").json().get("home_label") == "Our <site>")
    # Raw, not through get(), which decodes entities.
    check("…shown escaped on the landing page", 'class="pill home" href="https://home.example.org/">Our &lt;site&gt;</a>' in root.get(srv.base + "/").text)
    r = post(root, "/admin/settings", data=dict(domain="", home_url="https://home.example.org/", home_label="x" * 17, discords=""))
    check("a label over 16 characters is refused", "at most 16 characters" in r.text and get(root, "/api/me").json().get("home_label") == "Our <site>")
    # The home page shows Bifrost's own address, not the AP connect host.
    post(root, "/admin/settings", data=dict(domain="ap.example.org", site_address="https://bifrost.example.org/", home_url="", discords=""))
    page = root.get(srv.base + "/").text
    check("the home page shows the site address", "bifrost.example.org · archipelago" in page and "ap.example.org" not in page)
    check("…saved without its scheme", 'name="site_address" value="bifrost.example.org"' in get(root, "/admin/settings").text)
    check("with built-in sign-in the home page knows who you are, so it doesn't ask /api/home", "<script>bifHomeSeasons()</script>" not in page)
    check("the home page's footer links the source on GitHub, labelled for screen readers",
          re.search(r'<footer>.*<a class="src" href="https://github\.com/vidarrio/bifrost" title="Bifrost on GitHub" aria-label="Bifrost on GitHub" target="_blank" rel="noopener"><svg', page, re.S))
    post(root, "/admin/settings", data=dict(domain="ap.example.org", site_address="", home_url="", discords=""))
    check("no site address: the host of server.public_url instead", '<span class="tag">pub.example.org/bifrost · archipelago</span>' in root.get(srv.base + "/").text)
    r = post(root, "/admin/settings", data=dict(domain="", site_address="not an address", home_url="", discords=""))
    check("a bad site address is refused", "The site address should be" in r.text)
    check("…and shown again as typed", 'name="site_address" value="not an address"' in r.text)
    post(root, "/admin/settings", data=dict(domain="", home_url="https://home.example.org/", home_label="Our <site>", discords=""))
    r = get(srv.session(), "/api/me")
    check("anonymous header gets it as well", r.status_code == 401 and r.json().get("home") == "https://home.example.org/" and r.json().get("home_label") == "Our <site>", (r.status_code, r.text[:200]))
finally:
    srv.stop()

sys.exit(summary())
