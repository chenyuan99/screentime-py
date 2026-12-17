#[cfg(feature = "desktop")]
mod icons;
#[cfg(feature = "desktop")]
mod ui;
use chrono::{DateTime, Local};
use std::{env, path::PathBuf, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let state = env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .ok_or("Set XDG_STATE_HOME to your local state directory")?;
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["--report"] | ["--report", _] | ["--bench", _, _] => {
            let now = if let Some(ts) = args.get(1) {
                DateTime::from_timestamp_millis(ts.parse()?)
                    .ok_or("Invalid time")?
                    .with_timezone(&Local)
            } else {
                Local::now()
            };
            let value = screen_time::report(&state, now)?;
            if args[0] == "--report" {
                println!("{}", serde_json::to_string(&value)?);
            } else {
                let count: usize = args[2].parse()?;
                for _ in 0..count {
                    let start = Instant::now();
                    std::hint::black_box(screen_time::report(&state, now)?);
                    println!("{}", start.elapsed().as_nanos());
                }
            }
        }
        #[cfg(feature = "desktop")]
        [] | ["--widget"] => ui::run(state, args.first().map(String::as_str)),
        #[cfg(feature = "desktop")]
        ["--frames"] if state.join(".synthetic").is_file() => ui::run(state, Some("--frames")),
        ["--help"] | ["-h"] => println!(
            "screen-time [--widget | --report [epoch_ms] | --bench epoch_ms iterations]\nDefault: open the dashboard. --report prints private activity as JSON."
        ),
        _ => return Err("Invalid arguments or desktop feature disabled. Try --help".into()),
    }
    Ok(())
}
