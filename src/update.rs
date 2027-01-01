//! Update check + self-install from GitHub releases.
//!
//! The app is a single portable exe: "installing" an update means replacing
//! that exe file. Windows forbids overwriting a running exe, but allows
//! RENAMING it — so the swap is: rename `lumo.exe` → `lumo.exe.old`, write
//! the new exe in its place. The rename trick is what every portable
//! self-updater (and Chrome's updater) uses.

use anyhow::Context as _;
use std::io::Read;

pub const REPO: &str = "alphaq0099/lumo";

/// Asset this platform expects in the release zip list.
pub fn asset_name() -> &'static str {
    if cfg!(windows) {
        "lumo-windows-x64.zip"
    } else {
        "lumo-linux-x64.zip"
    }
}

/// The member inside that zip holding the new binary.
fn exe_member() -> &'static str {
    if cfg!(windows) { "lumo.exe" } else { "lumo" }
}

/// Messages from the update worker thread.
pub enum Msg {
    /// Latest release is not newer than this build.
    Latest,
    /// A newer release exists; `url`/`size` refer to this platform's asset
    /// (`url` empty when there is no asset for this platform).
    Available {
        version: String,
        url: String,
        size: u64,
    },
    /// Download progress.
    Downloading {
        done: u64,
        total: u64,
    },
    /// New binary is in place; restart `exe` to run it. The path is captured
    /// BEFORE the rename-swap: after it, current_exe() would follow the
    /// rename to the `.old` file (Linux /proc/self/exe does exactly that).
    Ready(std::path::PathBuf),
    Failed(String),
}

/// Parse "v0.3.1", "0.3.1-beta", " 0.3.0 " → (major, minor, patch).
pub fn parse_ver(v: &str) -> Option<(u32, u32, u32)> {
    let core = v
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()?
        .trim();
    let mut it = core.split('.');
    let major = it.next()?.trim().parse().ok()?;
    let minor = it.next()?.trim().parse().ok()?;
    let patch = it.next().unwrap_or("0").trim().parse().ok()?;
    Some((major, minor, patch))
}

pub fn current_ver() -> (u32, u32, u32) {
    parse_ver(env!("CARGO_PKG_VERSION")).unwrap_or((0, 0, 0))
}

fn is_newer(v: &str) -> bool {
    match (parse_ver(v), Some(current_ver())) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// Find `"key": "value"` anywhere in the JSON, tolerating spaces around the
/// colon. Returns the unescaped content of the string value.
fn json_string_value(body: &str, key: &str) -> Option<String> {
    let mut from = 0;
    loop {
        let k = body[from..].find(key)? + from;
        let colon = body[k + key.len()..].find(':')? + k + key.len();
        // The next non-whitespace after the colon must be a quote.
        let rest = body[colon + 1..].trim_start();
        if rest.starts_with('"') {
            let s = &rest[1..];
            let end = s.find('"')?;
            return Some(s[..end].to_string());
        }
        // Not a string value (or a different key) — keep scanning.
        from = colon + 1;
    }
}

/// Find the release asset named `asset_name`: returns (url, size in bytes).
/// GitHub's asset objects list `name`, then `size`, then
/// `browser_download_url` — search forward from the name match.
fn find_asset(body: &str, asset_name: &str) -> Option<(String, u64)> {
    let pos = body.find(asset_name)?;
    let tail = &body[pos..];
    let size = {
        let marker = "\"size\":";
        let i = tail.find(marker)? + marker.len();
        let num: String = tail[i..]
            .chars()
            .skip_while(|c| c.is_whitespace() || *c == ':')
            .take_while(|c| c.is_ascii_digit())
            .collect();
        num.parse().ok()?
    };
    let url = json_string_value(tail, "\"browser_download_url\"")?;
    Some((url, size))
}

/// Query the GitHub API for the latest release.
pub fn fetch_latest() -> anyhow::Result<(String, Option<(String, u64)>)> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .build()
        .get(&url)
        .set("User-Agent", "lumo-viewer")
        .call()
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let body = resp.into_string()?;
    let tag = json_string_value(&body, "\"tag_name\"").unwrap_or_default();
    anyhow::ensure!(!tag.is_empty(), "could not parse the release info");
    let asset = find_asset(&body, asset_name());
    Ok((tag, asset))
}

/// Stream the asset down with progress callbacks (done, total).
pub fn download(url: &str, mut progress: impl FnMut(u64, u64)) -> anyhow::Result<Vec<u8>> {
    let resp = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(20))
        .build()
        .get(url)
        .set("User-Agent", "lumo-viewer")
        .call()
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let total: u64 = resp
        .header("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut reader = resp.into_reader();
    let mut buf = Vec::with_capacity(total.min(64 * 1024 * 1024) as usize);
    let mut chunk = [0u8; 64 * 1024];
    let mut last_sent = 0u64;
    loop {
        let n = reader.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() as u64 - last_sent > 512 * 1024 {
            last_sent = buf.len() as u64;
            progress(buf.len() as u64, total);
        }
    }
    progress(buf.len() as u64, total);
    Ok(buf)
}

/// Pull `member` (matched case-insensitively) out of an in-memory zip.
pub fn extract_member(zip_bytes: &[u8], member: &str) -> anyhow::Result<Vec<u8>> {
    let mut ar = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes))?;
    for i in 0..ar.len() {
        let mut f = ar.by_index(i)?;
        let name = f.name().map(|n| n.to_ascii_lowercase()).unwrap_or_default();
        if name.ends_with(&member.to_ascii_lowercase()) {
            let mut out = Vec::with_capacity(f.size() as usize);
            f.read_to_end(&mut out)?;
            return Ok(out);
        }
    }
    anyhow::bail!("{member} not found in the downloaded zip")
}

/// Replace the running exe with `new_bytes` (rename-swap). Returns the exe
/// path that now holds the new binary.
pub fn swap_exe(new_bytes: &[u8]) -> anyhow::Result<std::path::PathBuf> {
    let exe = std::env::current_exe().context("cannot locate the running exe")?;
    let fname = exe
        .file_name()
        .context("exe has no file name")?
        .to_string_lossy()
        .to_string();
    let parent = exe.parent().context("exe has no directory")?;
    let backup = parent.join(format!("{fname}.old"));
    let _ = std::fs::remove_file(&backup);
    std::fs::rename(&exe, &backup).with_context(|| format!("could not move {}", exe.display()))?;
    std::fs::write(&exe, new_bytes)
        .with_context(|| format!("could not write {}", exe.display()))?;
    // fs::write creates 0644 — restore the executable bit (Unix only; a
    // non-executable file would make the restart fail with EACCES).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755));
    }
    Ok(exe)
}

/// Delete the `.old` backup left by a previous update (call at startup).
pub fn cleanup_backup() {
    if let Ok(exe) = std::env::current_exe() {
        if let (Some(parent), Some(fname)) = (exe.parent(), exe.file_name()) {
            let _ = std::fs::remove_file(parent.join(format!("{}.old", fname.to_string_lossy())));
        }
    }
}

/// Open the releases page in the default browser.
pub fn open_releases_page() {
    let url = format!("https://github.com/{REPO}/releases/latest");
    let r = if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
    } else {
        std::process::Command::new("xdg-open").arg(&url).spawn()
    };
    let _ = r;
}

/// Run a check on a worker thread; the result arrives as a `Msg`.
pub fn spawn_check(ctx: egui::Context, tx: std::sync::mpsc::Sender<Msg>) {
    std::thread::spawn(move || {
        let send = |m: Msg, ctx: &egui::Context| {
            let _ = tx.send(m);
            ctx.request_repaint();
        };
        match fetch_latest() {
            Ok((tag, asset)) => {
                if is_newer(&tag) {
                    let (url, size) = asset.unwrap_or_default();
                    send(
                        Msg::Available {
                            version: tag,
                            url,
                            size,
                        },
                        &ctx,
                    );
                } else {
                    send(Msg::Latest, &ctx);
                }
            }
            Err(e) => send(Msg::Failed(format!("{e}")), &ctx),
        }
    });
}

/// Download + extract + swap on a worker thread; progress arrives as `Msg`s.
pub fn spawn_download(
    ctx: egui::Context,
    tx: std::sync::mpsc::Sender<Msg>,
    url: String,
    size: u64,
) {
    let member = exe_member().to_string();
    std::thread::spawn(move || {
        // Capture the launch path up front: swap_exe renames this file, and
        // after that current_exe() would resolve to the `.old` backup.
        let launch_exe = std::env::current_exe().ok();
        let send = |m: Msg, ctx: &egui::Context| {
            let _ = tx.send(m);
            ctx.request_repaint();
        };
        let progress = |done: u64, total: u64| {
            let _ = tx.send(Msg::Downloading {
                done,
                total: if total == 0 { size } else { total },
            });
        };
        match download(&url, progress) {
            Ok(zip_bytes) => {
                let r = extract_member(&zip_bytes, &member)
                    .and_then(|bin| swap_exe(&bin))
                    .map(|_| launch_exe.clone());
                match r {
                    Ok(exe) => match exe {
                        Some(p) => send(Msg::Ready(p), &ctx),
                        None => send(Msg::Failed("cannot locate the running exe".into()), &ctx),
                    },
                    Err(e) => send(Msg::Failed(format!("{e:#}")), &ctx),
                }
            }
            Err(e) => send(Msg::Failed(format!("{e}")), &ctx),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse_ver("v0.3.1"), Some((0, 3, 1)));
        assert_eq!(parse_ver("0.10.2"), Some((0, 10, 2)));
        assert_eq!(parse_ver("V1.2.3-beta"), Some((1, 2, 3)));
        assert_eq!(parse_ver(" 0.4.0 "), Some((0, 4, 0)));
        assert_eq!(parse_ver("junk"), None);
        // Relative to the build being tested, so version bumps don't break it.
        assert!(is_newer("v99.0.0"));
        assert!(!is_newer(&format!("v{}", env!("CARGO_PKG_VERSION"))));
        assert!(!is_newer("v0.0.1"));
    }

    const SAMPLE: &str = r#"
    {
      "tag_name": "v0.3.1",
      "assets": [
        { "name": "lumo-linux-x64.zip", "size": 111,
          "browser_download_url": "https://x/lumo-linux-x64.zip" },
        { "name": "lumo-windows-x64.zip", "size": 15627619,
          "browser_download_url": "https://x/lumo-windows-x64.zip" }
      ]
    }"#;

    #[test]
    fn json_scrape() {
        assert_eq!(
            json_string_value(SAMPLE, "\"tag_name\"").as_deref(),
            Some("v0.3.1")
        );
        let (url, size) = find_asset(SAMPLE, "lumo-windows-x64.zip").unwrap();
        assert_eq!(url, "https://x/lumo-windows-x64.zip");
        assert_eq!(size, 15627619);
        assert!(find_asset(SAMPLE, "lumo-macos.zip").is_none());
    }

    #[test]
    fn extract_and_swap() {
        let dir = std::env::temp_dir().join(format!("lumo-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // Build a zip in memory holding lumo.exe.
        let mut zipw = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default();
        zipw.start_file("lumo.exe", opts).unwrap();
        std::io::Write::write_all(&mut zipw, b"NEW-EXE-BYTES").unwrap();
        let zip_bytes = zipw.finish().unwrap().into_inner();

        let exe = dir.join("lumo.exe");
        std::fs::write(&exe, b"OLD").unwrap();
        let new_bin = extract_member(&zip_bytes, "lumo.exe").unwrap();
        assert_eq!(new_bin, b"NEW-EXE-BYTES");
        // Swap with the running exe forced to our temp copy.
        let old_cwd_exe = swap_exe_for_test(&exe, &new_bin).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"NEW-EXE-BYTES");
        let backup = dir.join("lumo.exe.old");
        assert_eq!(std::fs::read(&backup).unwrap(), b"OLD");
        let _ = old_cwd_exe;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Real network check: latest release on GitHub + this platform's asset.
    #[test]
    #[ignore] // run with: cargo test --release -- --ignored
    fn live_check() {
        let (tag, asset) = fetch_latest().expect("fetch_latest failed");
        assert!(parse_ver(&tag).is_some(), "tag {tag} not parseable");
        if cfg!(windows) {
            let (url, size) = asset.clone().expect("no windows asset");
            assert!(url.contains("lumo-windows-x64.zip"));
            assert!(size > 1_000_000, "asset size {size} suspicious");
        }
        println!("latest: {tag}, asset: {asset:?}");

        // Download the real zip and extract the exe member (big download).
        if let Some((url, _)) = asset {
            let zip =
                download(&url, |done, total| println!("{done}/{total}")).expect("download failed");
            let bin = extract_member(&zip, exe_member()).expect("extract failed");
            assert!(
                bin.len() > 5_000_000,
                "extracted exe too small: {}",
                bin.len()
            );
        }
    }

    /// swap_exe() uses current_exe(); test the core against an explicit path.
    fn swap_exe_for_test(exe: &std::path::Path, new_bytes: &[u8]) -> anyhow::Result<()> {
        let fname = exe.file_name().unwrap().to_string_lossy().to_string();
        let parent = exe.parent().unwrap();
        let backup = parent.join(format!("{fname}.old"));
        let _ = std::fs::remove_file(&backup);
        std::fs::rename(exe, &backup)?;
        std::fs::write(exe, new_bytes)?;
        Ok(())
    }
}
