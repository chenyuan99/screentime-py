//! Resolve only local icons, on the background executor.
use crate::apps::Catalog;
use gpui::{Image, ImageFormat};
use rusqlite::{Connection, OpenFlags};
use screen_time::{Report, Row};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

#[derive(Default)]
pub struct Icons {
    apps: HashMap<String, Arc<Image>>,
    sites: HashMap<String, Arc<Image>>,
}
fn png(data: Vec<u8>, max_dimension: u32) -> Option<Arc<Image>> {
    if !data.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") || data.len() < 33 || data.len() > 262144
    {
        return None;
    }
    for dim in [&data[16..20], &data[20..24]] {
        if !(1..=max_dimension).contains(&u32::from_be_bytes(dim.try_into().ok()?)) {
            return None;
        }
    }
    Some(Arc::new(Image::from_bytes(ImageFormat::Png, data)))
}
fn cache() -> Option<Connection> {
    let path = crate::chrome::profile()?.join("Favicons");
    if !path.is_file() {
        return None;
    }
    let s = path
        .to_str()?
        .replace('%', "%25")
        .replace('?', "%3F")
        .replace('#', "%23");
    let db = Connection::open_with_flags(
        format!("file:{s}?immutable=1"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .ok()?;
    db.busy_timeout(Duration::ZERO).ok()?;
    db.execute_batch("PRAGMA trusted_schema=OFF;").ok()?;
    Some(db)
}

fn favicon(db: &Connection, host: &str) -> Option<Arc<Image>> {
    if !host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
    {
        return None;
    }
    let mut query=db.prepare_cached("SELECT image_data FROM favicon_bitmaps WHERE icon_id IN
        (SELECT DISTINCT icon_id FROM icon_mapping WHERE page_url>=?1 AND page_url<?2 LIMIT 32)
        AND width BETWEEN 12 AND 256 AND height BETWEEN 12 AND 256 AND length(image_data) BETWEEN 33 AND 65536
        ORDER BY (width >= 32) DESC, last_updated DESC, abs(width-32) LIMIT 4").ok()?;
    for scheme in ["https", "http"] {
        let prefix = format!("{scheme}://{host}");
        let mut rows = query
            .query([format!("{prefix}/"), format!("{prefix}0")])
            .ok()?;
        while let Some(row) = rows.next().ok()? {
            if let Some(icon) = png(row.get(0).ok()?, 256) {
                return Some(icon);
            }
        }
    }
    None
}
fn read_icon(path: &Path) -> Option<Arc<Image>> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(ext.as_str(), "png" | "svg") {
        return None;
    }
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.len() > 262144 {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    match ext.as_str() {
        "png" => png(data, 1024),
        "svg" if std::str::from_utf8(&data).ok()?.contains("<svg") => {
            Some(Arc::new(Image::from_bytes(ImageFormat::Svg, data)))
        }
        _ => None,
    }
}

fn local(roots: &[PathBuf], id: &str) -> Option<Arc<Image>> {
    // App IDs come from focus history. Only launcher metadata may give absolute paths.
    if id.is_empty() || id.len() > 255 || id.contains(['/', '\0']) || id == "." || id == ".." {
        return None;
    }
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    let id = id
        .strip_suffix(".png")
        .or_else(|| id.strip_suffix(".svg"))
        .unwrap_or(id);
    // Prefer packaged color icons over recolored theme variants.
    for size in [48, 64, 32, 128, 256, 512, 96, 24, 16] {
        let name = format!("icons/hicolor/{size}x{size}/apps/{id}.png");
        if let Some(icon) = roots.iter().find_map(|dir| read_icon(&dir.join(&name))) {
            return Some(icon);
        }
    }
    for dir in roots {
        for file in [
            format!("icons/hicolor/scalable/apps/{id}.svg"),
            format!("pixmaps/{id}.png"),
            format!("pixmaps/{id}.svg"),
            format!("icons/AdwaitaLegacy/48x48/legacy/{id}.png"),
        ] {
            if let Some(icon) = read_icon(&dir.join(file)) {
                return Some(icon);
            }
        }
    }
    None
}

// Omarchy uses its own icon for unregistered terminal tools. Arch installs
// Electron as electron<VERSION>.png, while generic windows only say "electron".
fn fallback(roots: &[PathBuf], id: &str) -> Option<Arc<Image>> {
    if let Some(cmd) = id.strip_prefix("org.omarchy.") {
        return local(roots, cmd).or_else(|| local(roots, "omarchy"));
    }
    if id.eq_ignore_ascii_case("electron") {
        for dir in roots {
            let files = std::fs::read_dir(dir.join("pixmaps"))
                .into_iter()
                .flatten()
                .flatten();
            let path = files
                .filter_map(|entry| {
                    let path = entry.path();
                    let version = path
                        .file_name()?
                        .to_str()?
                        .strip_prefix("electron")?
                        .strip_suffix(".png")?
                        .parse::<u32>()
                        .ok()?;
                    Some((version, path))
                })
                .max_by_key(|(version, _)| *version);
            if let Some(icon) = path.and_then(|(_, p)| read_icon(&p)) {
                return Some(icon);
            }
        }
    }
    None
}

fn launcher_icon(roots: &[PathBuf], name: &str) -> Option<Arc<Image>> {
    let path = Path::new(name);
    if path.is_absolute() {
        read_icon(path)
    } else {
        local(roots, name)
    }
}

impl Icons {
    pub fn get(&self, row: &Row) -> Option<Arc<Image>> {
        (if row.site { &self.sites } else { &self.apps })
            .get(&row.id)
            .cloned()
    }
    pub fn load(report: &Report, apps: &Catalog, compact: bool) -> Self {
        let mut icons = Self::default();
        let roots: Vec<_> = freedesktop_desktop_entry::default_paths()
            .filter_map(|p| p.parent().map(Path::to_owned))
            .collect();
        let db = if compact { None } else { cache() };
        let rows = if compact {
            &report.days[6].activity
        } else {
            &report.days[7].activity
        };
        for (index, row) in rows.iter().enumerate() {
            if compact && index >= 3 {
                break;
            }
            if row.site {
                if compact || index >= 160 {
                    continue;
                }
                let cached = db
                    .as_ref()
                    .and_then(|db| row.domains.iter().find_map(|d| favicon(db, d)));
                let icon = cached.or_else(|| match row.id.as_str() {
                    "youtube.com" => local(&roots, "youtube"),
                    "music.youtube.com" => local(&roots, "youtube-music"),
                    _ => None,
                });
                if let Some(image) = icon {
                    icons.sites.insert(row.id.clone(), image);
                }
            } else if let Some(image) = apps
                .icon(&row.id)
                .and_then(|name| launcher_icon(&roots, name))
                .or_else(|| local(&roots, &row.id))
                .or_else(|| fallback(&roots, &row.id))
            {
                icons.apps.insert(row.id.clone(), image);
            }
        }
        icons
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_icon_and_safe_fallbacks() {
        let root = std::env::temp_dir().join(format!("screen-time-icons-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let folder = root.join("icons/hicolor/scalable/apps");
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("sample.svg");
        std::fs::write(
            &file,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"/>"#,
        )
        .unwrap();
        let roots = std::slice::from_ref(&root);
        let path = file.to_str().unwrap();
        assert!(local(roots, "sample").is_some());
        assert!(launcher_icon(roots, path).is_some());
        assert!(local(roots, path).is_none());
        assert!(local(roots, "../apps/sample").is_none());
        assert!(launcher_icon(roots, "https://example.org/sample.svg").is_none());
        std::fs::write(&file, vec![0u8; 262145]).unwrap();
        assert!(launcher_icon(roots, path).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}
