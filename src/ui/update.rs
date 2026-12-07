//! Software Update: asks the project's releases for a newer version and installs it.
//! vX.Y.Z are hotfixes and replace this installation; vX.Y are new versions and install in a folder of their own
//! next to this one, so shows of older versions keep opening where they were made.

use std::sync::{Arc, Mutex};

pub(super) const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES: &str = "https://api.github.com/repos/mariance95/lj-buddy/releases?per_page=40";

#[derive(Clone, Debug)]
pub(super) struct Release {
    pub tag: String,
    pub notes: String,
    /// The file for this computer: its name and where to download it.
    pub asset: Option<(String, String)>,
    /// Same major and minor version: it replaces this installation.
    pub hotfix: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate(String),
    Available(Release),
    Downloading(Release),
    Done(String),
    Failed(String),
}

#[derive(Clone, Default)]
pub(super) struct Updater {
    state: Arc<Mutex<UpdateState>>,
}

impl Updater {
    pub(super) fn state(&self) -> UpdateState {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn set(&self, state: UpdateState) {
        if let Ok(mut current) = self.state.lock() {
            *current = state;
        }
    }

    pub(super) fn check(&self, ctx: &egui::Context) {
        if cfg!(target_arch = "wasm32") {
            self.set(UpdateState::Failed("The web console always runs the version of its page".into()));
            return;
        }
        self.set(UpdateState::Checking);
        let (this, ctx) = (self.clone(), ctx.clone());
        std::thread::spawn(move || {
            this.set(latest().unwrap_or_else(UpdateState::Failed));
            ctx.request_repaint();
        });
    }

    pub(super) fn install(&self, release: Release, ctx: &egui::Context) {
        if cfg!(target_arch = "wasm32") {
            return;
        }
        self.set(UpdateState::Downloading(release.clone()));
        let (this, ctx) = (self.clone(), ctx.clone());
        std::thread::spawn(move || {
            this.set(match install(&release) {
                Ok(text) => UpdateState::Done(text),
                Err(error) => UpdateState::Failed(error),
            });
            ctx.request_repaint();
        });
    }
}

/// vA.B.C (or vA.B) as numbers.
pub(super) fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.trim().trim_start_matches(['v', 'V']).split('.').map(|p| p.trim().parse::<u32>());
    let major = parts.next()?.ok()?;
    let minor = parts.next().unwrap_or(Ok(0)).ok()?;
    let patch = parts.next().unwrap_or(Ok(0)).ok()?;
    Some((major, minor, patch))
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let mut command = std::process::Command::new("curl");
    command.args(["-sSL", "--fail", "-H", "User-Agent: lj-buddy"]).args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().map_err(|e| format!("Could not run curl: {e}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if error.is_empty() { "No answer from the update server".into() } else { error });
    }
    Ok(output.stdout)
}

fn latest() -> Result<UpdateState, String> {
    let body = curl(&["-H", "Accept: application/vnd.github+json", RELEASES]).map_err(|e| format!("Could not reach the releases: {e}"))?;
    let list: serde_json::Value = serde_json::from_slice(&body).map_err(|_| "The releases answered something unexpected".to_string())?;
    let releases = list.as_array().ok_or_else(|| list["message"].as_str().unwrap_or("The releases answered something unexpected").to_string())?;
    let json = releases
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false) && !r["prerelease"].as_bool().unwrap_or(false))
        .filter(|r| r["tag_name"].as_str().is_some_and(is_console_tag))
        .max_by_key(|r| r["tag_name"].as_str().and_then(parse_version))
        .ok_or("No LJ Buddy release published yet")?;
    let tag = json["tag_name"].as_str().unwrap_or_default().to_string();
    let (Some(theirs), Some(ours)) = (parse_version(&tag), parse_version(VERSION)) else { return Err(format!("Unknown version {tag}")) };
    if theirs <= ours {
        return Ok(UpdateState::UpToDate(tag));
    }
    let assets: Vec<(String, String)> = json["assets"]
        .as_array()
        .map(|list| list.iter().filter_map(|a| Some((a["name"].as_str()?.to_string(), a["browser_download_url"].as_str()?.to_string()))).collect())
        .unwrap_or_default();
    let notes = json["body"].as_str().unwrap_or_default().to_string();
    Ok(UpdateState::Available(Release { tag, notes, asset: pick_asset(&assets), hotfix: (theirs.0, theirs.1) == (ours.0, ours.1) }))
}

/// The console's releases are tagged vX.Y.Z; the companions have their own prefix (artnet-translator-v1.1.0).
pub(super) fn is_console_tag(tag: &str) -> bool {
    tag.strip_prefix('v').is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit())) && parse_version(tag).is_some()
}

/// The release file for this system, preferring one named for it: the portable .zip, never the installer.
fn pick_asset(assets: &[(String, String)]) -> Option<(String, String)> {
    let system = if cfg!(windows) {
        "win"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    };
    let usable = |name: &str| {
        let name = name.to_ascii_lowercase();
        !name.contains("setup") && (name.ends_with(".zip") || (cfg!(windows) && name.ends_with(".exe")))
    };
    assets
        .iter()
        .find(|(name, _)| usable(name) && name.to_ascii_lowercase().contains(system))
        .or_else(|| assets.iter().find(|(name, _)| usable(name)))
        .cloned()
}

fn install(release: &Release) -> Result<String, String> {
    let (name, url) = release.asset.clone().ok_or("This release has no file for this computer")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("No installation folder")?.to_path_buf();
    let download = dir.join(format!("{name}.download"));
    let path = download.to_string_lossy().to_string();
    curl(&["-o", &path, &url]).map_err(|e| format!("Download failed: {e}"))?;
    let zip = name.to_ascii_lowercase().ends_with(".zip");
    let result = if release.hotfix {
        if zip { extract(&download, &dir, Some(&exe)) } else { replace_exe(&exe, &download) }
            .map(|_| format!("{} installed: close and open LJ Buddy to use it", release.tag))
    } else {
        let (major, minor, _) = parse_version(&release.tag).unwrap_or_default();
        let target = dir.parent().unwrap_or(&dir).join(format!("LJ Buddy v{major}.{minor}"));
        std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        if zip {
            extract(&download, &target, None)
        } else {
            let file = exe.file_name().map(|f| f.to_os_string()).unwrap_or_else(|| "lj-buddy.exe".into());
            std::fs::copy(&download, target.join(file)).map(|_| ()).map_err(|e| e.to_string())
        }
        .map(|_| format!("{} installed apart in {}: this version and its shows stay as they are. Open the new one from there.", release.tag, target.display()))
    };
    let _ = std::fs::remove_file(&download);
    result
}

/// A running program cannot be overwritten on Windows, but it can be renamed: the old one steps aside.
fn replace_exe(exe: &std::path::Path, new: &std::path::Path) -> Result<(), String> {
    let old = exe.with_file_name(format!("{}.old", exe.file_name().and_then(|f| f.to_str()).unwrap_or("lj-buddy")));
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("Could not move the running program aside: {e}"))?;
    if let Err(error) = std::fs::copy(new, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(format!("Could not put the new program in place: {error}"));
    }
    Ok(())
}

/// Unpacks a release zip into `target`; a single folder at the top of the zip is left out.
fn extract(zip: &std::path::Path, target: &std::path::Path, exe: Option<&std::path::Path>) -> Result<(), String> {
    let file = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut archive = ::zip::ZipArchive::new(file).map_err(|e| format!("The download is not a zip: {e}"))?;
    let names: Vec<std::path::PathBuf> = (0..archive.len()).filter_map(|i| archive.by_index(i).ok().and_then(|f| f.enclosed_name())).collect();
    let top = names.first().and_then(|p| p.components().next()).map(|c| c.as_os_str().to_os_string());
    let strip = top.as_ref().is_some_and(|top| names.iter().all(|p| p.components().count() > 1 && p.components().next().map(|c| c.as_os_str()) == Some(top.as_os_str())));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
        let Some(path) = entry.enclosed_name() else { continue };
        let path: std::path::PathBuf = if strip { path.components().skip(1).collect() } else { path };
        if path.as_os_str().is_empty() {
            continue;
        }
        let out = target.join(&path);
        if entry.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if exe.is_some_and(|exe| exe == out) {
            let old = out.with_file_name(format!("{}.old", out.file_name().and_then(|f| f.to_str()).unwrap_or("lj-buddy")));
            let _ = std::fs::remove_file(&old);
            std::fs::rename(&out, &old).map_err(|e| format!("Could not move the running program aside: {e}"))?;
        }
        let mut writer = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut writer).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{is_console_tag, parse_version, pick_asset};

    #[test]
    fn versions_compare_and_hotfixes_are_patch_releases() {
        assert_eq!(parse_version("v1.2"), Some((1, 2, 0)));
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert!(parse_version("v1.3").unwrap() > parse_version("1.2.9").unwrap());
        assert_eq!(parse_version("beta"), None);
    }

    #[test]
    fn only_console_releases_and_never_the_installer() {
        assert!(is_console_tag("v0.1.40"));
        assert!(!is_console_tag("artnet-translator-v1.1.0") && !is_console_tag("fixture-converter-v1.1.0") && !is_console_tag("vnext"));
        let assets = vec![("LJ-Buddy-Setup-0.1.41.exe".to_string(), "a".to_string()), ("LJ-Buddy-0.1.41-windows.zip".to_string(), "b".to_string())];
        assert_eq!(pick_asset(&assets).map(|a| a.1), Some("b".to_string()));
    }
}
