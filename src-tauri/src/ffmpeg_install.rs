//! Finding and installing the FFmpeg binary the app shells out to.
//!
//! `ffmpeg_sidecar` resolves FFmpeg as a sidecar next to the executable and
//! otherwise as `ffmpeg` on `PATH`. Its own downloader writes that sidecar into
//! the app bundle, which every update replaces, and it knows a single host per
//! platform (the macOS arm64 one has gone offline). So the app instead:
//!
//! 1. puts its own FFmpeg folder in the app data dir at the front of `PATH`,
//!    where updates leave it alone;
//! 2. appends the usual package-manager folders (Homebrew, MacPorts, Chocolatey,
//!    Scoop, winget), which a GUI app launched from Finder or the Start menu
//!    does not inherit from the user's shell;
//! 3. when FFmpeg is still missing, downloads a static build into its own
//!    folder, trying several mirrors in turn.

use anyhow::{anyhow, bail, Context, Result};
use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

static MANAGED_DIR: OnceLock<PathBuf> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArchiveFormat {
    Zip,
    TarXz,
    Gzip,
}

impl ArchiveFormat {
    fn from_url(url: &str) -> Option<Self> {
        let path = url.split(['?', '#']).next().unwrap_or(url);
        if path.ends_with(".zip") {
            Some(Self::Zip)
        } else if path.ends_with(".tar.xz") {
            Some(Self::TarXz)
        } else if path.ends_with(".gz") {
            Some(Self::Gzip)
        } else {
            None
        }
    }
}

const BINARY_NAME: &str = if cfg!(windows) {
    "ffmpeg.exe"
} else {
    "ffmpeg"
};

/// Static FFmpeg builds for this platform, most preferred first. The build
/// `ffmpeg_sidecar` itself would fetch is appended by [`mirrors`] as a last
/// resort, so a crate update that finds a new host still helps.
fn platform_mirrors() -> &'static [&'static str] {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        &[
            "https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/release/ffmpeg.zip",
            "https://github.com/eugeneware/ffmpeg-static/releases/latest/download/ffmpeg-darwin-arm64.gz",
        ]
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        &[
            "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffmpeg.zip",
            "https://github.com/eugeneware/ffmpeg-static/releases/latest/download/ffmpeg-darwin-x64.gz",
        ]
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        &[
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz",
            "https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-amd64-static.tar.xz",
            "https://github.com/eugeneware/ffmpeg-static/releases/latest/download/ffmpeg-linux-x64.gz",
        ]
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        &[
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linuxarm64-gpl.tar.xz",
            "https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-arm64-static.tar.xz",
            "https://github.com/eugeneware/ffmpeg-static/releases/latest/download/ffmpeg-linux-arm64.gz",
        ]
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        &[
            "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
            "https://github.com/eugeneware/ffmpeg-static/releases/latest/download/ffmpeg-win32-x64.gz",
        ]
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        &[
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-winarm64-gpl.zip",
        ]
    } else {
        &[]
    }
}

fn mirrors() -> Vec<&'static str> {
    let mut urls = platform_mirrors().to_vec();
    if let Ok(crate_url) = ffmpeg_sidecar::download::ffmpeg_download_url() {
        if !urls.contains(&crate_url) {
            urls.push(crate_url);
        }
    }
    urls
}

/// Folders package managers install FFmpeg into, which GUI launches miss.
fn well_known_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "macos") {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"].map(PathBuf::from));
    } else if cfg!(target_os = "linux") {
        dirs.extend(["/usr/local/bin", "/usr/bin", "/snap/bin"].map(PathBuf::from));
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(home).join(".local/bin"));
        }
    } else if cfg!(windows) {
        if let Some(data) = std::env::var_os("ProgramData") {
            dirs.push(PathBuf::from(data).join("chocolatey").join("bin"));
        }
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            dirs.push(PathBuf::from(profile).join("scoop").join("shims"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(
                PathBuf::from(local)
                    .join("Microsoft")
                    .join("WinGet")
                    .join("Links"),
            );
        }
    }
    dirs
}

/// `managed` first, then the current entries, then whichever well-known
/// folders exist and are not listed yet.
fn extended_path(
    current: Option<OsString>,
    managed: &Path,
    extras: &[PathBuf],
) -> Result<OsString> {
    let existing: Vec<PathBuf> = current
        .as_deref()
        .map(|value| std::env::split_paths(value).collect())
        .unwrap_or_default();
    let mut entries = vec![managed.to_path_buf()];
    entries.extend(existing.iter().filter(|p| p.as_path() != managed).cloned());
    for extra in extras {
        if !entries.contains(extra) && extra.is_dir() {
            entries.push(extra.clone());
        }
    }
    Ok(std::env::join_paths(entries)?)
}

/// Registers `managed_dir` as the app's FFmpeg folder and extends `PATH` so
/// both it and the package-manager folders are searched. Call once at
/// startup, before anything spawns FFmpeg.
pub(crate) fn configure_lookup(managed_dir: PathBuf) {
    match extended_path(std::env::var_os("PATH"), &managed_dir, &well_known_dirs()) {
        // SAFETY: runs during app setup, before any FFmpeg worker threads
        // read the environment.
        Ok(path) => unsafe { std::env::set_var("PATH", path) },
        Err(e) => log::warn!("Could not extend PATH for FFmpeg lookup: {e}"),
    }
    let _ = MANAGED_DIR.set(managed_dir);
}

pub(crate) fn managed_dir() -> Option<&'static Path> {
    MANAGED_DIR.get().map(PathBuf::as_path)
}

fn host_of(url: &str) -> &str {
    url.split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or(url)
}

/// Downloads FFmpeg into the managed folder, trying each mirror until one
/// yields a binary that runs. `report` receives human-readable status lines.
pub(crate) async fn install(report: impl Fn(String)) -> Result<PathBuf> {
    static INSTALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = INSTALL_LOCK.lock().await;

    let dir = managed_dir()
        .context("FFmpeg folder was not configured")?
        .to_path_buf();
    let target = dir.join(BINARY_NAME);
    if verify_binary(&target).await.is_ok() {
        return Ok(target);
    }
    tokio::fs::create_dir_all(&dir)
        .await
        .with_context(|| format!("Failed to create {}", dir.display()))?;

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .user_agent(concat!("ai-media-cutter/", env!("CARGO_PKG_VERSION")))
        .build()?;

    let urls = mirrors();
    if urls.is_empty() {
        bail!("No FFmpeg download is known for this platform");
    }
    let mut failures = Vec::new();
    for url in urls {
        let host = host_of(url);
        match install_from(&client, url, &dir, &target, |pct| {
            report(match pct {
                Some(pct) => format!("Downloading FFmpeg from {host}… {pct}%"),
                None => format!("Downloading FFmpeg from {host}…"),
            })
        })
        .await
        {
            Ok(()) => {
                log::info!("Installed FFmpeg from {url} to {}", target.display());
                return Ok(target);
            }
            Err(e) => {
                log::warn!("FFmpeg download from {url} failed: {e:#}");
                failures.push(format!("{host}: {e:#}"));
            }
        }
    }
    Err(anyhow!(
        "every FFmpeg mirror failed ({})",
        failures.join("; ")
    ))
}

async fn install_from(
    client: &reqwest::Client,
    url: &str,
    dir: &Path,
    target: &Path,
    progress: impl Fn(Option<u64>),
) -> Result<()> {
    let format =
        ArchiveFormat::from_url(url).with_context(|| format!("Unknown archive type for {url}"))?;
    let archive = dir.join("ffmpeg-download.partial");
    let staged = dir.join(format!("{BINARY_NAME}.new"));

    let result = async {
        download(client, url, &archive, &progress).await?;
        progress(None);
        let (archive_c, staged_c) = (archive.clone(), staged.clone());
        tokio::task::spawn_blocking(move || extract_binary(&archive_c, format, &staged_c))
            .await??;
        make_executable(&staged)?;
        verify_binary(&staged).await?;
        tokio::fs::rename(&staged, target)
            .await
            .with_context(|| format!("Failed to move FFmpeg to {}", target.display()))?;
        Ok(())
    }
    .await;

    let _ = tokio::fs::remove_file(&archive).await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&staged).await;
    }
    result
}

async fn download(
    client: &reqwest::Client,
    url: &str,
    destination: &Path,
    progress: &impl Fn(Option<u64>),
) -> Result<()> {
    let mut response = client.get(url).send().await?.error_for_status()?;
    let total = response.content_length().filter(|&n| n > 0);
    let mut file = tokio::fs::File::create(destination)
        .await
        .with_context(|| format!("Failed to create {}", destination.display()))?;
    let mut written: u64 = 0;
    let mut last_pct = None;
    progress(total.map(|_| 0));
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
        written += chunk.len() as u64;
        if let Some(total) = total {
            let pct = (written * 100 / total).min(100);
            if last_pct != Some(pct) {
                last_pct = Some(pct);
                progress(Some(pct));
            }
        }
    }
    file.flush().await?;
    if written == 0 {
        bail!("empty response");
    }
    Ok(())
}

fn is_ffmpeg_entry(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == BINARY_NAME)
}

/// Writes the `ffmpeg` binary from `archive` to `out`, wherever the archive
/// keeps it (top level, `bin/`, or a versioned folder).
fn extract_binary(archive: &Path, format: ArchiveFormat, out: &Path) -> Result<()> {
    let file = File::open(archive)?;
    let mut sink =
        File::create(out).with_context(|| format!("Failed to create {}", out.display()))?;
    match format {
        ArchiveFormat::Gzip => {
            std::io::copy(&mut flate2::read::GzDecoder::new(file), &mut sink)?;
        }
        ArchiveFormat::Zip => {
            let mut zip = zip::ZipArchive::new(file).context("Not a valid ZIP archive")?;
            let index = (0..zip.len())
                .find(|&i| {
                    zip.by_index(i).is_ok_and(|entry| {
                        entry.is_file()
                            && entry.enclosed_name().is_some_and(|p| is_ffmpeg_entry(&p))
                    })
                })
                .with_context(|| format!("No {BINARY_NAME} in the ZIP archive"))?;
            std::io::copy(&mut zip.by_index(index)?, &mut sink)?;
        }
        ArchiveFormat::TarXz => extract_from_tar_xz(file, &mut sink)?,
    }
    sink.flush()?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn extract_from_tar_xz(file: File, sink: &mut File) -> Result<()> {
    let mut tar = tar::Archive::new(xz2::read::XzDecoder::new(file));
    for entry in tar.entries()? {
        let mut entry = entry?;
        if entry.header().entry_type().is_file() && is_ffmpeg_entry(&entry.path()?) {
            std::io::copy(&mut entry, sink)?;
            return Ok(());
        }
    }
    bail!("No {BINARY_NAME} in the tar archive")
}

#[cfg(not(target_os = "linux"))]
fn extract_from_tar_xz(_file: File, _sink: &mut File) -> Result<()> {
    bail!(".tar.xz archives are only used on Linux")
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

/// Runs `<binary> -version` and checks it identifies as FFmpeg.
async fn verify_binary(binary: &Path) -> Result<()> {
    let mut command = tokio::process::Command::new(binary);
    command.arg("-version");
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = tokio::time::timeout(Duration::from_secs(20), command.output())
        .await
        .context("FFmpeg did not answer -version in time")??;
    let mut banner = String::new();
    output.stdout.as_slice().read_to_string(&mut banner)?;
    if !output.status.success() || !banner.starts_with("ffmpeg version") {
        bail!("downloaded file is not a working FFmpeg");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_format_follows_the_url_suffix() {
        assert_eq!(
            ArchiveFormat::from_url("https://x/redirect/latest/ffmpeg.zip"),
            Some(ArchiveFormat::Zip)
        );
        assert_eq!(
            ArchiveFormat::from_url("https://x/ffmpeg-linux64-gpl.tar.xz"),
            Some(ArchiveFormat::TarXz)
        );
        assert_eq!(
            ArchiveFormat::from_url("https://x/ffmpeg-darwin-arm64.gz?raw=1"),
            Some(ArchiveFormat::Gzip)
        );
        assert_eq!(ArchiveFormat::from_url("https://x/ffmpeg.7z"), None);
    }

    #[test]
    fn every_platform_mirror_has_a_known_archive_format() {
        for url in mirrors() {
            assert!(ArchiveFormat::from_url(url).is_some(), "{url}");
        }
    }

    #[test]
    fn extended_path_puts_managed_first_and_appends_missing_extras() {
        let tmp = tempfile::tempdir().unwrap();
        let extra = tmp.path().join("extra");
        let present = tmp.path().join("present");
        std::fs::create_dir_all(&extra).unwrap();
        std::fs::create_dir_all(&present).unwrap();
        let managed = tmp.path().join("managed");
        let missing = tmp.path().join("missing");

        let current = std::env::join_paths([&present, &managed]).unwrap();
        let path = extended_path(
            Some(current),
            &managed,
            &[present.clone(), extra.clone(), missing],
        )
        .unwrap();
        let entries: Vec<PathBuf> = std::env::split_paths(&path).collect();
        assert_eq!(entries, vec![managed, present, extra]);
    }

    #[test]
    fn extracts_the_binary_from_a_nested_zip_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = tmp.path().join("a.zip");
        {
            let mut zip = zip::ZipWriter::new(File::create(&archive).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("ffmpeg-9.1/README.txt", opts).unwrap();
            zip.write_all(b"readme").unwrap();
            zip.start_file(format!("ffmpeg-9.1/bin/{BINARY_NAME}"), opts)
                .unwrap();
            zip.write_all(b"binary").unwrap();
            zip.finish().unwrap();
        }
        let out = tmp.path().join("out");
        extract_binary(&archive, ArchiveFormat::Zip, &out).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), b"binary");
    }

    /// Downloads from every mirror for this platform; needs the network.
    /// `cargo test --lib ffmpeg_install::tests::every_mirror -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn every_mirror_installs_a_working_ffmpeg() {
        let client = reqwest::Client::new();
        let mut failed = Vec::new();
        // The crate's own fallback URL is out of our hands; check ours.
        for &url in platform_mirrors() {
            let tmp = tempfile::tempdir().unwrap();
            let target = tmp.path().join(BINARY_NAME);
            let result = install_from(&client, url, tmp.path(), &target, |_| {}).await;
            println!("{url}: {result:?}");
            if result.is_err() {
                failed.push(url);
            }
        }
        assert!(failed.is_empty(), "failed mirrors: {failed:?}");
    }

    #[test]
    fn extracts_a_gzipped_binary() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = tmp.path().join("ffmpeg.gz");
        let mut gz = flate2::write::GzEncoder::new(
            File::create(&archive).unwrap(),
            flate2::Compression::fast(),
        );
        gz.write_all(b"binary").unwrap();
        gz.finish().unwrap();
        let out = tmp.path().join("out");
        extract_binary(&archive, ArchiveFormat::Gzip, &out).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), b"binary");
    }
}
