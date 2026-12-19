//! Resolve each distinct app once per refresh. Only presentation uses launcher metadata.
use freedesktop_desktop_entry::{self as xdg, DesktopEntry};
use screen_time::Report;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

#[derive(serde::Deserialize)]
pub struct App {
    id: String,
    name: String,
    icons: Vec<String>,
}

#[derive(Default)]
pub struct Catalog {
    apps: HashMap<String, App>,
    icons: HashMap<String, Vec<String>>,
}

fn installed(locales: &[String]) -> Vec<DesktopEntry> {
    let paths =
        xdg::default_paths().chain([Path::new("/usr/share/omarchy/applications").to_owned()]);
    let mut seen = HashSet::new();
    xdg::Iter::new(paths)
        .filter(|p| p.metadata().is_ok_and(|m| m.len() <= 512 * 1024))
        .filter_map(|p| DesktopEntry::from_path(p, Some(locales)).ok())
        .filter(|e| {
            seen.insert(e.id().to_owned()) && !e.hidden() && e.type_() == Some("Application")
        })
        .collect()
}

// Standalone dashboards and apps without a dock entry use the desktop entry library.
// Reject ambiguous executable names instead of attributing shared runners to one app.
fn fallback(entries: &[DesktopEntry], raw: &str, locales: &[String]) -> Option<App> {
    let raw = raw.strip_suffix(".desktop").unwrap_or(raw);
    let key = raw
        .strip_prefix("org.omarchy.")
        .map(|s| format!("omarchy-{s}"));
    let exact = entries
        .iter()
        .find(|e| e.id().eq_ignore_ascii_case(raw) || key.as_deref() == Some(e.id()));
    let entry = exact.or_else(|| {
        let id = xdg::unicase::Ascii::new(raw);
        let mut matches = entries.iter().filter(|e| e.matches_wm_class(id));
        if let Some(first) = matches.next() {
            return matches.next().is_none().then_some(first);
        }
        if matches!(
            raw,
            "env" | "flatpak" | "sh" | "bash" | "electron" | "python3" | "omarchy-launch-webapp"
        ) {
            return None;
        }
        let mut candidates = entries.iter().filter(|e| {
            !e.no_display()
                && (xdg::find_app_by_id(std::slice::from_ref(e), id).is_some()
                    || e.exec()
                        .and_then(|cmd| cmd.split_whitespace().next())
                        .and_then(|s| Path::new(s).file_name()?.to_str())
                        .is_some_and(|s| s.eq_ignore_ascii_case(raw)))
        });
        let first = candidates.next()?;
        candidates.next().is_none().then_some(first)
    })?;
    Some(App {
        id: entry.id().to_owned(),
        name: entry.name(locales)?.into_owned(),
        icons: entry.icon().map(str::to_owned).into_iter().collect(),
    })
}

impl Catalog {
    pub fn load(report: &Report) -> Self {
        let ids: Vec<_> = report
            .days
            .last()
            .into_iter()
            .flat_map(|day| &day.activity)
            .filter(|r| !r.site)
            .map(|r| r.id.as_str())
            .collect();
        let dock = crate::dock::lookup(&ids);
        let entries = std::cell::OnceCell::new();
        let locales = xdg::get_languages_from_env();
        Self::build(&ids, dock, |id| {
            fallback(entries.get_or_init(|| installed(&locales)), id, &locales)
        })
    }

    fn build(
        ids: &[&str],
        dock: Option<Vec<App>>,
        mut resolve: impl FnMut(&str) -> Option<App>,
    ) -> Self {
        let mut result = Self::default();
        let mut replies = dock.unwrap_or_default().into_iter();
        for &id in ids {
            let mut app = replies.next();
            if app.as_ref().is_none_or(|a| a.id.is_empty()) {
                app = resolve(id).or(app);
            }
            if let Some(mut app) = app {
                if app.id.is_empty() {
                    // Unmatched dock candidates originate from an untrusted window ID.
                    app.icons.retain(|s| !s.contains('/'));
                    result.icons.insert(id.to_owned(), app.icons);
                } else {
                    result
                        .icons
                        .insert(app.id.clone(), std::mem::take(&mut app.icons));
                    result.apps.insert(id.to_owned(), app);
                }
            }
        }
        result
    }

    pub fn icons(&self, id: &str) -> &[String] {
        self.icons.get(id).map(Vec::as_slice).unwrap_or_default()
    }

    // Resolve only after Chrome has been split into sites and residual app time.
    // Keep the raw history and the portable report API independent of this machine.
    pub fn apply(&self, report: &mut Report) {
        for day in &mut report.days {
            let mut rows = Vec::<screen_time::Row>::new();
            let mut positions = HashMap::new();
            for mut row in day.activity.drain(..) {
                if !row.site
                    && let Some(app) = self.apps.get(&row.id)
                {
                    if row.id != "google-chrome" && !app.name.is_empty() {
                        row.name = app.name.clone();
                    }
                    row.id.clone_from(&app.id);
                    let pos = *positions.entry(&app.id).or_insert(rows.len());
                    if pos < rows.len() {
                        rows[pos].ms += row.ms;
                        continue;
                    }
                }
                rows.push(row);
            }
            rows.sort_by_key(|r| std::cmp::Reverse(r.ms));
            day.activity = rows;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use screen_time::{Period, Row};
    fn entry(id: &str, fields: &str) -> DesktopEntry {
        DesktopEntry::from_str(
            format!("{id}.desktop"),
            &format!("[Desktop Entry]\nType=Application\n{fields}\n"),
            Some(&["fr"]),
        )
        .unwrap()
    }

    #[test]
    fn standalone_matches_local_launchers_without_guessing_shared_commands() {
        let entries = [
            entry(
                "dev.example.Paint",
                "Name=Studio\nName[fr]=Atelier\nIcon=paint-logo\nStartupWMClass=ColorStudio\nExec=/opt/studio/bin/paint-app %U",
            ),
            entry("a", "Name=First\nExec=shared"),
            entry("b", "Name=Second\nExec=shared"),
            entry("no", "Name=No\nExec=electron --foo"),
        ];
        for id in ["dev.example.paint.desktop", "COLORSTUDIO", "paint-app"] {
            let app = fallback(&entries, id, &["fr".into()]).unwrap();
            assert_eq!(app.id, "dev.example.Paint");
            assert_eq!(app.name, "Atelier");
            assert_eq!(app.icons, ["paint-logo"]);
        }
        for id in ["shared", "electron", "not-installed"] {
            assert!(fallback(&entries, id, &[]).is_none());
        }
    }

    #[test]
    fn dock_wins_and_only_misses_use_fallback() {
        let ids = [
            "org.omarchy.edit",
            "chrome-mail.example.org__compose-Default",
            "code",
            "unknown",
        ];
        let answers = [
            ("edit", "Editor", "edit-logo"),
            ("Inbox", "Inbox", "mail"),
            ("", "", "code"),
            ("", "", "/untrusted/icon.png"),
        ];
        let apps = answers.map(|(id, name, icon)| App {
            id: id.into(),
            name: name.into(),
            icons: vec![icon.into()],
        });
        let catalog = Catalog::build(&ids, Some(apps.into()), |id| {
            assert!(matches!(id, "code" | "unknown"));
            fallback(&[entry("editor", "Name=Studio\nExec=code")], id, &[])
        });
        assert_eq!(catalog.apps[ids[0]].id, "edit");
        assert_eq!(catalog.icons("edit"), ["edit-logo"]);
        assert_eq!(catalog.apps[ids[1]].id, "Inbox");
        assert_eq!(catalog.apps["code"].id, "editor");
        assert!(catalog.icons("unknown").is_empty());
    }

    #[test]
    fn presentation_preserves_site_rows_chrome_budget_and_totals() {
        let entries = [
            entry(
                "org.example.Writer",
                "Name=Writer Pro\nStartupWMClass=writing",
            ),
            entry("google-chrome", "Name=Google Chrome"),
        ];
        let catalog = Catalog::build(
            &["writing", "org.example.Writer", "google-chrome"],
            None,
            |id| fallback(&entries, id, &[]),
        );
        let row = |id: &str, name: &str, ms, site| Row {
            id: id.into(),
            name: name.into(),
            site,
            ms,
            domains: vec![],
        };
        let mut report = Report::default();
        report.days.push(Period {
            title: String::new(),
            day: String::new(),
            earlier: 0,
            total: 105,
            activity: vec![
                row("google-chrome", "Chrome · Other", 40, false),
                row("org.example.Writer", "Writer", 30, false),
                row("writing", "Writing", 20, false),
                row("writing", "Website", 15, true),
            ],
        });
        catalog.apply(&mut report);
        let rows = &report.days[0].activity;
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].name, "Writer Pro");
        assert_eq!(rows[0].ms, 50);
        assert_eq!(rows[1].name, "Chrome · Other");
        assert!(rows[2].site);
        assert_eq!(rows[2].name, "Website");
        assert_eq!(rows.iter().map(|r| r.ms).sum::<i64>(), report.days[0].total);
    }
}
