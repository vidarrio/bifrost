"""The new settings-page features inside the container image: install an
Archipelago release (needs python3-venv + network in the image), the test
generation runs under bubblewrap there, and a backup is written."""
import os
import re
import subprocess
import sys
import time

import requests

from lib import check, summary, wait_for, tiny_pack

IMAGE = os.environ.get("IMAGE", "bifrost:dev")
TAG = os.environ.get("AP_TAG", "0.6.7-bifrost.2")
PORT = 18193
BASE = f"http://127.0.0.1:{PORT}"


def sh(*a, **kw):
    return subprocess.run(a, capture_output=True, text=True, **kw)


sh("podman", "rm", "-f", "bfc")
sh("podman", "volume", "rm", "bfc-data")
# GITHUB_TOKEN (when set, as in CI) lifts GitHub's anonymous rate limit for
# the release check and install.
token = ["-e", "GITHUB_TOKEN"] if os.environ.get("GITHUB_TOKEN") else []
r = sh("podman", "run", "-d", "--name", "bfc", "--stop-timeout", "30", "--security-opt", "unmask=/proc/*",
       "-e", "BIFROST_INSECURE_COOKIES=1", "-e", "BIFROST_UPDATE_CHECK=off", *token, "-p", f"{PORT}:8080", "-v", "bfc-data:/var/lib/bifrost", IMAGE)
assert r.returncode == 0, r.stderr
try:
    def up():
        try:
            return requests.get(BASE + "/health", timeout=1).ok
        except requests.RequestException:
            return False
    assert wait_for(up, 60), "the container didn't come up"
    logs = lambda: re.sub(r"\x1b\[[0-9;]*m", "", (r := sh("podman", "logs", "bfc")).stdout + r.stderr)
    check("strong isolation in the container", "isolation: strong" in logs())
    r = requests.get(BASE + "/demo/as/sysadmin", allow_redirects=False)
    check("the image isn't a demo build", r.status_code == 404 and "x-bifrost-demo" not in r.headers, (r.status_code, dict(r.headers)))
    tok = re.search(r"/setup\?token=([0-9a-f]+)", logs()).group(1)
    s = requests.Session()
    s.headers["Origin"] = BASE
    pw = "correct horse battery"
    s.post(BASE + "/setup", data=dict(token=tok, username="root", password=pw, confirm=pw))

    # On CI, the container's connections to api.github.com are now and then
    # refused for a while (URLError, Errno 111), while the install right after
    # (from github.com) works: most likely the runner's container networking.
    # Up to three tries; a failed try is a warning on the run.
    for attempt in range(3):
        s.post(BASE + "/admin/settings/ap/check")
        page = s.get(BASE + "/admin/settings").text
        if f'<b class="mono">{TAG}</b>' in page:
            break
        print(f"::warning::container release check, try {attempt + 1} failed:",
              re.findall(r"Couldn't check: [^<]*", page), flush=True)
        if attempt < 2:
            time.sleep(10)
    listed = f'<b class="mono">{TAG}</b>' in page
    errors = re.findall(r"Couldn't check: [^<]*", page)
    if not listed and errors and all("Connection refused" in e or "Errno 111" in e for e in errors):
        # GitHub's API refusing the container's connections (what CI showed):
        # a warning with what it resolves to there, not a failure. Any other
        # failure, a DNS, TLS or timeout error included, still fails.
        try:
            seen = sh("podman", "exec", "bfc", "python3", "-c",
                      "import socket; print(sorted({a[4][0] for a in socket.getaddrinfo('api.github.com', 443)}))",
                      timeout=30)
            resolved = seen.stdout.strip() or seen.stderr.strip()
        except subprocess.TimeoutExpired:
            resolved = "(lookup timed out)"
        print(f"::warning::container release check: GitHub's API refused the connection: {errors[-1]}; "
              f"api.github.com resolves to {resolved}", flush=True)
    else:
        # On failure, say why: the page's error and the container's log lines about it.
        check("release check works from the container", listed,
              (errors, [l for l in logs().splitlines() if "release" in l.lower()][-5:],
               re.findall(r'<b class="mono">[^<]*</b>', page)))
    s.post(BASE + "/admin/settings/ap/install", data={"version": TAG})
    done = wait_for(lambda: (p := s.get(BASE + "/admin/settings").text) and "page refreshes" not in p and p, 1800, 10)
    ok = bool(done) and "passed a test generation" in done
    check("install + sandboxed test generation in the container", ok, re.findall(r'class="banner[^"]*">[^<]*', done or ""))
    check("…loading every core world (requests included)", done and "didn't load" not in done,
          re.findall(r"These worlds didn't load[^<]*", done or ""))
    if not ok:
        print(re.findall(r"<pre[^>]*>(.*?)</pre>", done or "", re.S))

    r = sh("podman", "exec", "bfc", "sh", "-c", f"ls /var/lib/bifrost/ap/{TAG}/ | grep -c '^_speedups.*\\.so$'")
    check("installed release built its speedups (compiler in the image)", r.stdout.strip() == "1", r.stdout + r.stderr)

    sid = re.search(r"/s/([0-9a-z]+)/admin", s.post(BASE + "/admin/seasons", data=dict(name="Packs")).url).group(1)
    s.post(BASE + f"/s/{sid}/admin/signups", data=dict(open="1"))
    s.post(BASE + f"/s/{sid}/signup", files={"yaml": ("y.yaml", b"name: Ann\ngame: ChecksFinder\nChecksFinder: {}\n")})
    s.post(BASE + f"/s/{sid}/admin/generate")
    wait_for(lambda: "Generated seed" in s.get(BASE + f"/s/{sid}/admin").text, 300, 3)
    wait_for(lambda: "Ann" in s.get(BASE + f"/s/{sid}/board").text, 60)
    gid = re.search(r'href="game/([0-9a-z]+)"', s.get(BASE + f"/s/{sid}/board").text).group(1)
    r = s.post(BASE + f"/s/{sid}/game/{gid}/poptracker", files={"pack": ("p.zip", tiny_pack())})
    check("a PopTracker pack passes its worker in the container", "Pack rejected" not in r.text, r.text[:300])
    d = s.get(BASE + f"/s/{sid}/game/{gid}/poptracker/state").json()
    check("…and tracks", d.get("state", {}).get("items", [{}])[0].get("active"), d)

    s.post(BASE + "/admin/settings/backups/now")
    page = wait_for(lambda: (p := s.get(BASE + "/admin/settings").text) and "Backing up" not in p and p, 120)
    check("backup in the container", page and "Backed up to bifrost-" in page)
    r = sh("podman", "exec", "bfc", "sh", "-c", "ls -l /var/lib/bifrost/backups /var/lib/bifrost/ap")
    print(r.stdout)
finally:
    t = time.time()
    sh("podman", "stop", "bfc")
    print(f"stopped in {time.time() - t:.1f}s")
    sh("podman", "rm", "-f", "bfc")
    sh("podman", "volume", "rm", "bfc-data")

sys.exit(summary())
