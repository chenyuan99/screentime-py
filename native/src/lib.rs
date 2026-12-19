//! Read the same local state as the QuickShell widget. All accounting uses milliseconds.
use chrono::{DateTime, Local, NaiveDate, TimeZone, Timelike};
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{self, Read},
    path::Path,
    sync::LazyLock,
};

type Counts = IndexMap<String, i64>;
type Span = (i64, i64, String);

#[derive(Default, Serialize)]
pub struct Report {
    pub hours: [i64; 24],
    pub days: Vec<Period>, // oldest first, then the combined week
    pub hour: usize,
}
#[derive(Serialize)]
pub struct Period {
    pub title: String,
    pub day: String,
    pub total: i64,
    pub earlier: i64,
    pub activity: Vec<Row>,
}
#[derive(Serialize)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub ms: i64,
    pub site: bool,
    pub domains: Vec<String>,
}
#[derive(Default)]
struct Usage {
    apps: Counts,
    sites: Counts,
    domains: IndexMap<String, Vec<String>>,
    earlier: i64,
}
fn add(c: &mut Counts, key: &str, n: i64) {
    if n > 0 {
        *c.entry(key.into()).or_default() += n;
    }
}
fn json(path: &Path) -> io::Result<Value> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Ok(Value::Object(Default::default()));
        }
        Err(e) => return Err(e),
    };
    const LIMIT: usize = 8 * 1024 * 1024;
    let mut buf = Vec::new();
    file.take(LIMIT as u64 + 1).read_to_end(&mut buf)?;
    if buf.len() > LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let value: Value = serde_json::from_slice(&buf)?;
    if !value.is_object() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(value)
}

fn spans(dir: &Path, date: NaiveDate) -> io::Result<Vec<Span>> {
    let record = json(&dir.join(format!("{date}.json")))?;
    if record.as_object().is_some_and(|o| o.is_empty()) {
        return Ok(vec![]);
    }
    if record["date"] != date.to_string() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let items = record["spans"]
        .as_array()
        .ok_or(io::ErrorKind::InvalidData)?;
    Ok(items
        .iter()
        .take(20000)
        .filter_map(|row| {
            let [app, start, end] = row.as_array()?.as_slice() else {
                return None;
            };
            let (app, start, end) = (app.as_str()?.trim(), start.as_i64()?, end.as_i64()?);
            (!app.is_empty() && start > 0 && start < end)
                .then(|| (start, end, app.chars().take(256).collect()))
        })
        .collect())
}

fn site_key(host: &str) -> &str {
    match host {
        "www.youtube.com"
        | "m.youtube.com"
        | "youtu.be"
        | "www.youtu.be"
        | "youtube-nocookie.com"
        | "www.youtube-nocookie.com" => "youtube.com",
        h if h.matches('.').count() >= 2 => h.strip_prefix("www.").unwrap_or(h),
        h => h,
    }
}
fn web_app(id: &str) -> Option<&str> {
    let (host, rest) = id.strip_prefix("chrome-")?.split_once("__")?;
    let profile = rest.rsplit_once('-')?.1;
    let number = profile
        .strip_prefix("profile_")
        .or_else(|| profile.strip_prefix("profile "));
    let valid = profile == "default"
        || number.is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
    (valid
        && !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-".contains(&b)))
    .then(|| site_key(host))
}
fn allocate(apps: Counts, web: &Value) -> Usage {
    let mut usage = Usage::default();
    let mut remaining = Counts::new();
    for (host, v) in web.as_object().into_iter().flatten() {
        let Some(ms) = v.as_i64().filter(|&ms| ms > 0) else {
            continue;
        };
        if host.is_empty() || host.chars().count() > 253 {
            continue;
        }
        let key = site_key(host);
        // Bound impossible per-host totals before adding untrusted local data.
        add(&mut remaining, key, ms.min(172_800_000));
        usage
            .domains
            .entry(key.into())
            .or_default()
            .push(host.clone());
    }
    let mut chrome = 0;
    for (app, ms) in apps {
        let lower = app.to_ascii_lowercase();
        let id = lower.strip_suffix(".desktop").unwrap_or(&lower);
        if matches!(
            id,
            "google-chrome"
                | "google-chrome-stable"
                | "com.google.chrome"
                | "chrome"
                | "chrome.exe"
        ) {
            chrome += ms;
        } else if matches!(id, "md.obsidian.obsidian" | "obsidian") {
            // The Wayland class differs from the desktop entry and icon name.
            add(&mut usage.apps, "obsidian", ms);
        } else if let Some(key) = web_app(id).filter(|key| remaining.contains_key(*key)) {
            add(&mut usage.sites, key, ms);
            remaining[key] = (remaining[key] - ms).max(0);
        } else {
            add(&mut usage.apps, &app, ms);
        }
    }
    let requested = remaining.values().sum::<i64>();
    if requested <= chrome {
        for (host, ms) in remaining {
            add(&mut usage.sites, &host, ms);
        }
        add(&mut usage.apps, "google-chrome", chrome - requested);
    } else if chrome > 0 {
        // Stable largest-remainder allocation matches the Python implementation on ties.
        let mut spare = chrome;
        let mut fractions = Vec::new();
        for (host, ms) in remaining {
            let product = ms as i128 * chrome as i128;
            let share = (product / requested as i128) as i64;
            add(&mut usage.sites, &host, share);
            spare -= share;
            fractions.push((product % requested as i128, host));
        }
        fractions.sort_by_key(|(r, _)| -*r);
        for (_, host) in fractions.into_iter().take(spare as usize) {
            add(&mut usage.sites, &host, 1);
        }
    }
    usage
}

static NAMES: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let mut names: HashMap<String, String> =
        serde_json::from_str(include_str!("../../widgets/brand-names.json")).unwrap();
    names.extend(
        serde_json::from_str::<HashMap<String, String>>(include_str!("products.json")).unwrap(),
    );
    names
});
fn capital(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().to_string() + chars.as_str())
        .unwrap_or_default()
}
fn friendly(part: &str) -> String {
    NAMES
        .get(&part.replace('-', ""))
        .cloned()
        .unwrap_or_else(|| part.split('-').map(capital).collect::<Vec<_>>().join(" "))
}
fn website(host: &str) -> String {
    match host {
        "youtube.com" => return "YouTube".into(),
        "music.youtube.com" => return "YT Music".into(),
        _ => {}
    }
    if let Some(name) = NAMES.get(host) {
        return name.clone();
    }
    if !host.contains('.')
        || host.contains("xn--")
        || host.parse::<std::net::IpAddr>().is_ok()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
    {
        return host.into();
    }
    let parts: Vec<_> = host.split('.').collect();
    let n = parts.len();
    let base = if n >= 3
        && parts[n - 1].len() == 2
        && matches!(
            parts[n - 2],
            "ac" | "co" | "com" | "edu" | "gov" | "net" | "org"
        ) {
        n - 3
    } else {
        n - 2
    };
    let mut name = friendly(parts[base]);
    if base > 0 {
        name.push_str(" · ");
        name.push_str(
            &parts[..base]
                .iter()
                .map(|part| friendly(part))
                .collect::<Vec<_>>()
                .join(" / "),
        );
    }
    name
}
fn label(app: &str) -> String {
    let mut name = app.strip_suffix(".desktop").unwrap_or(app);
    if ["org.", "com.", "io.", "net."]
        .iter()
        .any(|p| name.starts_with(p))
    {
        name = name
            .rsplit('.')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(name);
    }
    capital(&name.split_whitespace().collect::<Vec<_>>().join(" "))
        .chars()
        .take(80)
        .collect()
}
impl Usage {
    fn merge(&mut self, other: &Self) {
        self.earlier += other.earlier;
        for (k, &ms) in &other.apps {
            add(&mut self.apps, k, ms);
        }
        for (k, &ms) in &other.sites {
            add(&mut self.sites, k, ms);
        }
        for (k, hosts) in &other.domains {
            self.domains
                .entry(k.clone())
                .or_default()
                .extend_from_slice(hosts);
        }
    }
    fn period(self, date: Option<NaiveDate>) -> Period {
        let mut activity = Vec::new();
        for (id, ms) in self.apps {
            let name = if id == "google-chrome" {
                if self.sites.is_empty() {
                    "Google Chrome"
                } else {
                    "Chrome · Other"
                }
                .into()
            } else {
                label(&id)
            };
            activity.push(Row {
                id,
                name,
                ms,
                site: false,
                domains: vec![],
            });
        }
        for (id, hosts) in self.domains {
            if let Some(&ms) = self.sites.get(&id) {
                let mut domains = hosts;
                domains.sort();
                domains.dedup();
                activity.push(Row {
                    name: website(&id),
                    id,
                    ms,
                    site: true,
                    domains,
                });
            }
        }
        activity.sort_by_key(|r| -r.ms);
        Period {
            title: date
                .map(|d| d.format("%a, %b %-d").to_string())
                .unwrap_or_else(|| "Last 7 days".into()),
            day: date
                .map(|d| d.format("%a").to_string())
                .unwrap_or_else(|| "7 days".into()),
            total: activity.iter().map(|r| r.ms).sum::<i64>() + self.earlier,
            activity,
            earlier: self.earlier,
        }
    }
}
fn midnight(date: NaiveDate) -> io::Result<i64> {
    // Use local midnights independently, including clock changes at midnight.
    let start = date.and_hms_opt(0, 0, 0).unwrap();
    (0..=1440)
        .find_map(|m| {
            Local
                .from_local_datetime(&(start + chrono::Duration::minutes(m)))
                .earliest()
        })
        .map(|t| t.timestamp_millis())
        .ok_or(io::ErrorKind::InvalidData.into())
}
pub fn report(root: &Path, now: DateTime<Local>) -> io::Result<Report> {
    let dir = root.join("omarchy/screen-time");
    let state = root.join("screentime-py");
    let old = json(&state.join("before-tracking.json"))?;
    let baseline = old["hours"].as_array().filter(|h| {
        h.len() == 24
            && h.iter()
                .all(|v| v.as_i64().is_some_and(|n| (0..=7200).contains(&n)))
    });
    let today = now.date_naive();
    let mut date = today - chrono::Days::new(6);
    let mut carry = spans(&dir, date.pred_opt().unwrap())?;
    let mut result = Report {
        hour: now.hour() as usize,
        ..Default::default()
    };
    let mut week = Usage::default();
    for _ in 0..7 {
        let mut cursor = midnight(date)?;
        let next = date.succ_opt().unwrap();
        let hi = midnight(next)?.min(now.timestamp_millis());
        let rows = spans(&dir, date)?;
        let mut apps = Counts::new();
        let mut events: Vec<_> = carry.iter().chain(&rows).collect();
        events.sort_unstable();
        for &(start, end, ref app) in events {
            let mut start = start.max(cursor);
            let end = end.min(hi);
            if start >= end {
                continue;
            }
            cursor = end;
            add(&mut apps, app, end - start);
            if date == today {
                while start < end {
                    let local = Local.timestamp_millis_opt(start).unwrap();
                    let elapsed =
                        (local.minute() * 60 + local.second()) as i64 * 1000 + start % 1000;
                    let stop = (start + 3600000 - elapsed).min(end);
                    result.hours[local.hour() as usize] += stop - start;
                    start = stop;
                }
            }
        }
        carry = rows;
        let web = json(&state.join(format!("websites/{date}.json")))?;
        let mut usage = allocate(apps, &web);
        if let Some(values) = baseline.filter(|_| old["day"] == date.to_string()) {
            for (i, v) in values.iter().enumerate() {
                let ms = v.as_i64().unwrap() * 1000;
                usage.earlier += ms;
                if date == today {
                    result.hours[i] += ms;
                }
            }
        }
        week.merge(&usage);
        result.days.push(usage.period(Some(date)));
        date = next;
    }
    result.days.push(week.period(None));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn obsidian_window_and_desktop_ids_share_one_row() {
        let apps = Counts::from([
            ("md.obsidian.Obsidian".into(), 1000),
            ("Md.obsidian.Obsidian.desktop".into(), 2000),
            ("obsidian".into(), 3000),
        ]);
        let period = allocate(apps, &json!({})).period(None);
        assert_eq!(period.activity.len(), 1);
        let row = &period.activity[0];
        assert_eq!(row.id, "obsidian");
        assert_eq!(row.name, "Obsidian");
        assert_eq!(row.ms, 6000);
        assert!(!row.site);
    }

    #[test]
    fn largest_remainder_is_exact() {
        let apps = Counts::from([("Chrome.exe".into(), 7)]);
        let result = allocate(apps, &json!({"a.test":5000,"b.test":3000,"c.test":2000}));
        assert_eq!(
            result.sites.values().copied().collect::<Vec<_>>(),
            vec![4, 2, 1]
        );
        assert!(result.apps.is_empty());
    }
    #[test]
    fn web_apps_only_offset_matching_hosts() {
        let apps = Counts::from([
            ("chrome-www.a.test__-Default".into(), 8000),
            ("google-chrome".into(), 10000),
            ("firefox".into(), 2000),
        ]);
        let result = allocate(apps, &json!({"a.test":6000,"b.test":2000}));
        assert_eq!(result.sites["a.test"], 8000);
        assert_eq!(result.sites["b.test"], 2000);
        assert_eq!(result.apps["google-chrome"], 8000);
        assert_eq!(result.apps["firefox"], 2000);
    }
    #[test]
    fn no_cross_day_borrowing() {
        let mut week = Usage::default();
        week.merge(&allocate(Counts::new(), &json!({"x.test":10})));
        week.merge(&allocate(Counts::from([("chrome".into(), 10)]), &json!({})));
        assert!(week.sites.is_empty());
        assert_eq!(week.apps["google-chrome"], 10);
    }
    #[test]
    fn app_identity() {
        assert_eq!(website(site_key("youtu.be")), "YouTube");
        assert_eq!(website(site_key("music.youtube.com")), "YT Music");
        assert_eq!(website(site_key("www.github.com")), "GitHub");
        assert_eq!(website("mail.google.com"), "Gmail");
        assert_eq!(website("new-app.co.uk"), "New App");
        assert_eq!(website("127.0.0.1"), "127.0.0.1");
    }
}
