//! All of Bifrost's HTML. Shared helpers and the page shell live here; each
//! area of the site has its own submodule, re-exported so callers use
//! `render::…` throughout.

use crate::clock::now as now_secs;
use axum::response::Html;

use crate::ap::BoardSnapshot;
use crate::db::{SlotRow, SubmissionRow};
use crate::id::Id;

mod account;
mod admin;
mod board;
mod console;
mod game;
mod games;
mod landing;
mod load;
mod log;
mod mine;
mod season;
mod signup;

pub use account::*;
pub use admin::*;
pub use board::*;
pub use console::*;
pub use game::*;
pub use games::*;
pub use landing::*;
pub use load::*;
pub use log::*;
pub use mine::*;
pub use season::*;
pub use signup::*;

/// Make JSON safe to embed in a `<script>` element: `<`, `>` and `&` (which
/// only occur inside JSON strings) become `\u` escapes, so no data, such as an
/// item name from an uploaded world, can end the element or open a comment.
pub(crate) fn script_json(json: &str) -> String {
    json.replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// A row's description as parts ("a · b · c", each already HTML) that wrap
/// only between parts, with no "·" at the start of a line. Each part keeps
/// its "·" in its own left margin, and the list sits one margin to the left
/// inside a box that clips it, so a line's first "·" falls outside while the
/// part's text (wrapped lines too) starts at the box's edge. The "·" is real
/// text (copying a row keeps it) but hidden from screen readers. `muted`
/// parts come after the `plain` ones, in the statline's grey.
pub(crate) fn dots(plain: &[String], muted: &[String]) -> String {
    const SEP: &str = "<span class=\"d\" aria-hidden=\"true\">\u{a0}·\u{a0}</span>";
    let mut out = String::from(r#"<span class="dots"><span>"#);
    let parts = plain
        .iter()
        .map(|p| (p, "p"))
        .chain(muted.iter().map(|p| (p, "p m")));
    // The first part always starts a line, so its "·" would only be clipped
    // (and copied): it has none.
    for (n, (p, class)) in parts.filter(|(p, _)| !p.is_empty()).enumerate() {
        let sep = if n == 0 { "" } else { SEP };
        out.push_str(&format!(r#"<span class="{class}">{sep}{p}</span>"#));
    }
    out.push_str("</span></span>");
    out
}

/// A game's players as its title, the host's slot and then each co-op
/// partner's seat: "Ann & Bob & Cat". `seat_names` is the ", "-joined list a
/// signup carries (a seat name can't hold a comma). Not escaped.
pub(crate) fn players_title(slot: &str, seat_names: &str) -> String {
    std::iter::once(slot)
        .chain(seat_names.split(", ").filter(|n| !n.is_empty()))
        .collect::<Vec<_>>()
        .join(" & ")
}

/// A season page's link to the season's admin page, for those who run it,
/// after the page's crumb (relative: season pages are based at `/s/<id>/`).
pub(crate) fn admin_crumb(admin: bool) -> &'static str {
    if admin {
        r#" · <a href="admin">admin</a>"#
    } else {
        ""
    }
}

/// HTML-escape text for an element or a quoted attribute value.
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// A JavaScript string literal for an inline handler attribute (`onclick`):
/// JSON-quoted, then HTML-escaped — the browser decodes the attribute back
/// to the literal, so a quote in `s` can't end the string.
fn js_attr(s: &str) -> String {
    esc(&serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()))
}

/// Percent-encode a value for use in a query string (AP output filenames are
/// usually already filename-safe, but slot names can carry spaces/punctuation).
fn urlq(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// Human-readable byte size for the admin file list.
fn human_size(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.0} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
    }
}

/// The logo: six islands joined by three bridges through a shared middle.
/// Served at `/favicon.svg`, and shown beside the name in every header.
pub const FAVICON: &str = include_str!("../../static/logo.svg");

fn status_label(status: i64) -> (&'static str, &'static str) {
    match status {
        30 => ("goal", "goaled"),
        20 => ("playing", "playing"),
        10 => ("ready", "ready"),
        5 => ("conn", "connected"),
        _ => ("idle", "—"),
    }
}

/// Status shown on a slot card. `/release` (and a natural 100%) checks every
/// location in a world, so a non-goaled slot with all locations checked reads as
/// "released" (done/out) rather than its stale connection status — mirroring how
/// a goaled slot reads "goaled".
/// What the client reports comes first; a client that's only connected counts
/// as playing when its slot checked a location within `PLAYING_WINDOW` (many
/// clients never report "playing").
pub fn card_status(live: &crate::ap::ApLive) -> (&'static str, &'static str) {
    card_status_at(live, crate::clock::now())
}

/// How recently a connected slot must have checked a location to read as
/// playing.
pub const PLAYING_WINDOW: i64 = 15 * 60;

fn card_status_at(live: &crate::ap::ApLive, now: i64) -> (&'static str, &'static str) {
    if live.status != 30 && live.world_size > 0 && live.sent >= live.world_size as u64 {
        ("released", "released")
    } else if live.status == 5 && live.last_check.is_some_and(|t| now - t <= PLAYING_WINDOW) {
        status_label(20)
    } else {
        status_label(live.status)
    }
}

/// A card's "last check" note, kept current by the page's `.ago` ticker.
pub fn last_check_note(live: &crate::ap::ApLive) -> String {
    live.last_check
        .map(|t| format!(r#" · last check <span class="ago" data-ts="{t}"></span>"#))
        .unwrap_or_default()
}

/// The demo build's bar (`src/demo_bar.js`), run with the header script.
#[cfg(feature = "demo")]
macro_rules! demo_js {
    () => {
        include_str!("../demo_bar.js")
    };
}
#[cfg(not(feature = "demo"))]
macro_rules! demo_js {
    () => {
        ""
    };
}

/// The colour and font tokens, shared by every page (`HEAD`) and the landing
/// page (`static/index.html`'s `/*THEMECSS*/`), so the two can't drift. `--logo`
/// is the logo's colour (`static/logo.svg`), and `--brand` the gradient the
/// home page's title and the board's progress bars fade through.
macro_rules! theme_css {
    () => {
        r#":root{--bg:#0d1117;--panel:#161c26;--bd:#2a3542;--fg:#e6e9ef;--muted:#98a3b6;
--accent:#5aa9e6;--accent2:#c58af9;--logo:#7b8cff;--ok:#28a56d;--bad:#e24d5f;--warn:#d98324;
--brand:linear-gradient(90deg,var(--accent),var(--logo),var(--accent2));
--font:"IBM Plex Sans",system-ui,-apple-system,"Segoe UI",sans-serif;
--mono:"IBM Plex Mono",ui-monospace,SFMono-Regular,Menlo,monospace;color-scheme:dark;accent-color:var(--accent)}"#
    };
}

/// The theme tokens (see [`theme_css`]).
pub const THEME_CSS: &str = theme_css!();

/// The header's identity script, shared by every page (`HEAD`) and the landing
/// page (`static/index.html`'s `<!--IDENTITYJS-->`), so the two can't drift.
macro_rules! identity_js {
    () => {
        concat!(r#"// Fill the header from a cached identity synchronously (before paint) so it
// doesn't flicker empty→filled on reload, then confirm/update from /api/me.
// Signing in or out changes who the cached identity belongs to: drop it, so
// the next page doesn't paint the old one (a signed-out name on a shared
// browser) before /api/me answers. The flag keeps this page's own /api/me, if
// it's still on its way, from caching the old identity again.
var bifForgot=false;
function bifForgetMe(){bifForgot=true;try{localStorage.removeItem('bifme')}catch(e){}}
// Every form that signs someone in or out: sign-in, first-run setup, an
// invite, a password reset, sign-out.
document.addEventListener('submit',function(e){var a=e.target.getAttribute('action')||'';if(/^\/(login|logout|setup)$|^\/(invite|reset)\//.test(a))bifForgetMe()});
// The mailbox: a button that glows while there's anything unread, opening a
// box of recent notifications (read ones too). Opening it marks them read.
function bifMail(m){
 var s=document.getElementById('mailslot');if(!s)return;
 var old=document.getElementById('mailbtn');
 // The same account again (/api/me confirming the cached identity): only
 // the glow changes, so a box opened meanwhile stays open.
 if(old&&m&&m.user&&old.dataset.user===m.user){bifMailGlow(old,m.unread);return}
 s.textContent='';var box=document.getElementById('mailbox');if(box)box.remove();
 if(!(m&&m.user))return;
 var b=document.createElement('button');b.type='button';b.id='mailbtn';b.className='mail';b.dataset.user=m.user;
 b.setAttribute('aria-expanded','false');b.setAttribute('aria-haspopup','dialog');bifMailGlow(b,m.unread);
 // An envelope, from nodes like the rest of the header.
 var ns='http://www.w3.org/2000/svg';function el(n,a){var e=document.createElementNS(ns,n);for(var k in a)e.setAttribute(k,a[k]);return e}
 // 15px with 2px of padding: as tall as the pills beside it.
 var svg=el('svg',{viewBox:'0 0 24 24',width:'15',height:'15','aria-hidden':'true'});
 var ink={fill:'none',stroke:'currentColor','stroke-width':'1.8','stroke-linejoin':'round'};
 svg.appendChild(el('rect',Object.assign({x:'3',y:'5.5',width:'18',height:'13',rx:'2'},ink)));
 svg.appendChild(el('path',Object.assign({d:'M3.8 7l8.2 6.2L20.2 7'},ink)));
 b.appendChild(svg);
 b.onclick=function(e){e.stopPropagation();bifMailToggle(b)};
 s.appendChild(b);
}
function bifMailGlow(b,n){b.classList.toggle('glow',!!n);b.title=n?(n+' new'):'Notifications';
 b.setAttribute('aria-label',n?('Notifications, '+n+' new'):'Notifications')}
// Where the box goes: under the button, in the page (so it scrolls with the
// header), kept on screen.
function bifMailPlace(box,b){var r=b.getBoundingClientRect(),vw=document.documentElement.clientWidth,w=Math.min(340,vw-32);
 var right=Math.max(16,vw-r.right);if(vw-right-w<16)right=vw-16-w;
 box.style.top=(r.bottom+8+window.scrollY)+'px';box.style.right=right+'px';box.style.width=w+'px'}
// When, as the activity log words it ("5m ago"), then a date after a week.
// (Its own: the landing page has no activity script.)
function bifMailAgo(t){var d=Math.max(0,Math.floor(Date.now()/1000-t));
 if(d<60)return d+'s ago';if(d<3600)return Math.floor(d/60)+'m ago';if(d<86400)return Math.floor(d/3600)+'h ago';
 if(d<86400*7)return Math.floor(d/86400)+'d ago';return new Date(t*1000).toLocaleDateString()}
function bifMailClose(){var x=document.getElementById('mailbox');if(x)x.remove();var b=document.getElementById('mailbtn');if(b)b.setAttribute('aria-expanded','false')}
function bifMailToggle(b){
 if(document.getElementById('mailbox')){bifMailClose();return}
 var box=document.createElement('div');box.id='mailbox';box.className='mailbox';box.setAttribute('role','dialog');box.setAttribute('aria-label','Notifications');
 box.tabIndex=-1;bifMailPlace(box,b);
 var h=document.createElement('h3');h.textContent='Notifications';box.appendChild(h);
 var p=document.createElement('div');p.className='none';p.textContent='Loading…';box.appendChild(p);
 // A click in the box stays in it, but following a link closes the box: a
 // link to this same page with another tab's hash doesn't reload it. (After
 // the click, so the link is still on the page when it's followed.)
 box.addEventListener('click',function(e){e.stopPropagation();if(e.target.closest('a'))setTimeout(bifMailClose,0)});
 document.body.appendChild(box);b.setAttribute('aria-expanded','true');
 // Keyboard users land in the box, not at the end of the page.
 box.focus();
 fetch('/api/notifications').then(function(r){if(!r.ok)throw r.status;return r.json()}).then(function(j){
  var list=(j&&j.notifications)||[];p.remove();
  if(!list.length){var n=document.createElement('div');n.className='none';n.textContent='No notifications yet.';box.appendChild(n);return}
  var ul=document.createElement('ul'),upto=0,unread=false;
  list.forEach(function(x){var li=document.createElement('li');if(!x.read){li.className='new';unread=true}
   upto=Math.max(upto,x.id);
   // Only this site's own paths are links: a plain path (no backslash or
   // whitespace, which browsers bend into another host) that resolves here.
   var ok=typeof x.link==='string'&&/^\/(?![\/\\])[^\\\s]*$/.test(x.link);
   try{ok=ok&&new URL(x.link,location.href).origin===location.origin}catch(e){ok=false}
   // The whole entry is the link, not just its words.
   var t=ok?document.createElement('a'):document.createElement('div');t.className='mitem';
   if(ok)t.href=x.link;
   var tx=document.createElement('span');tx.className='txt';tx.textContent=x.text;t.appendChild(tx);
   var w=document.createElement('span');w.className='when';w.textContent=bifMailAgo(x.created_at);t.appendChild(w);
   li.appendChild(t);ul.appendChild(li)});
  box.appendChild(ul);
  if(unread)fetch('/api/notifications/read',{method:'POST',headers:{'Content-Type':'application/x-www-form-urlencoded'},body:'upto='+upto}).then(function(r){
   if(!r.ok)return;bifMailGlow(b,0);
   // The cached identity's unread count too, so the next page doesn't glow.
   try{var k='bifme',c=JSON.parse(localStorage.getItem(k)||'null');if(c){c.unread=0;localStorage.setItem(k,JSON.stringify(c))}}catch(e){}
  }).catch(function(){});
 }).catch(function(){p.textContent='Couldn\'t load them.'});
}
document.addEventListener('click',bifMailClose);
addEventListener('resize',function(){var x=document.getElementById('mailbox'),b=document.getElementById('mailbtn');if(x&&b)bifMailPlace(x,b)});
// Read in another tab: stop glowing here too.
addEventListener('storage',function(e){if(e.key!=='bifme')return;try{var c=JSON.parse(e.newValue||'null'),b=document.getElementById('mailbtn');if(c&&b&&!c.unread)bifMailGlow(b,0)}catch(x){}});
document.addEventListener('keydown',function(e){if(e.key==='Escape'&&document.getElementById('mailbox')){bifMailClose();var b=document.getElementById('mailbtn');if(b)b.focus()}});
function bifApplyMe(m){
 var w=document.getElementById('who');
 // Built from DOM nodes, not markup: the cached identity is replayed on every
 // page, so nothing in it may be read as HTML.
 function link(href,text){var l=document.createElement('a');l.href=href;l.textContent=text;return l}
 if(w){w.textContent='';if(m&&m.user){var b=document.createElement('b');b.textContent=m.user;w.append('signed in as ',b);if(m.sign_out){var so=link(m.sign_out,'sign out');so.id='signout';so.onclick=function(e){e.preventDefault();bifForgetMe();if(m.sign_out==='/logout'){var f=document.createElement('form');f.method='post';f.action='/logout';document.body.appendChild(f);f.submit()}else location.href=m.sign_out};w.append(' · ',so)}}else{var si=link((m&&m.sign_in)||'/login','sign in');si.onclick=bifForgetMe;w.append(si)}}
 var a=document.getElementById('adminslot');
 if(a)a.innerHTML=(m&&m.admin)?'<a class="pill" href="/admin/seasons">admin</a>':'';
 var h=document.getElementById('homeslot');
 if(h){h.innerHTML='';if(m&&m.home){var l=document.createElement('a');l.className='pill home';l.href=m.home;l.textContent=m.home_label||'HOME';h.appendChild(l)}}
 bifMail(m);
}
try{var _m=localStorage.getItem('bifme');if(_m)bifApplyMe(JSON.parse(_m));}catch(e){}
fetch('/api/me').then(function(r){return r.json()}).then(function(m){
 bifApplyMe(m);
 // Everything bifApplyMe draws, so a page paints the same header from the cache
 // as it will once /api/me answers (a missing home pill shifted the rest).
 if(!bifForgot)try{localStorage.setItem('bifme',JSON.stringify({user:(m&&m.user)||null,admin:!!(m&&m.admin),sign_in:m&&m.sign_in,sign_out:m&&m.sign_out,home:(m&&m.home)||'',home_label:(m&&m.home_label)||'',unread:(m&&m.unread)||0}));}catch(e){}
}).catch(function(){});
"#, demo_js!())
    };
}

/// The header's identity script (see [`identity_js`]).
pub const IDENTITY_JS: &str = identity_js!();

const HEAD: &str = concat!(
    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1"><title>Bifrost</title>
<link rel="icon" type="image/svg+xml" href="/favicon.svg"><style>
"#,
    theme_css!(),
    r#"
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--fg);font-family:var(--font);line-height:1.5;
display:flex;flex-direction:column;align-items:center}main{width:100%;max-width:900px;padding:16px;padding-block:24px 40px}
input[type=file]{background:var(--bg);color:var(--muted);border:1px solid var(--bd);border-radius:7px;padding:3px 8px 3px 3px;font-family:var(--font);font-size:12.5px;max-width:100%;cursor:pointer}
input[type=file]::file-selector-button{background:transparent;border:1px solid var(--bd);color:var(--muted);border-radius:6px;padding:4px 10px;margin-right:10px;font-family:var(--font);font-size:12px;font-weight:600;cursor:pointer}
input[type=file]:hover::file-selector-button{border-color:var(--accent);color:var(--accent)}
input[type=file]:disabled{cursor:not-allowed;opacity:.55}input[type=file]:disabled::file-selector-button{cursor:not-allowed}
a{color:var(--accent);text-decoration:none}a:hover{text-decoration:underline}
h1{font-size:30px;margin:0 0 2px}.crumb{font-family:var(--mono);font-size:12px;color:var(--muted);margin-bottom:20px}
.dot{display:inline-block;width:8px;height:8px;border-radius:50%;margin-right:6px;vertical-align:middle}.on{background:var(--ok)}.off{background:var(--bad)}
h2{font-size:12px;letter-spacing:.09em;text-transform:uppercase;color:var(--muted);margin:26px 0 10px}
.grid{display:grid;grid-template-columns:repeat(2,1fr);gap:10px}@media(max-width:560px){.grid{grid-template-columns:1fr}}
.slot{background:var(--panel);border:1px solid var(--bd);border-left-width:4px;border-radius:10px;padding:11px 13px}
.slot.goal{border-left-color:var(--ok)}.slot.playing{border-left-color:var(--accent)}.slot.idle{border-left-color:var(--bd)}
.slot.released{border-left-color:var(--warn)}
.slot.stretch{position:relative}.stretch .cover{color:inherit;text-decoration:none}.stretch .cover::after{content:"";position:absolute;inset:0}.stretch:hover{border-color:var(--accent)}.stretch form,.stretch .notes{position:relative;z-index:1}.stretch .notes{max-height:7.5em;overflow:auto}
.signup textarea{font-family:inherit}
.crumb{overflow-wrap:anywhere}
.notes{white-space:pre-wrap;overflow-wrap:anywhere;font-size:13px;margin-top:6px}
.slot .game{font-weight:600;font-size:14px}.slot .st{font-family:var(--mono);font-size:11px;color:var(--muted);float:right}
.slot.goal .st{color:var(--ok)}
.slot.released .st{color:var(--warn)}
.slot .meta{font-family:var(--mono);font-size:11px;color:var(--muted);margin:4px 0 8px}
.seat{display:flex;justify-content:space-between;align-items:center;gap:8px;padding:5px 0;border-top:1px solid var(--bd)}
.seatlink{overflow-wrap:anywhere;min-width:0}.seat form{flex:none}
.seat .who{font-family:var(--mono);font-size:13px}.seat .by{font-family:var(--mono);font-size:11px;color:var(--muted)}
.seat .by.mine{color:var(--ok)}.seat .free{color:var(--warn)}
.slot .hint{font-family:var(--mono);font-size:11px;color:var(--warn);margin-top:4px;padding-left:8px;border-left:2px solid var(--bd)}
.slot .hintcap{font-size:10px;color:var(--muted);margin-top:9px;text-transform:uppercase;letter-spacing:.05em}
.hintform{display:flex;gap:6px;margin:4px 0 8px}
/* A name field with suggestions under it (dropdown.js) still fills the row,
   and its list is as wide as the field. */
.hintform .acwrap{position:relative;flex:1;min-width:0;display:flex}.hintform .acbox{right:0}.hintform input{flex:1;min-width:0;background:var(--bg);color:var(--fg);border:1px solid var(--bd);border-radius:6px;padding:5px 8px;font-size:12px}
.banner{border-radius:10px;padding:12px 16px;margin:0 0 14px}.banner.ok{background:rgba(40,165,109,.15);border:1px solid var(--ok)}.banner.bad{background:rgba(226,77,95,.13);border:1px solid var(--bad)}.muted{color:var(--muted)}.banner.warn{background:rgba(217,131,36,.13);border:1px solid var(--warn)}.loadcharts{display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:12px;margin:8px 0 12px}.loadchart{background:var(--panel);border:1px solid var(--bd);border-radius:10px;padding:10px 12px}.loadchart h3{margin:0 0 4px;font-size:12px;font-weight:600;color:var(--fg)}.loadchart .now{font-family:var(--mono);font-size:20px;color:var(--fg)}.loadchart svg{display:block;width:100%;height:80px;overflow:visible}.loadchart .axis{display:flex;justify-content:space-between;font-family:var(--mono);font-size:10.5px;color:var(--muted)}.loadchart .grid{stroke:var(--bd);stroke-width:1}.loadchart .plot{position:relative}.loadchart .ylab{position:absolute;right:0;top:calc(50% - 15px);font-family:var(--mono);font-size:10.5px;color:var(--muted);pointer-events:none}.loadchart .line{fill:none;stroke:var(--accent);stroke-width:2;stroke-linejoin:round;stroke-linecap:round}.loadchart .hit{fill:transparent}.loadchart .hit:hover{fill:rgba(90,169,230,.18)}
.signup{display:grid;gap:12px;max-width:460px;margin-bottom:10px}.signup label{display:grid;gap:4px;font-size:13px;color:var(--muted)}.signup label.chk{display:flex;flex-direction:row;align-items:center;gap:8px}
.signup input[type=file],.signup input[type=text],.signup textarea{background:var(--bg);color:var(--fg);border:1px solid var(--bd);border-radius:6px;padding:6px 8px;font-size:13px}
code{font-family:var(--mono);font-size:12px;color:var(--accent)}
details.identedit{margin:-4px 0 8px}details.identedit summary{cursor:pointer;font-size:12.5px;color:var(--accent)}details.identedit form{margin-top:6px}
.guide{font-size:13.5px;line-height:1.55}.guide ol,.guide ul,.downloads{margin:4px 0 10px;padding-left:20px}.guide li,.downloads li{margin:4px 0}.guide code{background:var(--bg);padding:1px 5px;border-radius:4px}.guide pre{background:var(--bg);border:1px solid var(--bd);border-radius:6px;padding:8px 10px;overflow-x:auto}.guide img{max-width:100%}.guide table{border-collapse:collapse}.guide th,.guide td{border:1px solid var(--bd);padding:3px 8px}
.guide details{margin:6px 0 4px;border:1px solid var(--bd);border-radius:7px;padding:2px 12px;background:var(--bg)}
.cardlink{text-decoration:none;color:inherit;display:block;transition:border-color .1s}.cardlink:hover{border-color:var(--accent);text-decoration:none}
.cardlink:hover .game{color:var(--accent)}
.prow{display:flex;justify-content:space-between;align-items:center;gap:8px}
.players .who{font-family:inherit;font-size:15px;font-weight:600;color:var(--fg)}.players .by{font-size:12px;color:var(--muted)}.players .by.mine{color:var(--ok)}
header{width:100%;border-bottom:1px solid var(--bd);background:var(--panel)}
header .hwrap{max-width:900px;margin:0 auto;padding:0 16px;height:52px;display:flex;align-items:center;gap:14px;line-height:1.5}
header .brand{font-weight:700;font-size:16px;color:var(--fg);text-decoration:none;display:flex;align-items:center;gap:8px}header .brand img{width:22px;height:22px}header .brand:hover{text-decoration:none}
header .spacer{flex:1}
.who{font-family:var(--mono);font-size:12px;color:var(--muted)}.who b{color:var(--fg)}.who a{color:var(--accent)}
.pill{white-space:nowrap;display:inline-flex;align-items:center;font-family:var(--mono);font-size:11px;line-height:1;letter-spacing:.04em;text-transform:uppercase;color:var(--muted);text-decoration:none;border:1px solid var(--bd);border-radius:999px;padding:4px 11px}.pill:hover{border-color:var(--accent);color:var(--accent);text-decoration:none}
#adminslot,#homeslot{display:contents}
#mailslot{display:inline-flex}
.mail{background:none;border:1px solid var(--bd);border-radius:999px;color:var(--muted);padding:2px 10px;cursor:pointer;display:inline-flex;align-items:center;line-height:0}
.mail:hover{border-color:var(--accent);color:var(--accent)}
.mail.glow{color:var(--accent);border-color:var(--accent);animation:mailglow 2.4s ease-in-out infinite}
@keyframes mailglow{0%,100%{box-shadow:0 0 2px 0 color-mix(in srgb,var(--accent) 55%,transparent)}50%{box-shadow:0 0 11px 2px color-mix(in srgb,var(--accent) 55%,transparent)}}
@media (prefers-reduced-motion:reduce){.mail.glow{animation:none;box-shadow:0 0 7px 1px color-mix(in srgb,var(--accent) 55%,transparent)}}
.mailbox{position:absolute;max-height:min(420px,70vh);overflow:auto;background:var(--panel);border:1px solid var(--bd);border-radius:10px;box-shadow:0 10px 28px rgba(0,0,0,.35);z-index:50;padding:6px 0;text-align:left}
.mailbox h3{margin:4px 12px 6px;font-size:11px;letter-spacing:.09em;text-transform:uppercase;color:var(--muted)}
.mailbox ul{list-style:none;margin:0;padding:0}
.mailbox li{border-top:1px solid var(--bd);font-size:13px;line-height:1.4;color:var(--muted);overflow-wrap:anywhere}
.mailbox .mitem{display:block;padding:8px 12px;color:inherit;text-decoration:none}
.mailbox a.mitem:hover,.mailbox a.mitem:focus-visible{background:var(--bg);color:var(--fg);text-decoration:none;outline:none}
.mailbox li.new{color:var(--fg)}.mailbox li.new .txt::before{content:"";display:inline-block;width:7px;height:7px;border-radius:50%;background:var(--accent);margin-right:6px;vertical-align:1px}
.mailbox .when{display:block;font-family:var(--mono);font-size:11px;color:var(--muted);margin-top:2px}
.mailbox .none{padding:10px 12px;font-size:13px;color:var(--muted)}
@media (pointer:coarse){.mail{padding:5px 12px}}
/* A long label is cut short on a narrow screen instead of widening the page. */
.pill.home{display:block;min-width:5em;max-width:25vw;overflow:hidden;text-overflow:ellipsis;text-align:center}
header .who b,header .who a{white-space:nowrap}
/* A phone has no room for the identity beside the brand and pills: it takes
   a row of its own under them, rather than wrapping inside the bar. */
@media (max-width:560px){
header .hwrap{height:auto;min-height:52px;flex-wrap:wrap;row-gap:2px;padding:8px 16px}
header .who{order:9;flex-basis:100%;text-align:right}
}
/* Bigger targets for fingers: same look, more room to hit. */
@media (pointer:coarse){.pill{padding:7px 12px}header .who a{display:inline-block;padding:6px 0}}
.matches{max-width:460px;margin:-4px 0 12px;display:grid;max-height:240px;overflow:auto}.matches .match{font-family:var(--mono);font-size:12px;padding:5px 8px;border:1px solid var(--bd);border-top:0;cursor:pointer;background:var(--panel)}.matches .match:hover,.matches .match.sel{background:var(--bd)}
.hintrow{display:flex;justify-content:space-between;align-items:center;gap:10px;font-family:var(--mono);font-size:12.5px;background:var(--panel);border:1px solid var(--bd);border-radius:8px;padding:7px 10px;margin:6px 0}
.hintrow>span{min-width:0;overflow-wrap:anywhere}
/* dots(): parts wrap only between each other (one longer than a line wraps
   inside, its lines starting at the box's edge); each part's "·" sits in its
   left margin, so a line's first one is clipped off. */
.dots{display:block;overflow:hidden}.dots>span{display:block;margin-left:-1.8em}
.dots .p{display:inline-block;position:relative;margin-left:1.8em;max-width:calc(100% - 1.8em)}
.dots .p>.d{position:absolute;right:100%;top:0;width:1.8em;text-align:center;white-space:nowrap}
.dots .p.m{color:var(--muted)}
.hintrow>span.act{flex:none;white-space:nowrap}
/* A row's several buttons: right-aligned, spaced, and stacked (still
   right-aligned) when the row is too narrow for them side by side. */
.hintrow>span.acts{flex:0 1 auto;display:flex;flex-wrap:wrap;justify-content:flex-end;align-items:center;gap:6px;text-align:right}
/* A table cell's buttons: spaced the same way, from the cell's start (the
   cell itself stays a cell). */
td>.acts{display:flex;flex-wrap:wrap;align-items:center;gap:6px}td>.acts form{margin:0}
.hintrow>form{flex:none}
/* The two states have different-length labels ("★ prioritized" vs
   "☆ prioritize"), so each button sized to its own text. A shared min-width,
   set to about the longer label's natural width, makes both the same width. */
.hintrow button{white-space:nowrap;min-width:112px}
button{background:var(--accent);color:var(--bg);border:0;border-radius:7px;padding:5px 12px;font-weight:600;font-size:12px;cursor:pointer}
button.ghost{background:transparent;border:1px solid var(--bd);color:var(--muted)}
.foundhints{margin:6px 0}
.foundhints>summary{cursor:pointer;font-family:var(--mono);font-size:12px;color:var(--muted);padding:5px 2px;list-style:none;user-select:none}
.foundhints>summary::-webkit-details-marker{display:none}
.foundhints>summary::before{content:"▸ ";color:var(--muted)}
.foundhints[open]>summary::before{content:"▾ "}
.hintrow.found{opacity:.6;color:var(--muted)}
.feed{display:grid;gap:6px;max-width:760px}.ev{display:flex;align-items:center;gap:8px;font-size:13px;background:var(--panel);border:1px solid var(--bd);border-radius:8px;padding:7px 10px}
.ev .i{font-family:var(--mono);font-size:10px;color:var(--muted);min-width:52px}.ev.goal .i{color:var(--ok)}.ev.death .i{color:var(--bad)}.ev.trap .i{color:var(--warn)}.ev.send .i{color:var(--accent)}.ev.release .i{color:var(--warn)}.ev.collect .i{color:var(--muted)}
.ev .txt{flex:1;min-width:0;word-break:break-word}
.ev .ago{margin-left:auto;font-family:var(--mono);font-size:11px;color:var(--muted);white-space:nowrap;cursor:help}
.ic-progression{--c:#d18bff}.ic-useful{--c:#4dd0e1}.ic-trap{--c:#ff6b6b}.ic-filler{--c:#9aa5b1}
.ev .itm{color:var(--c);font-weight:600}
.legend{display:flex;flex-wrap:wrap;gap:4px 14px;margin:-2px 0 10px;font-family:var(--mono);font-size:11px;color:var(--muted)}
.legend .lg{display:inline-flex;align-items:center;gap:6px}
.legend .dotc{width:9px;height:9px;border-radius:50%;background:var(--c);flex:none}
.loghdr{display:flex;align-items:baseline;justify-content:space-between;gap:12px}.loghdr a{font-size:12px}
.pager{display:flex;flex-wrap:wrap;justify-content:center;align-items:center;gap:6px;margin:16px 0 4px;max-width:760px;font-family:var(--mono);font-size:12.5px}
.pager .pg{min-width:32px;height:32px;box-sizing:border-box;line-height:1;display:inline-flex;align-items:center;justify-content:center;padding:0 8px;border:1px solid var(--bd);border-radius:7px;color:var(--muted);text-decoration:none;background:var(--panel)}
.pager a.pg:hover{border-color:var(--accent);color:var(--accent);text-decoration:none}
.pager .pg.cur{background:var(--accent);color:var(--bg);border-color:var(--accent);font-weight:700}
.pager .pg.disabled{opacity:.4}
.pager .pgnav{font-size:16px}
.pager .gap{display:inline-flex;align-items:center;justify-content:center;height:32px;color:var(--muted);padding:0 2px}
.logfilter{display:flex;flex-wrap:wrap;align-items:center;gap:8px 10px;margin:0 0 14px;padding:10px 12px;background:var(--panel);border:1px solid var(--bd);border-radius:10px;font-size:12.5px;max-width:760px;box-sizing:border-box}
.logfilter .ff{display:flex;align-items:center;gap:6px}
.logfilter .ffbreak{flex-basis:100%;height:0;margin:0;padding:0;border:0}
.logfilter .kinds{gap:6px;flex-wrap:wrap}
.logfilter .kindchip{display:inline-flex;align-items:center;height:30px;box-sizing:border-box;margin:0;padding:0 12px;border:1px solid var(--bd);border-radius:7px;background:var(--bg);color:var(--muted);font-size:12.5px;cursor:pointer;user-select:none}
.logfilter .kindchip:has(input:checked){border-color:var(--accent);color:var(--accent)}
.logfilter .kindchip input{display:none}
.logfilter .classchip{gap:7px}
.logfilter .classchip .dotc{width:9px;height:9px;border-radius:50%;background:var(--c);flex:none}
.logfilter .classchip:has(input:checked){border-color:var(--c);color:var(--fg)}
.logfilter .classrow{gap:6px;flex-wrap:wrap}
.logfilter input[type=text],.logfilter select,.logfilter input[type=datetime-local],.logfilter .ffbtns button,.logfilter .ffbtns .pill{height:30px;box-sizing:border-box}
.logfilter input[type=text],.logfilter select,.logfilter input[type=datetime-local]{background:var(--bg);color:var(--fg);border:1px solid var(--bd);border-radius:7px;padding:0 8px;font-size:12.5px;font-family:var(--font)}
.logfilter input[type=text]{width:120px}
.logfilter .ffl{color:var(--muted)}
@media (max-width:560px){.logfilter .ffl{min-width:2.6em}}
.logfilter .ffbtns{margin-left:auto;gap:8px}
.logfilter .ffbtns button,.logfilter .ffbtns .pill{display:inline-flex;align-items:center}
.logfilter .acwrap{position:relative;display:inline-flex}
.acbox{position:absolute;top:calc(100% + 3px);left:0;min-width:150px;z-index:7;max-height:220px;overflow:auto;background:var(--panel);border:1px solid var(--bd)}.acbox:empty{display:none}
.acbox .aci{padding:6px 9px;font-size:12.5px;cursor:pointer;border-bottom:1px solid var(--bd);white-space:nowrap}
.acbox .aci:last-child{border-bottom:0}
.acbox .aci:hover,.acbox .aci.sel{background:var(--bd);color:var(--fg)}
.empty{color:var(--muted);font-size:13px}
button:disabled{opacity:.45;cursor:not-allowed}
.stepper{display:flex;gap:8px;margin:0 0 22px;padding:0;list-style:none;font-family:var(--mono);font-size:12px;max-width:520px}
.stepper li{flex:1;display:flex;align-items:center;gap:8px;color:var(--muted);border-top:2px solid var(--bd);padding-top:8px}
.stepper li.active{color:var(--fg);border-top-color:var(--accent)}.stepper li.done{color:var(--ok);border-top-color:var(--ok)}
.stepper .n{display:inline-flex;width:20px;height:20px;border-radius:50%;background:var(--bd);color:var(--fg);align-items:center;justify-content:center;font-size:11px}
.stepper li.active .n{background:var(--accent);color:var(--bg)}.stepper li.done .n{background:var(--ok);color:var(--bg)}
.wstep{background:var(--panel);border:1px solid var(--bd);border-radius:14px;padding:20px 22px;max-width:520px}
.wstep h2{margin:0 0 14px;color:var(--fg);font-size:16px;letter-spacing:0;text-transform:none}
.wstep .hint{color:var(--muted);font-size:13px;margin:0 0 10px}
.choice{display:grid;gap:10px;margin-bottom:6px}
.choice label{display:flex;gap:10px;align-items:flex-start;background:var(--bg);border:1px solid var(--bd);border-radius:9px;padding:11px 13px;cursor:pointer;font-size:14px}
.choice label:has(input:checked){border-color:var(--accent)}
.wstep input[type=file],.wstep input[type=text],.wstep input[type=search]{width:100%;background:var(--bg);color:var(--fg);border:1px solid var(--bd);border-radius:7px;padding:9px 11px;font-size:13px;margin:2px 0}

details.testgen,details.genlog,details.pterrs{margin:12px 0}details.testgen summary,details.genlog summary,details.pterrs summary{cursor:pointer;color:var(--muted);font-size:13px;overflow-wrap:anywhere}
.testgenform{display:grid;gap:4px;margin-top:6px}.testgenform label.chk{display:flex;gap:8px;align-items:flex-start;font-size:13px}
/* A long log scrolls in its box instead of stretching the page. */
details.genlog pre,details.pterrs pre{max-height:360px;overflow:auto;margin:8px 0;padding:10px 12px;background:var(--bg);border:1px solid var(--bd);border-radius:8px;font-family:var(--mono);font-size:12px;line-height:1.45;white-space:pre-wrap;overflow-wrap:anywhere}
/* A checkbox inside a row of buttons (the approve button's catalog box). */
.inlinechk{display:inline-flex;align-items:center;gap:5px;font-size:12.5px;color:var(--muted);margin-right:6px}.inlinechk input{margin:0}
/* The signup wizard's game list: one searchable list of every game. */
.gamepick{list-style:none;margin:6px 0 0;padding:0;max-height:320px;overflow-y:auto;border:1px solid var(--bd);border-radius:9px;background:var(--bg)}
.gamepick li{display:flex;justify-content:space-between;align-items:center;gap:10px;padding:8px 12px;border-bottom:1px solid var(--bd);cursor:pointer;font-size:14px}
.gamepick li:last-child{border-bottom:0}
.gamepick li[hidden]{display:none}
.gamepick li:hover,.gamepick li:focus-visible{background:var(--panel);outline:none}
.gamepick li[aria-selected=true]{background:var(--panel);box-shadow:inset 3px 0 0 var(--accent)}
.gamepick li.upload{color:var(--accent)}
.gamepick .v{font-family:var(--mono);font-size:12px;color:var(--muted);white-space:nowrap}
.gamepick small{color:var(--muted)}
/* A file or world picker and the button that acts on it share a row, the
   button as tall as the field; on a narrow screen the button gets a line of its own. */
.pickrow{display:flex;flex-wrap:wrap;gap:8px;align-items:stretch;margin:2px 0}
.wstep .pickrow>input,.wstep .pickrow>select{flex:1 1 240px;min-width:0;margin:0}
.pickrow>button{flex:0 0 auto}
.pickrow>button[hidden]{display:none}
@media (max-width:480px){.pickrow>button{flex:1 1 100%;min-height:40px}}
.nav{display:flex;justify-content:space-between;gap:10px;margin-top:18px}.nav:has(>:only-child){justify-content:flex-end}
.nav .back{background:transparent;border:1px solid var(--bd);color:var(--muted)}
.inlinemsg{font-family:var(--mono);font-size:12.5px;margin-top:8px;min-height:1em;word-break:break-word}.inlinemsg.ok{color:var(--ok)}.inlinemsg.bad{color:var(--bad)}
.chk{display:flex;gap:9px;align-items:center;font-size:14px;margin-bottom:8px}
.authform label.chk{display:flex;flex-direction:row;align-items:flex-start;gap:9px}.authform label.chk input{width:auto;flex:none;margin-top:3px}
.btnrow{display:flex;flex-wrap:wrap;gap:8px;margin:8px 0}
button.danger{background:var(--bad);color:#fff}
button.finish{background:var(--ok);color:var(--bg)}
.adminfin{margin:2px 0 16px}.adminfin .finnote{font-family:var(--mono);font-size:12px;color:var(--ok)}
.statline{font-family:var(--mono);font-size:12.5px;color:var(--muted);margin:2px 0 6px}.statline b{color:var(--fg)}
.console{display:flex;gap:8px;margin:8px 0}
.console .acwrap{position:relative;flex:1;min-width:0}
.console input[type=text],.console input[type=number]{width:100%;background:var(--bg);color:var(--fg);border:1px solid var(--bd);border-radius:7px;padding:8px 10px;font-family:var(--mono);font-size:13px}
.acmenu{position:absolute;left:0;right:0;bottom:100%;z-index:6;margin-bottom:6px;max-height:260px;overflow:auto;background:var(--panel);border:1px solid var(--bd);border-radius:8px;box-shadow:0 -6px 20px rgba(0,0,0,.35)}
#conform{margin-bottom:28px}
.acmenu .m{padding:7px 10px;font-family:var(--mono);font-size:12.5px;cursor:pointer;border-bottom:1px solid var(--bd)}
.acmenu .m:last-child{border-bottom:0}.acmenu .m:hover,.acmenu .m.sel{background:var(--bd)}
pre.out{background:#0b0f14;border:1px solid var(--bd);border-radius:8px;padding:12px;overflow-x:auto;font-family:var(--mono);font-size:12.5px;white-space:pre-wrap;word-break:break-word;color:var(--fg)}
#conlog{max-height:320px;overflow:auto;margin-bottom:8px}
.warnnote{color:var(--warn);font-size:12px;margin:4px 0}
</style></head><body>
<header><div class="hwrap"><a class="brand" href="/"><img src="/favicon.svg" alt="">Bifrost</a><span class="spacer"></span><span class="who" id="who"></span><span id="mailslot"></span><span id="adminslot"></span><span id="homeslot"></span></div></header>
<script>
"#,
    identity_js!(),
    r#"// Relative "x ago" for activity rows. data-ts = event epoch secs; optional
// data-ref = frozen reference epoch (archived seasons) — else live "now".
// The tooltip (title) shows the exact local date/time in the viewer's zone.
function bifAgo(sec){
 if(sec<0)sec=0;
 if(sec<60)return sec+'s ago';
 var m=Math.floor(sec/60);if(m<60)return m+'m ago';
 var h=Math.floor(m/60);if(h<24)return h+'h ago';
 var d=Math.floor(h/24);if(d<7)return d+'d ago';
 var w=Math.floor(d/7);return w+'w ago';
}
function bifTick(){
 var now=Math.floor(Date.now()/1000);
 var els=document.querySelectorAll('.ago[data-ts]');
 for(var i=0;i<els.length;i++){
  var el=els[i];var ts=parseInt(el.getAttribute('data-ts'),10);if(isNaN(ts))continue;
  var r=el.getAttribute('data-ref');var ref=r?parseInt(r,10):now;
  el.textContent=bifAgo(ref-ts);
  el.title=new Date(ts*1000).toLocaleString();
 }
}
document.addEventListener('DOMContentLoaded',function(){bifTick();setInterval(bifTick,30000);});
// Size the activity log to the viewport: measure how many rows fit, and if the
// current rows-per-page (rpp) differs, reload with the fitted value (preserving
// the top item's position). Runs only on paginated log pages (those have .pager).
function bifFitLog(){
 var pager=document.querySelector('.pager');var feed=document.querySelector('.feed');
 if(!pager||!feed)return;
 var rows=feed.querySelectorAll('.ev');if(rows.length<1)return;
 var stride=rows.length>=2
  ?rows[1].getBoundingClientRect().top-rows[0].getBoundingClientRect().top
  :rows[0].getBoundingClientRect().height+6;
 if(!stride||stride<1)return;
 var avail=window.innerHeight-feed.getBoundingClientRect().top-pager.getBoundingClientRect().height-24;
 var fit=Math.floor(avail/stride);if(fit<5)fit=5;if(fit>300)fit=300;
 var url=new URL(window.location.href);
 // Absent rpp means the server used its default (25); compare against that so a
 // viewport that already fits the default doesn't trigger a gratuitous reload.
 var curR=parseInt(url.searchParams.get('rpp')||'25',10);
 if(curR===fit)return;
 var curPage=parseInt(url.searchParams.get('page')||'1',10);
 var topIndex=(curPage-1)*curR;
 url.searchParams.set('rpp',fit);url.searchParams.set('page',Math.floor(topIndex/fit)+1);
 window.location.replace(url.toString());
}
window.addEventListener('load',bifFitLog);
// Activity-log filter: show the absolute from/to as the viewer's local time but
// submit epoch seconds (hidden fields), so time filtering is timezone-correct.
function bifFilterForm(){
 var form=document.getElementById('logfilter');if(!form)return;
 function toDTL(ep){var d=new Date(ep*1000),p=function(n){return String(n).padStart(2,'0')};
  return d.getFullYear()+'-'+p(d.getMonth()+1)+'-'+p(d.getDate())+'T'+p(d.getHours())+':'+p(d.getMinutes());}
 var sTs=document.getElementById('since_ts'),uTs=document.getElementById('until_ts'),
     sDt=document.getElementById('since_dt'),uDt=document.getElementById('until_dt');
 if(sTs.value)sDt.value=toDTL(parseInt(sTs.value,10));
 if(uTs.value)uDt.value=toDTL(parseInt(uTs.value,10));
 form.addEventListener('submit',function(){
  sTs.value=sDt.value?Math.floor(new Date(sDt.value).getTime()/1000):'';
  uTs.value=uDt.value?Math.floor(new Date(uDt.value).getTime()/1000):'';
 });
}
document.addEventListener('DOMContentLoaded',bifFilterForm);
"#,
    include_str!("dropdown.js"),
    r#"// The log filter's sender and receiver lists (see dropdown.js).
document.addEventListener('DOMContentLoaded',bifAutocomplete);
// Live board: poll the fragment and swap the columns in place (no full reload),
// so slot stats/statuses and the activity feed update on their own. Only runs
// on the board (the only page with .boardcols).
function bifBoardLive(){
 var cols=document.querySelector('.boardcols');if(!cols)return;
 setInterval(function(){
  fetch('board/fragment').then(function(r){return r.json()}).then(function(j){
   if(j&&j.body&&j.body.indexOf('boardgrid')>-1){
    cols.innerHTML=j.body;
    var c=document.getElementById('connline');if(c&&typeof j.conn==='string')c.innerHTML=j.conn;
    var sp=document.getElementById('seasonprog');if(sp&&typeof j.progress==='string')sp.innerHTML=j.progress;
    bifTick();
   }
  }).catch(function(){});
 },10000);
}
document.addEventListener('DOMContentLoaded',bifBoardLive);
// Live full-log: poll the current view (filters+page+rpp carried in the query)
// and swap just the feed+pager (#logbody), leaving the filter form untouched.
function bifLogLive(){
 var body=document.getElementById('logbody');if(!body||!body.hasAttribute('data-live'))return;
 setInterval(function(){
  fetch('log/fragment'+window.location.search).then(function(r){return r.text()}).then(function(h){
   if(h!=null){body.innerHTML=h;bifTick();}
  }).catch(function(){});
 },10000);
}
document.addEventListener('DOMContentLoaded',bifLogLive);
</script>
<main>"#
);

struct Group<'a> {
    ap_slot: i64,
    game: &'a str,
    rows: Vec<&'a SlotRow>,
    is_common: bool,
}

/// Group Bifrost slots under their shared AP slot, then order the groups
/// alphabetically by game name (case-insensitive) — the board/claim pages read
/// top-to-bottom by game. `slots` must arrive ordered by ap_slot (as db::slots
/// returns it) so consecutive rows of one AP slot land in the same group.
fn group_by_ap(slots: &[SlotRow]) -> Vec<Group<'_>> {
    let mut groups: Vec<Group> = Vec::new();
    for r in slots {
        match groups.last_mut() {
            Some(g) if g.ap_slot == r.ap_slot => {
                g.is_common |= r.is_common();
                g.rows.push(r);
            }
            _ => groups.push(Group {
                ap_slot: r.ap_slot,
                game: &r.game,
                rows: vec![r],
                is_common: r.is_common(),
            }),
        }
    }
    groups.sort_by(|a, b| {
        a.game
            .to_ascii_lowercase()
            .cmp(&b.game.to_ascii_lowercase())
    });
    groups
}

/// A unix timestamp (seconds) as `D Mon YYYY` in UTC (Howard Hinnant's civil
/// calendar algorithm — no chrono dependency).
fn fmt_date(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    const MON: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!("{d} {} {year}", MON[((m - 1).clamp(0, 11)) as usize])
}

/// A whole-unit "x ago" using the largest unit that fits: s, m, h, d, w.
fn fmt_ago(sec: i64) -> String {
    let s = sec.max(0);
    if s < 60 {
        return format!("{s}s ago");
    }
    let m = s / 60;
    if m < 60 {
        return format!("{m}m ago");
    }
    let h = m / 60;
    if h < 24 {
        return format!("{h}h ago");
    }
    let d = h / 24;
    if d < 7 {
        return format!("{d}d ago");
    }
    format!("{}w ago", d / 7)
}

/// A small result/feedback page with a message and a link back.
pub fn notice(text: &str, ok: bool, back: &str) -> Html<String> {
    let mut b = page_head(None);
    let cls = if ok { "banner ok" } else { "banner bad" };
    if !ok {
        b.push_str(crate::modlog::REFUSED_MARK);
    }
    b.push_str(&format!(
        r#"<h1>Heads up</h1><div class="crumb"><a href="{}">← back</a></div>
<div class="{cls}">{}</div>"#,
        esc(back),
        esc(text)
    ));
    b.push_str("</main></body></html>");
    Html(b)
}

/// Tab bar styling shared by the game page and the season console.
const TABS_CSS: &str = r#"<style>
.gtabs{display:flex;flex-wrap:wrap;gap:2px;border-bottom:1px solid var(--bd);margin:22px 0 16px}
.gtab{background:none;color:var(--muted);border:0;border-bottom:2px solid transparent;border-radius:0;margin-bottom:-1px;padding:8px 15px;font-family:var(--font);font-size:14px;font-weight:600;cursor:pointer}
.gtab:hover{color:var(--fg)}
.gtab.on{color:var(--accent);border-bottom-color:var(--accent)}
a.gtab{display:inline-block;text-decoration:none}
.gtab{white-space:nowrap}
/* On a phone the tabs are an even grid of buttons, every one in sight, rather
   than a bar that wraps raggedly or scrolls tabs out of view (after the rules
   above, so these win). */
@media (max-width:560px){
.gtabs{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,8.5em),1fr));gap:6px;border-bottom:0}
.gtab{white-space:normal;text-align:center;border:1px solid var(--bd);border-radius:8px;margin:0;padding:8px 10px}
.gtab.on{border-color:var(--accent);background:var(--panel)}
}
</style>"#;

/// The instance console's tab bar: one page per tab, so these
/// are links. Moderators see only Seasons.
fn console_nav(active: &str, sysadmin: bool) -> String {
    console_nav_with(active, sysadmin, crate::release_check::newer().as_ref())
}

/// The console's tab bar, plus the newer-release banner for sysadmins.
fn console_nav_with(
    active: &str,
    sysadmin: bool,
    newer: Option<&crate::release_check::Newer>,
) -> String {
    let mut out = format!(r#"{TABS_CSS}<div class="gtabs">"#);
    for (href, label) in [
        ("/admin/seasons", "Seasons"),
        ("/admin/users", "Users &amp; links"),
        ("/admin/catalog", "Apworlds"),
        ("/admin/common-games", "Common games"),
        ("/admin/settings", "Settings"),
        ("/admin/audit", "Moderator log"),
    ] {
        if !sysadmin && href != "/admin/seasons" {
            continue;
        }
        let on = if href == active { " on" } else { "" };
        out.push_str(&format!(r#"<a class="gtab{on}" href="{href}">{label}</a>"#));
    }
    out.push_str("</div>");
    if sysadmin && let Some(n) = newer {
        out.push_str(&update_banner(n));
    }
    out
}

fn update_banner(n: &crate::release_check::Newer) -> String {
    format!(
        r#"<div class="banner warn">Bifrost <b>{}</b> is out (this is {}): <a href="{}">what's new</a> · <a href="https://github.com/vidarrio/bifrost/blob/main/docs/USER_GUIDE.md#updating-bifrost">how to update</a></div>"#,
        esc(&n.version),
        esc(crate::release_check::current()),
        esc(&n.url),
    )
}

/// Toggles `.gtabpanel`s from the `.gtabs` bar. The open tab lives in the URL
/// hash, and every form's action carries it too: a post's redirect inherits
/// the fragment, so you land back on the tab you acted from.
/// Links in a panel back to the same page (a log's pager and "Clear") carry
/// their panel's hash too.
const TABS_JS: &str = concat!("<script>", include_str!("tabs.js"), "</script>");

/// Tab bar + the opening tag of the (default-visible) Hints panel. The caller
/// closes the panel, then appends `inlogic_panel(...)` and `GAME_TAB_JS`.
fn tabs_open() -> &'static str {
    r#"<div class="gtabs"><button type="button" class="gtab on" data-tab="tab-hints">Hints</button><button type="button" class="gtab" data-tab="tab-ut">Universal Tracker</button><button type="button" class="gtab" data-tab="tab-pt">PopTracker</button><button type="button" class="gtab" data-tab="tab-log">Log</button></div><div class="gtabpanel" id="tab-hints">"#
}

/// Page shell. The header bar (brand · "signed in as …" · home) lives in `HEAD`
/// and is filled client-side from `/api/me`, so the identity isn't needed here.
fn page_head(_me: Option<&str>) -> String {
    with_base(HEAD)
}

/// A page head with `<base>` set: season links are base-relative, and the base
/// pins them to the season the page was rendered for (see `scope`).
pub fn with_base(head: &str) -> String {
    head.replacen(
        "<meta charset=\"utf-8\">",
        &format!(
            "<meta charset=\"utf-8\"><base href=\"{}/\">",
            esc(&crate::scope::link_base())
        ),
        1,
    )
}

// ---- accounts (native sign-in, setup, invites, resets, users console) ----

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connected_slot_with_a_recent_check_reads_as_playing() {
        let live = |status, last_check| crate::ap::ApLive {
            status,
            last_check,
            world_size: 10,
            ..Default::default()
        };
        let now = 10_000;
        assert_eq!(card_status_at(&live(5, Some(now - 60)), now).1, "playing");
        assert_eq!(
            card_status_at(&live(5, Some(now - PLAYING_WINDOW - 1)), now).1,
            "connected"
        );
        assert_eq!(card_status_at(&live(5, None), now).1, "connected");
        // What the client reports comes first.
        assert_eq!(card_status_at(&live(10, Some(now)), now).1, "ready");
        assert_eq!(card_status_at(&live(30, Some(now)), now).1, "goaled");
        assert_eq!(card_status_at(&live(20, None), now).1, "playing");
        // Not connected: no client, whatever it last did.
        assert_eq!(card_status_at(&live(0, Some(now)), now).1, "—");
    }

    #[test]
    fn a_games_title_names_every_player() {
        assert_eq!(players_title("MissMandalyn", ""), "MissMandalyn");
        assert_eq!(
            players_title("MissMandalyn", "Vidarr"),
            "MissMandalyn & Vidarr"
        );
        assert_eq!(players_title("Ann", "Bob, Cat"), "Ann & Bob & Cat");
    }

    #[test]
    fn script_json_cannot_end_the_script() {
        let names = vec![
            "</script><img src=x onerror=alert(1)>",
            "<!--",
            "a&b",
            "line\u{2028}sep\u{2029}",
        ];
        let json = script_json(&serde_json::to_string(&names).unwrap());
        assert!(!json.contains(['<', '>', '&', '\u{2028}', '\u{2029}']));
        let back: Vec<String> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, names);
    }

    #[test]
    fn page_scripts_escape_their_data() {
        let names = vec!["</script><b>x</b>".to_string()];
        let f = log::LogFilter {
            kinds_selected: [true; 4],
            classes_selected: [true; 4],
            sender: "",
            receiver: "",
            within: 0,
            since: None,
            until: None,
            participants: &names,
            qs: "",
        };
        let html = log::filter_form("log", &f);
        assert!(!html.contains("</script><b>"), "{html}");
        assert!(html.contains("\\u003c/script\\u003e"));
    }

    /// The dropdown's Node tests (`tests/js/`) run `dropdown.js` with the
    /// markup these pages render; this checks the pages load it and render that
    /// markup.
    #[test]
    fn dropdown_pages_load_its_script_and_markup() {
        assert!(HEAD.contains(include_str!("dropdown.js")));
        assert!(HEAD.contains("addEventListener('DOMContentLoaded',bifAutocomplete)"));
        assert!(game::HINT_JS.contains("hlist=bifHintSearch()"));
        let f = log::LogFilter {
            kinds_selected: [true; 4],
            classes_selected: [true; 4],
            sender: "",
            receiver: "",
            within: 0,
            since: None,
            until: None,
            participants: &[],
            qs: "",
        };
        let html = log::filter_form("log", &f);
        for name in ["sender", "receiver"] {
            assert!(
                html.contains(&format!(
                    r#"<input type="text" name="{name}" placeholder="{name}" autocomplete="off" data-ac value=""><div class="acbox"></div>"#
                )),
                "{html}"
            );
        }
        let game = include_str!("game.rs");
        assert_eq!(game.matches(r#"<input id="hintq" "#).count(), 2);
        assert_eq!(
            game.matches(r#"<div id="hintmatches" class="matches"></div>"#)
                .count(),
            2
        );
        assert_eq!(game.matches("out.push_str(HINT_JS);").count(), 2);
    }

    #[test]
    fn header_caches_everything_it_draws() {
        // The header paints from the cached identity before /api/me answers.
        // A field drawn but not cached appears late and shifts the header
        // (the home pill did), so every `m.<field>` bifApplyMe reads must be
        // in what the script caches.
        // bifApplyMe and the mailbox it draws (bifMail).
        let body = |f: &str| {
            IDENTITY_JS
                .split(f)
                .nth(1)
                .and_then(|r| r.split("\n}\n").next())
                .unwrap_or_else(|| panic!("{f}"))
        };
        let apply = format!(
            "{}{}",
            body("function bifApplyMe(m){"),
            body("function bifMail(m){")
        );
        let cached = IDENTITY_JS
            .lines()
            .find(|l| l.contains("localStorage.setItem('bifme'"))
            .expect("the identity cache");
        let mut fields: Vec<&str> = apply
            .split("m.")
            .skip(1)
            .map(|r| {
                r.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .next()
                    .unwrap()
            })
            .filter(|f| !f.is_empty())
            .collect();
        fields.sort_unstable();
        fields.dedup();
        assert!(fields.contains(&"home_label"), "{fields:?}");
        assert!(fields.contains(&"unread"), "{fields:?}");
        for f in fields {
            assert!(
                cached.contains(&format!("{{{f}:")) || cached.contains(&format!(",{f}:")),
                "bifApplyMe draws m.{f}, which isn't cached"
            );
        }
    }

    #[test]
    fn header_builds_no_markup_from_the_identity() {
        // Shared by every page and the landing page; the cached identity is
        // replayed into it, so it must not go through innerHTML.
        // No other way into markup, and innerHTML only ever as a plain `=`.
        for banned in [
            "insertAdjacentHTML",
            "outerHTML",
            "document.write",
            "innerHTML+",
            "innerHTML ",
        ] {
            assert!(
                !IDENTITY_JS.contains(banned),
                "{banned} in the header script"
            );
        }
        assert_eq!(
            IDENTITY_JS.matches("innerHTML").count(),
            IDENTITY_JS.matches("innerHTML=").count(),
            "innerHTML written other than as `innerHTML=`"
        );
        // Each innerHTML assignment is either a clear or the admin pill's
        // constant markup (chosen by a boolean), never built from the data.
        for rest in IDENTITY_JS.split("innerHTML=").skip(1) {
            let ok = rest.starts_with("'';")
                || rest.starts_with(
                    "(m&&m.admin)?'<a class=\"pill\" href=\"/admin/seasons\">admin</a>':'';",
                );
            assert!(
                ok,
                "identity data may reach innerHTML: {}",
                &rest[..rest.len().min(80)]
            );
        }
        assert!(HEAD.contains(IDENTITY_JS));
        let landing = include_str!("../../static/index.html");
        assert!(landing.contains("<!--IDENTITYJS-->") && !landing.contains("bifApplyMe"));
        // The theme too: one copy of the tokens, in both.
        assert!(HEAD.contains(THEME_CSS));
        assert!(landing.contains("/*THEMECSS*/") && !landing.contains("--accent:#"));
    }

    #[test]
    fn newer_releases_show_to_sysadmins() {
        let n = crate::release_check::Newer {
            version: "0.2.0<x>".into(),
            url: "https://github.com/vidarrio/bifrost/releases/tag/v0.2.0".into(),
        };
        let b = update_banner(&n);
        assert!(console_nav_with("/admin/settings", true, Some(&n)).contains(&b));
        assert!(!console_nav_with("/admin/seasons", false, Some(&n)).contains("is out"));
        assert!(!console_nav_with("/admin/settings", true, None).contains("is out"));
        assert!(b.contains("Bifrost <b>0.2.0&lt;x&gt;</b> is out"), "{b}");
        assert!(b.contains(r#"href="https://github.com/vidarrio/bifrost/releases/tag/v0.2.0""#));
        use console::release_status as st;
        assert!(st(false, Some(&(0, Ok(Some(n.clone()))))).contains("checks off"));
        assert!(st(true, None).contains("not checked"));
        assert!(st(true, Some(&(0, Ok(None)))).contains("newest"));
        assert!(st(true, Some(&(0, Ok(Some(n))))).contains("0.2.0&lt;x&gt;</a> is out"));
        assert!(
            st(true, Some(&(0, Err("<rate limited>".into())))).contains("&lt;rate limited&gt;")
        );
    }

    #[test]
    fn attribute_values_cant_be_broken_out_of() {
        assert_eq!(
            esc(r#"x" onmouseover="a()"#),
            "x&quot; onmouseover=&quot;a()"
        );
        assert_eq!(esc("it's <b>"), "it&#39;s &lt;b&gt;");
        // In a handler the attribute decodes back to a JSON string literal.
        assert_eq!(
            js_attr("Delete O'Brien\"s?"),
            r#"&quot;Delete O&#39;Brien\&quot;s?&quot;"#
        );
        let btn = action_btn("x", &[], "go", true, "Remove ');alert(1);('?");
        assert!(
            btn.contains("confirm(&quot;Remove &#39;);alert(1);(&#39;?&quot;)"),
            "{btn}"
        );
    }

    #[test]
    fn imported_summary_fields_are_escaped() {
        let s = crate::season::SeasonSummary {
            name: "<s>".into(),
            games: vec![crate::season::SeasonGame {
                status: "x\" onmouseover=\"a()".into(),
                ..Default::default()
            }],
            minesweeper: vec![crate::season::MineBoard {
                label: "<script>bad()</script>".into(),
                time: vec![("p".into(), 1)],
                ..Default::default()
            }],
            ..Default::default()
        };
        let f = LogFilter {
            kinds_selected: [true; 4],
            classes_selected: [true; 4],
            sender: "",
            receiver: "",
            within: 0,
            since: None,
            until: None,
            participants: &[],
            qs: "",
        };
        let html = season_page(&s, &[], 1, 1, 50, &f, None).0;
        assert!(
            !html.contains("<script>bad()") && !html.contains("x\" onmouseover"),
            "unescaped field"
        );
    }

    #[test]
    fn archived_season_tabs_what_it_has() {
        let names = ["Ann".to_string()];
        let filter = |participants| LogFilter {
            kinds_selected: [true; 4],
            classes_selected: [true; 4],
            sender: "",
            receiver: "",
            within: 0,
            since: None,
            until: None,
            participants,
            qs: "",
        };
        let page = |mine: bool, log: bool| {
            let s = crate::season::SeasonSummary {
                games: vec![crate::season::SeasonGame {
                    game: "ChecksFinder".into(),
                    ..Default::default()
                }],
                minesweeper: if mine {
                    vec![crate::season::MineBoard {
                        label: "Beginner".into(),
                        time: vec![("Ann".into(), 30)],
                        ..Default::default()
                    }]
                } else {
                    vec![]
                },
                ..Default::default()
            };
            let f = filter(if log { &names[..] } else { &[] });
            season_page(&s, &[], 1, 1, 50, &f, None).0
        };

        let all = page(true, true);
        let bar = r#"<div class="gtabs"><button type="button" class="gtab on" data-tab="tab-standings">Final standings</button><button type="button" class="gtab" data-tab="tab-mine">Minesweeper</button><button type="button" class="gtab" data-tab="tab-log">Activity log</button></div>"#;
        assert!(all.contains(bar), "{all}");
        let at = |needle: &str| all.find(needle).unwrap_or_else(|| panic!("{needle}"));
        assert!(at(r#"<div class="gtabpanel" id="tab-standings">"#) < at("ChecksFinder"));
        assert!(at(r#"<div class="gtabpanel" id="tab-mine" hidden>"#) < at("Beginner"));
        assert!(at(r#"<div class="gtabpanel" id="tab-log" hidden>"#) < at(r#"id="logfilter""#));
        assert!(all.contains(TABS_CSS) && all.contains(TABS_JS));
        assert!(
            all.contains("bifFitLog();"),
            "refits the log when its tab opens"
        );

        let no_mine = page(false, true);
        assert!(!no_mine.contains("tab-mine") && no_mine.contains("tab-log"));
        assert!(no_mine.contains(TABS_CSS) && no_mine.contains(TABS_JS));

        let no_log = page(true, false);
        assert!(no_log.contains("tab-mine") && !no_log.contains("tab-log"));
        assert!(!no_log.contains("bifFitLog();"));

        // Standings alone need no tabs (no "gtab" also means no TABS_CSS).
        let alone = page(false, false);
        assert!(
            !alone.contains("gtab") && !alone.contains(TABS_JS),
            "{alone}"
        );
        assert!(alone.contains("<h2>Final standings</h2>") && alone.contains("ChecksFinder"));
    }
}
