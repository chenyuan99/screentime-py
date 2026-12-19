//! Local launcher metadata for the UI. Never execute a desktop entry.
use freedesktop_desktop_entry::{self as xdg, DesktopEntry};
use screen_time::Report;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

struct App {
    name: String,
    icon: Option<String>,
}

#[derive(Default)]
pub struct Catalog {
    apps: HashMap<String, App>,
    // Tied aliases are deliberately unresolved (e.g. two launchers running Electron).
    aliases: HashMap<String, (u8, Option<String>)>,
}

// Chrome creates different window classes for different paths in the same web app.
fn chrome_host(class: &str) -> Option<&str> {
    let (host, _) = class.strip_prefix("chrome-")?.split_once("__")?;
    (!host.is_empty()).then_some(host)
}

impl Catalog {
    pub fn load() -> Self {
        let locales = xdg::get_languages_from_env();
        let paths =
            xdg::default_paths().chain([Path::new("/usr/share/omarchy/applications").to_owned()]);
        let entries = xdg::Iter::new(paths)
            .filter(|p| p.metadata().is_ok_and(|m| m.len() <= 512 * 1024))
            .filter_map(|p| DesktopEntry::from_path(p, Some(&locales)).ok());
        Self::build(entries, &locales)
    }

    fn build(entries: impl IntoIterator<Item = DesktopEntry>, locales: &[String]) -> Self {
        let mut catalog = Self::default();
        let mut seen = HashSet::new();
        for entry in entries {
            let id = entry.id();
            // XDG user overrides, including Hidden=true, shadow system entries.
            if !seen.insert(id.to_owned()) || entry.hidden() || entry.type_() != Some("Application")
            {
                continue;
            }
            let Some(name) = entry.name(locales) else {
                continue;
            };
            let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
            if name.is_empty() || name.chars().count() > 128 {
                continue;
            }
            catalog.alias(id, id, 5);
            if let Some(class) = entry.startup_wm_class() {
                catalog.alias(class, id, 4);
                if let Some(host) = chrome_host(class) {
                    catalog.alias(&format!("chrome-{host}__"), id, 1);
                }
            }
            if !entry.no_display() {
                catalog.alias(&name, id, 3);
                for arg in entry.exec().unwrap_or_default().split_whitespace() {
                    if let Some(class) = arg.strip_prefix("--app-id=") {
                        catalog.alias(class, id, 4);
                    }
                }
                if let Some(bin) = entry
                    .exec()
                    .and_then(|cmd| cmd.split_whitespace().next())
                    .and_then(|arg| Path::new(arg.trim_matches('"')).file_name()?.to_str())
                {
                    if !matches!(
                        bin,
                        "env"
                            | "flatpak"
                            | "sh"
                            | "bash"
                            | "electron"
                            | "python3"
                            | "omarchy-launch-webapp"
                    ) {
                        catalog.alias(bin, id, 2);
                        if entry.terminal() {
                            catalog.alias(&format!("org.omarchy.{bin}"), id, 3);
                        }
                    }
                }
                if let Some((_, tail)) = id.rsplit_once('.') {
                    catalog.alias(tail, id, 1);
                }
            }
            catalog.apps.insert(
                id.to_owned(),
                App {
                    name,
                    icon: entry.icon().map(str::to_owned),
                },
            );
        }
        catalog
    }

    fn alias(&mut self, key: &str, id: &str, priority: u8) {
        let key = key.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        let (score, target) = self.aliases.entry(key).or_default();
        if priority > *score {
            *score = priority;
            *target = Some(id.to_owned());
        } else if priority == *score && target.as_deref() != Some(id) {
            *target = None;
        }
    }

    fn resolve(&self, raw: &str) -> Option<&str> {
        let key = raw.to_ascii_lowercase();
        let key = key.strip_suffix(".desktop").unwrap_or(&key);
        if let Some((_, target)) = self.aliases.get(key) {
            return target.as_deref();
        }
        if let Some(suffix) = key.strip_prefix("org.omarchy.") {
            return self.aliases.get(&format!("omarchy-{suffix}"))?.1.as_deref();
        }
        let host = chrome_host(key)?;
        self.aliases.get(&format!("chrome-{host}__"))?.1.as_deref()
    }

    pub fn icon(&self, id: &str) -> Option<&str> {
        self.apps.get(id)?.icon.as_deref()
    }

    // Resolve only after Chrome has been split into sites and residual app time.
    // Keep the raw history and the portable report API independent of this machine.
    pub fn apply(&self, report: &mut Report) {
        for day in &mut report.days {
            let mut rows = Vec::<screen_time::Row>::new();
            let mut positions = HashMap::new();
            for mut row in day.activity.drain(..) {
                if !row.site
                    && let Some(id) = self.resolve(&row.id)
                {
                    if row.id != "google-chrome" {
                        row.name = self.apps[id].name.clone();
                    }
                    row.id = id.to_owned();
                    let pos = *positions.entry(id).or_insert(rows.len());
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
    fn desktop_ids_classes_commands_and_localized_names() {
        let catalog = Catalog::build(
            [
                entry(
                    "dev.example.Paint",
                    "Name=Studio\nName[fr]=Atelier\nIcon=paint-logo\nStartupWMClass=ColorStudio\nExec=/opt/studio/bin/paint-app %U",
                ),
                entry("omarchy-terminal", "Name=Terminal"),
                entry("edit", "Name=Editor\nExec=edit %F\nTerminal=true"),
                entry("work", "Name=Work\nExec=term --app-id=work-ui"),
                entry(
                    "Inbox",
                    "Name=Inbox\nStartupWMClass=chrome-mail.example.org__-Default",
                ),
            ],
            &["fr".into()],
        );
        for id in [
            "dev.example.paint.desktop",
            "COLORSTUDIO",
            "paint-app",
            "paint",
            "Atelier",
        ] {
            assert_eq!(catalog.resolve(id), Some("dev.example.Paint"));
        }
        assert_eq!(catalog.icon("dev.example.Paint"), Some("paint-logo"));
        assert_eq!(
            catalog.resolve("org.omarchy.terminal"),
            Some("omarchy-terminal")
        );
        assert_eq!(catalog.resolve("org.omarchy.edit"), Some("edit"));
        assert_eq!(catalog.resolve("work-ui"), Some("work"));
        assert_eq!(
            catalog.resolve("chrome-mail.example.org__compose-Default"),
            Some("Inbox")
        );
        assert_eq!(catalog.resolve("chrome-other.example.org__-Default"), None);
    }

    #[test]
    fn user_entries_shadow_system_and_ambiguous_aliases_are_skipped() {
        let catalog = Catalog::build(
            [
                entry("a", "Name=User\nExec=shared"),
                entry("a", "Name=System\nStartupWMClass=old"),
                entry("b", "Name=Other\nExec=shared"),
                entry("gone", "Name=Hidden\nHidden=true"),
                entry("gone", "Name=Visible"),
                entry("no", "Name=No\nExec=electron --foo"),
            ],
            &[],
        );
        assert_eq!(catalog.apps["a"].name, "User");
        for id in ["gone", "old", "shared", "electron", "not-installed"] {
            assert!(catalog.resolve(id).is_none());
        }
    }

    #[test]
    fn presentation_preserves_site_rows_chrome_budget_and_totals() {
        let catalog = Catalog::build(
            [
                entry(
                    "org.example.Writer",
                    "Name=Writer Pro\nStartupWMClass=writing",
                ),
                entry("google-chrome", "Name=Google Chrome"),
            ],
            &[],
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
