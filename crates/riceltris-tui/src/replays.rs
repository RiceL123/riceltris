//! Replay files: every finished round is saved to
//! `$XDG_DATA_HOME/riceltris/replays/` (default `~/.local/share/...`) as a
//! `.rrp` text file (see `riceltris_core::replay`).

use std::path::{Path, PathBuf};

use riceltris_core::replay::Replay;
use riceltris_core::Game;

/// Oldest replays beyond this many are deleted.
const KEEP: usize = 200;

pub fn dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))?;
    Some(base.join("riceltris").join("replays"))
}

pub use riceltris_core::replay::{fmt_time, result_text};

/// UTC "YYYY-MM-DD HH:MM" from Unix seconds (civil-from-days, no deps).
pub fn fmt_date(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let (h, m) = (secs / 3600 % 24, secs / 60 % 60);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (mo <= 2) as i64;
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}")
}

/// "just now", "5 min ago", "3 h ago", "2 days ago", else the UTC date.
pub fn fmt_ago(secs: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let d = now.saturating_sub(secs);
    match d {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", d / 60),
        3600..86_400 => format!("{} h ago", d / 3600),
        86_400..604_800 => format!("{} days ago", d / 86_400),
        _ => fmt_date(secs)[..10].to_string(),
    }
}

/// Saves the round that just ended; returns the file written.
pub fn save(game: &Game, opponent: Option<&Game>) -> Result<PathBuf, String> {
    let dir = dir().ok_or("no home directory")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut rep = Replay::record(game, opponent);
    rep.set_meta("date", now.to_string());
    rep.set_meta("result", result_text(game));
    rep.set_meta("app", concat!("riceltris ", env!("CARGO_PKG_VERSION")));
    let date = fmt_date(now).replace([' ', ':'], "-");
    let slug: String =
        game.config().mode.name().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let mut path = dir.join(format!("{date}-{slug}.rrp"));
    let mut n = 1;
    while path.exists() {
        n += 1;
        path = dir.join(format!("{date}-{slug}-{n}.rrp"));
    }
    std::fs::write(&path, rep.to_text()).map_err(|e| format!("could not save replay: {e}"))?;
    prune(&dir);
    Ok(path)
}

fn prune(dir: &Path) {
    let mut files = list_paths(dir);
    while files.len() > KEEP {
        if let Some(p) = files.pop() {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Replay files, newest first.
fn list_paths(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "rrp"))
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), e.path()))
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    v.into_iter().map(|(_, p)| p).collect()
}

pub struct Entry {
    pub path: PathBuf,
    pub mode: String,
    pub result: String,
    pub date: String,
}

/// Saved replays, newest first (unreadable files skipped).
pub fn list() -> Vec<Entry> {
    let Some(dir) = dir() else { return Vec::new() };
    list_paths(&dir)
        .into_iter()
        .filter_map(|path| {
            let rep = load(&path).ok()?;
            Some(Entry {
                mode: rep.config.mode.name(),
                result: rep.meta("result").unwrap_or("").to_string(),
                date: rep.meta("date").and_then(|d| d.parse().ok()).map(fmt_ago).unwrap_or_default(),
                path,
            })
        })
        .collect()
}

pub fn load(path: &Path) -> Result<Replay, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Replay::from_text(&text).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_format() {
        assert_eq!(fmt_date(0), "1970-01-01 00:00");
        assert_eq!(fmt_date(1_764_547_200), "2025-12-01 00:00");
        assert_eq!(fmt_date(951_827_696), "2000-02-29 12:34");
    }

    #[test]
    fn times_format() {
        assert_eq!(fmt_time(41_250.0), "0:41.250");
        assert_eq!(fmt_time(125_004.0), "2:05.004");
        assert_eq!(fmt_ago(0).len(), 10, "old dates show the day");
    }
}
