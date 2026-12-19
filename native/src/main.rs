#[cfg(feature = "desktop")]
mod apps;
#[cfg(feature = "desktop")]
mod chrome;
#[cfg(feature = "desktop")]
mod dock;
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
        [] => ui::run(state, ui::Mode::Dashboard),
        #[cfg(feature = "desktop")]
        ["--widget"] | ["--widget", "--slot", _, _, _] => {
            let mode = if let [_, _, top, right, scale] = args.as_slice() {
                let scale = scale.parse::<f32>()?;
                let top = top.parse::<u32>()?;
                let right = right.parse::<u32>()?;
                if !(0.1..=2.).contains(&scale) || top > 65535 || right > 65535 {
                    return Err("Invalid widget position or scale".into());
                }
                ui::Mode::Slot { top, right, scale }
            } else {
                ui::Mode::Card
            };
            let runtime = PathBuf::from(
                env::var_os("XDG_RUNTIME_DIR").ok_or("Missing Wayland runtime directory")?,
            );
            let lock = std::fs::File::options()
                .create(true)
                .write(true)
                .truncate(false)
                .open(runtime.join("screentime-gpui.lock"))?;
            match lock.try_lock() {
                Ok(()) => ui::run(state, mode),
                Err(std::fs::TryLockError::WouldBlock) => {
                    eprintln!("Screen Time card is already running")
                }
                Err(e) => return Err(e.into()),
            }
        }
        #[cfg(feature = "desktop")]
        ["--frames"] if state.join(".synthetic").is_file() => ui::run(state, ui::Mode::Frames),
        ["--help"] | ["-h"] => println!(
            "screen-time [--widget [--slot TOP RIGHT SCALE] | --report [epoch_ms] | --bench epoch_ms iterations]\nDefault: open the dashboard. --report prints private activity as JSON."
        ),
        _ => return Err("Invalid arguments or desktop feature disabled. Try --help".into()),
    }
    Ok(())
}
