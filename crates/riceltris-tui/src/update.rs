use std::convert::Infallible;
use std::io::Read;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, channel};

use sha2::{Digest, Sha256};

pub const REPO: &str = "RiceL123/riceltris";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_BINARY_BYTES: u64 = 200 * 1024 * 1024;
const MAX_SUMS_BYTES: u64 = 1024 * 1024;

pub fn asset_name() -> String {
    use std::env::consts::{ARCH, EXE_SUFFIX, OS};
    format!("riceltris-{OS}-{ARCH}{EXE_SUFFIX}")
}

static STARTUP_EXE: OnceLock<Option<PathBuf>> = OnceLock::new();

pub fn record_startup_exe() {
    exe_path();
}

fn exe_path() -> Option<&'static PathBuf> {
    STARTUP_EXE.get_or_init(|| std::env::current_exe().ok().and_then(|p| p.canonicalize().ok())).as_ref()
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    bin_url: String,
    sums_url: String,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .user_agent(concat!("riceltris/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let s = s.trim().trim_start_matches('v');
    let s = s.split(['-', '+']).next()?;
    let mut it = s.split('.').map(|p| p.parse::<u64>().ok());
    Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

pub fn latest() -> Result<Release, String> {
    #[derive(serde::Deserialize)]
    struct Asset {
        name: String,
        browser_download_url: String,
    }
    #[derive(serde::Deserialize)]
    struct GhRelease {
        tag_name: String,
        assets: Vec<Asset>,
    }
    let url = std::env::var("RICELTRIS_RELEASE_API")
        .unwrap_or_else(|_| format!("https://api.github.com/repos/{REPO}/releases/latest"));
    let mut resp = agent()
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(404) => "no releases published yet".to_string(),
            e => format!("could not reach GitHub: {e}"),
        })?;
    let rel: GhRelease = resp.body_mut().read_json().map_err(|e| format!("bad reply from GitHub: {e}"))?;
    let find = |name: &str| rel.assets.iter().find(|a| a.name == name).map(|a| a.browser_download_url.clone());
    let name = asset_name();
    Ok(Release {
        version: rel.tag_name.trim_start_matches('v').to_string(),
        bin_url: find(&name)
            .ok_or_else(|| format!("release {} has no build for this platform ({name})", rel.tag_name))?,
        sums_url: find("SHA256SUMS").ok_or_else(|| format!("release {} has no SHA256SUMS", rel.tag_name))?,
    })
}

fn download(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut resp = agent().get(url).call().map_err(|e| format!("download failed: {e}"))?;
    let mut buf = Vec::new();
    resp.body_mut()
        .as_reader()
        .take(limit)
        .read_to_end(&mut buf)
        .map_err(|e| format!("download failed: {e}"))?;
    Ok(buf)
}

pub fn install(rel: &Release) -> Result<(), String> {
    let exe = exe_path().ok_or("cannot locate the running executable")?;
    let sums = String::from_utf8(download(&rel.sums_url, MAX_SUMS_BYTES)?).map_err(|_| "SHA256SUMS is not text")?;
    let name = asset_name();
    let expected = sums
        .lines()
        .filter_map(|l| l.split_once(char::is_whitespace))
        .find(|(_, f)| f.trim().trim_start_matches('*') == name)
        .map(|(h, _)| h.to_ascii_lowercase())
        .ok_or_else(|| format!("SHA256SUMS has no entry for {name}"))?;
    let bin = download(&rel.bin_url, MAX_BINARY_BYTES)?;
    let actual: String = Sha256::digest(&bin).iter().map(|b| format!("{b:02x}")).collect();
    if actual != expected {
        return Err("checksum mismatch: download corrupted, nothing was changed".into());
    }

    let dir = exe.parent().ok_or("executable has no parent directory")?;
    let staged = dir.join(format!(".{name}.update"));
    let denied = |e: std::io::Error| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            format!("no permission to write {} (move riceltris somewhere you own, e.g. ~/.local/bin)", dir.display())
        } else {
            format!("could not write the update: {e}")
        }
    };
    std::fs::write(&staged, &bin).map_err(denied)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).map_err(denied)?;
    }
    let replaced = self_replace::self_replace(&staged).map_err(denied);
    let cleaned = std::fs::remove_file(&staged).map_err(|e| format!("could not remove {}: {e}", staged.display()));
    replaced.and(cleaned)
}

pub fn restart() -> std::io::Result<Infallible> {
    let exe = exe_path().ok_or_else(|| std::io::Error::other("cannot locate the executable"))?;
    let mut cmd = std::process::Command::new(exe);
    cmd.args(std::env::args_os().skip(1));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(cmd.exec())
    }
    #[cfg(not(unix))]
    {
        let status = cmd.status()?;
        std::process::exit(status.code().unwrap_or(1))
    }
}

#[derive(Clone, Debug)]
pub enum Status {
    Checking,
    UpToDate,
    Available(Release),
    Installing(String),
    Installed(String),
    Failed(String),
}

pub struct Updater {
    pub status: Status,
    rx: Option<Receiver<Status>>,
}

impl Updater {
    pub fn new() -> Self {
        let mut u = Self { status: Status::Checking, rx: None };
        u.check();
        u
    }

    fn spawn(&mut self, status: Status, job: impl FnOnce() -> Status + Send + 'static) {
        let (tx, rx) = channel();
        self.status = status;
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(job());
        });
    }

    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    pub fn check(&mut self) {
        if self.busy() {
            return;
        }
        self.spawn(Status::Checking, || match latest() {
            Ok(rel) if is_newer(&rel.version, VERSION) => Status::Available(rel),
            Ok(_) => Status::UpToDate,
            Err(e) => Status::Failed(e),
        });
    }

    pub fn install(&mut self) {
        let Status::Available(rel) = self.status.clone() else { return };
        if self.busy() {
            return;
        }
        self.spawn(Status::Installing(rel.version.clone()), move || match install(&rel) {
            Ok(()) => Status::Installed(rel.version),
            Err(e) => Status::Failed(e),
        });
    }

    pub fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(s) => {
                    self.status = s;
                    self.rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.status = Status::Failed("update thread crashed".into());
                    self.rx = None;
                }
            }
        }
    }
}

pub fn cli_update() -> Result<(), String> {
    println!("riceltris {VERSION}: checking {REPO} for updates…");
    let rel = latest()?;
    if !is_newer(&rel.version, VERSION) {
        println!("Already up to date (latest release is {}).", rel.version);
        return Ok(());
    }
    println!("Downloading {} ({})…", rel.version, asset_name());
    install(&rel)?;
    println!("Updated to {}.", rel.version);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(is_newer("v0.1.1", "0.1.0"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(!is_newer("garbage", "0.1.0"));
        assert!(is_newer("v0.2", "0.1.0"));
    }

    #[test]
    fn asset_name_has_platform() {
        let n = asset_name();
        assert!(n.starts_with("riceltris-"));
        assert!(n.contains(std::env::consts::ARCH));
    }
}
