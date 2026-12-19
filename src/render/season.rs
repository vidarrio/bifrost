//! An archived season's summary page.

use super::*;

const FIT_LOG_ON_TAB_JS: &str = r#"<script>
document.querySelector('.gtabs').addEventListener('click',function(e){var b=e.target.closest('.gtab');if(b&&b.getAttribute('data-tab')==='tab-log')bifFitLog();});
</script>"#;

/// An archived season's detail page: final standings per game, this season's
/// frozen minesweeper leaderboards and its activity log, each on a tab.
pub fn season_page(
    s: &crate::season::SeasonSummary,
    activity: &[crate::db::ActivityRow],
    page: i64,
    pages: i64,
    rpp: i64,
    f: &LogFilter,
    admin: Option<&str>,
) -> Html<String> {
    let mut out = page_head(None);
    out.push_str(&format!(
        r#"<h1>{}</h1><div class="crumb"><a href="/">← Bifrost</a> · {} player{} · finalized {}{}</div>"#,
        esc(&s.name),
        s.player_count,
        if s.player_count == 1 { "" } else { "s" },
        fmt_date(s.finalized_at),
        // Its admin page, for those who run the season.
        admin.map_or(String::new(), |h| format!(r#" · <a href="{}">admin</a>"#, esc(h))),
    ));

    // Standings, the minesweeper leaderboards and the activity log each get a
    // tab, when there's more than one of them to show.
    let has_mine = s.minesweeper.iter().any(|m| !m.is_empty());
    // Shown whenever the season has any logged activity (participants non-empty),
    // so the filter bar + "no matches" still render under an active filter.
    let has_log = !f.participants.is_empty();
    let tabs: Vec<(&str, &str)> = [
        Some(("tab-standings", "Final standings")),
        has_mine.then_some(("tab-mine", "Minesweeper")),
        has_log.then_some(("tab-log", "Activity log")),
    ]
    .into_iter()
    .flatten()
    .collect();
    let tabbed = tabs.len() > 1;
    if tabbed {
        out.push_str(TABS_CSS);
        out.push_str(r#"<div class="gtabs">"#);
        for (i, (id, label)) in tabs.iter().enumerate() {
            let on = if i == 0 { " on" } else { "" };
            out.push_str(&format!(
                r#"<button type="button" class="gtab{on}" data-tab="{id}">{label}</button>"#
            ));
        }
        out.push_str("</div>");
    }
    let open = |out: &mut String, id: &str, title: &str| {
        if tabbed {
            let hidden = if id == "tab-standings" { "" } else { " hidden" };
            out.push_str(&format!(r#"<div class="gtabpanel" id="{id}"{hidden}>"#));
        } else {
            out.push_str(&format!("<h2>{title}</h2>"));
        }
    };
    let close = |out: &mut String| {
        if tabbed {
            out.push_str("</div>");
        }
    };

    open(&mut out, "tab-standings", "Final standings");
    if s.games.is_empty() {
        out.push_str(r#"<div class="empty">No games recorded.</div>"#);
    } else {
        out.push_str(r#"<div class="grid">"#);
        for g in &s.games {
            out.push_str(&format!(
                r#"<div class="slot {}"><span class="st">{}</span><div class="game">{}</div>
<div class="meta">{} / {} checks · {}%</div><div class="seat"><span class="who">{}</span></div></div>"#,
                esc(&g.status),
                esc(&g.label),
                esc(&g.game),
                g.checks,
                g.total,
                g.pct,
                esc(&g.players.join(" & ")),
            ));
        }
        out.push_str("</div>");
    }
    close(&mut out);

    if has_mine {
        open(&mut out, "tab-mine", "Minesweeper (this season)");
        out.push_str(super::mine::LB_STYLE);
        for m in &s.minesweeper {
            if m.is_empty() {
                continue;
            }
            out.push_str(r#"<div class="lbview">"#);
            out.push_str(&mine_leaderboard_html(&m.label, &m.time, &m.rate, 5));
            out.push_str("</div>");
        }
        close(&mut out);
    }

    // Season activity log, replayed with "x ago" frozen to the season-end time.
    if has_log {
        open(&mut out, "tab-log", "Activity log");
        render_log_section(
            &mut out,
            "season",
            activity,
            page,
            pages,
            rpp,
            Some(s.finalized_at),
            f,
            false,
        );
        close(&mut out);
    }
    if tabbed {
        out.push_str(TABS_JS);
        // The log's rows measure nothing while its tab is hidden, so fit its
        // page size to the window when the tab opens (on load, the hash has
        // already opened it by the time `bifFitLog` runs).
        // After `TABS_JS`, so its click handler runs second: the tab script
        // has shown the panel and written `#tab-log` by then, and the refit's
        // reload keeps that hash.
        if has_log {
            out.push_str(FIT_LOG_ON_TAB_JS);
        }
    }

    out.push_str("</main></body></html>");
    Html(out)
}

pub fn conn_line(snap: &BoardSnapshot) -> String {
    let mut s = String::new();
    if snap.connected {
        s.push_str(r#"<span class="dot on"></span>connected"#);
    } else {
        s.push_str(r#"<span class="dot off"></span>waiting for the server…"#);
    }
    if let Some(seed) = &snap.seed {
        s.push_str(&format!(" · seed {}", esc(seed)));
    }
    s
}
