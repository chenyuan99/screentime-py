//! Local default-profile integration. Never read StayFocusd storage or History.
use std::{env, path::PathBuf, process::Command};

const STAYFOCUSD: &str = "laankejkbhbdhmipfmgcngdelahlfoji";

pub fn profile() -> Option<PathBuf> {
    let config = env::var_os("XDG_CONFIG_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(config.join("google-chrome/Default"))
}

pub fn has_stayfocusd() -> bool {
    let Some(profile) = profile() else {
        return false;
    };
    let Ok(versions) = profile.join("Extensions").join(STAYFOCUSD).read_dir() else {
        return false;
    };
    versions
        .flatten()
        .any(|v| v.path().join("options.html").is_file())
        && env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .any(|dir| dir.join("google-chrome-stable").is_file())
}

pub fn shortcut(profile: bool) -> Command {
    let page = if profile { "profile" } else { "" };
    let mut command = Command::new("google-chrome-stable");
    command.arg("--profile-directory=Default").arg(format!(
        "chrome-extension://{STAYFOCUSD}/options.html#/{page}"
    ));
    command
}

#[cfg(test)]
mod tests {
    #[test]
    fn shortcuts_open_only_the_extension() {
        for (profile, suffix) in [(false, ""), (true, "profile")] {
            let cmd = super::shortcut(profile);
            let args: Vec<_> = cmd.get_args().collect();
            assert_eq!(args.len(), 2);
            assert_eq!(args[0], "--profile-directory=Default");
            assert_eq!(
                args[1].to_str().unwrap(),
                format!(
                    "chrome-extension://{}/options.html#/{suffix}",
                    super::STAYFOCUSD
                )
            );
        }
    }
}
