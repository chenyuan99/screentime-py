//! Resolve only local icons, on the background executor.
use gpui::{Image, ImageFormat};
use rusqlite::{Connection, OpenFlags};
use screen_time::{Report, Row};
use std::{
    collections::HashMap,
    env,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

#[derive(Default)]
pub struct Icons {
    apps: HashMap<String, Arc<Image>>,
    sites: HashMap<String, Arc<Image>>,
}
fn png(data: Vec<u8>) -> Option<Arc<Image>> {
    if !data.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") || data.len() < 33 || data.len() > 262144
    {
        return None;
    }
    for dim in [&data[16..20], &data[20..24]] {
        if !(1..=256).contains(&u32::from_be_bytes(dim.try_into().ok()?)) {
            return None;
        }
    }
    Some(Arc::new(Image::from_bytes(ImageFormat::Png, data)))
}
fn cache() -> Option<Connection> {
    let config = env::var_os("XDG_CONFIG_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    let path = config.join("google-chrome/Default/Favicons");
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
            if let Some(icon) = png(row.get(0).ok()?) {
                return Some(icon);
            }
        }
    }
    None
}
fn local(id: &str) -> Option<Arc<Image>> {
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return None;
    }
    for size in [48, 64, 32, 128, 256] {
        let path =
            Path::new("/usr/share/icons/hicolor").join(format!("{size}x{size}/apps/{id}.png"));
        if let Ok(data) = std::fs::read(path) {
            return png(data);
        }
    }
    let svg = Path::new("/usr/share/icons/hicolor/scalable/apps").join(format!("{id}.svg"));
    let data = std::fs::read(svg).ok()?;
    (data.len() <= 262144).then(|| Arc::new(Image::from_bytes(ImageFormat::Svg, data)))
}
impl Icons {
    pub fn get(&self, row: &Row) -> Option<Arc<Image>> {
        (if row.site { &self.sites } else { &self.apps })
            .get(&row.id)
            .cloned()
    }
    pub fn load(report: &Report) -> Self {
        let mut icons = Self::default();
        let db = cache();
        for row in report.days[7].activity.iter().take(160) {
            if row.site {
                let cached = db
                    .as_ref()
                    .and_then(|db| row.domains.iter().find_map(|d| favicon(db, d)));
                let icon = cached.or_else(|| match row.id.as_str() {
                    "youtube.com" => local("youtube"),
                    "music.youtube.com" => local("youtube-music"),
                    _ => None,
                });
                if let Some(image) = icon {
                    icons.sites.insert(row.id.clone(), image);
                }
            } else if let Some(image) = local(&row.id) {
                icons.apps.insert(row.id.clone(), image);
            }
        }
        icons
    }
}
