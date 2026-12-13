//! One-time, in-app download of LibreOffice, which renders PowerPoint slides.
//!
//! The installer does not bundle LibreOffice (it is large). When a user wants to
//! import a .pptx, the app can fetch the official signed MSI, check it against a
//! pinned SHA-256, and unpack it into the app's own data folder. This is an
//! "administrative install": nothing is installed system-wide and no admin
//! rights are needed. A LibreOffice the user already has is used first.
use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock,
    },
    time::Duration,
};

const VERSION: &str = "26.2.7.3";
const FILE_NAME: &str = "LibreOffice_26.2.7.3_Win_x86-64.msi";
const SIZE: u64 = 373_121_024;
const SHA256: &str = "480fecf759fc6393bd614fbf43753eb95a8198fc1a065d41b727e3b664cd1e59";
/// The "stable" link redirects to a nearby mirror (a different one each time).
/// The archive link never moves but is often slower. Both are only trusted after
/// the SHA-256 above matches.
const URLS: [&str; 2] = [
    "https://download.documentfoundation.org/libreoffice/stable/26.2.7/win/x86_64/LibreOffice_26.2.7_Win_x86-64.msi",
    "https://downloadarchive.documentfoundation.org/libreoffice/old/26.2.7.3/win/x86_64/LibreOffice_26.2.7.3_Win_x86-64.msi",
];
/// Which URL each attempt uses. A slow attempt is dropped and the next one resumes
/// from the bytes already saved, usually from a faster mirror. The last attempt is
/// never dropped for being slow.
const ATTEMPTS: [usize; 6] = [0, 0, 0, 1, 0, 0];
/// An attempt slower than this after the grace period is abandoned.
const MIN_BYTES_PER_SECOND: u64 = 300_000;
const GRACE: Duration = Duration::from_secs(20);

static ROOT: OnceLock<PathBuf> = OnceLock::new();
static STATE: Mutex<State> = Mutex::new(State::new());
static CANCEL: AtomicBool = AtomicBool::new(false);

struct State {
    running: bool,
    phase: &'static str,
    downloaded: u64,
    error: String,
}
impl State {
    const fn new() -> Self {
        Self {
            running: false,
            phase: "",
            downloaded: 0,
            error: String::new(),
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Status {
    /// A usable converter exists (downloaded by the app, installed, or chosen).
    pub available: bool,
    /// The app's own downloaded copy is present.
    pub downloaded_copy: bool,
    pub downloading: bool,
    /// "downloading", "verifying" or "unpacking" while a download runs.
    pub phase: String,
    pub downloaded: u64,
    pub total: u64,
    pub error: String,
    pub version: String,
}

pub fn init(data_root: &Path) {
    let _ = ROOT.set(data_root.to_path_buf());
}
fn dir() -> Option<PathBuf> {
    ROOT.get().map(|r| r.join("converter"))
}
fn marker(dir: &Path) -> PathBuf {
    dir.join("installed.json")
}
/// The converter this module downloaded, if it is complete.
pub fn installed() -> Option<PathBuf> {
    let dir = dir()?;
    let soffice = dir.join("libreoffice/program/soffice.exe");
    let ok = soffice.is_file()
        && fs::read(marker(&dir))
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .is_some_and(|v| v["version"] == VERSION);
    ok.then_some(soffice)
}

/// `available` says whether the runtime can already find any converter.
pub fn status(available: bool) -> Status {
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    Status {
        available: available || installed().is_some(),
        downloaded_copy: installed().is_some(),
        downloading: state.running,
        phase: state.phase.into(),
        downloaded: state.downloaded,
        total: SIZE,
        error: state.error.clone(),
        version: VERSION.into(),
    }
}
fn set(update: impl FnOnce(&mut State)) {
    update(&mut STATE.lock().unwrap_or_else(|e| e.into_inner()));
}

/// Starts the download on a background thread. Poll [`status`].
pub fn start() -> Result<()> {
    let dir = dir().context("The converter download is not initialised")?;
    {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if state.running {
            return Ok(());
        }
        *state = State::new();
        state.running = true;
        state.phase = "downloading";
    }
    CANCEL.store(false, Ordering::Relaxed);
    std::thread::spawn(move || {
        let result = install(&dir);
        set(|s| {
            s.running = false;
            s.phase = "";
            if let Err(e) = result {
                s.error = format!("{e:#}");
            }
        });
    });
    Ok(())
}
pub fn cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

fn install(dir: &Path) -> Result<()> {
    if installed().is_some() {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    let msi = dir.join(FILE_NAME);
    let client = crate::local_engine::download_client()?;
    let mut last_error = None;
    let mut have_msi = fs::metadata(&msi).is_ok_and(|m| m.len() == SIZE)
        && crate::storage::hash_file(&msi)? == SHA256;
    for (attempt, &which) in ATTEMPTS.iter().enumerate() {
        if have_msi {
            break;
        }
        let patient = attempt + 1 == ATTEMPTS.len();
        match download(&client, URLS[which], &msi, !patient) {
            Ok(()) => have_msi = true,
            Err(e) if CANCEL.load(Ordering::Relaxed) => return Err(e),
            Err(e) => last_error = Some(e),
        }
    }
    if !have_msi {
        return Err(last_error
            .unwrap_or_else(|| anyhow::anyhow!("no download source worked"))
            .context("Could not download the PowerPoint converter. Check your internet connection and try again, or export your deck as a PDF."));
    }
    set(|s| s.phase = "unpacking");
    let part = dir.join("libreoffice.part");
    let target = dir.join("libreoffice");
    for old in [&part, &target] {
        if old.exists() {
            fs::remove_dir_all(old).with_context(|| format!("Could not clear {}", old.display()))?;
        }
    }
    unpack(&msi, &part)?;
    ensure!(
        part.join("program/soffice.exe").is_file(),
        "The converter was unpacked but soffice.exe is missing"
    );
    fs::rename(&part, &target)?;
    fs::write(
        marker(dir),
        serde_json::to_vec_pretty(&serde_json::json!({"version": VERSION, "sha256": SHA256}))?,
    )?;
    // The installer is no longer needed once unpacked.
    let _ = fs::remove_file(&msi);
    Ok(())
}

fn download(
    client: &reqwest::blocking::Client,
    url: &str,
    msi: &Path,
    drop_if_slow: bool,
) -> Result<()> {
    let part = msi.with_extension("msi.part");
    let mut have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have > SIZE {
        let _ = fs::remove_file(&part);
        have = 0;
    }
    let mut request = client.get(url);
    if have > 0 {
        request = request.header("Range", format!("bytes={have}-"));
    }
    let mut response = request
        .send()
        .with_context(|| format!("Could not reach {}", url.split('/').nth(2).unwrap_or(url)))?;
    let status = response.status().as_u16();
    if status != 416 {
        ensure!(status == 200 || status == 206, "Download failed (HTTP {status})");
        if status == 200 && have > 0 {
            have = 0; // The server ignored the range request: start over.
        }
        let mut out = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(have > 0)
            .truncate(have == 0)
            .open(&part)?;
        let mut buffer = vec![0u8; 256 * 1024];
        let mut written = have;
        let (started, start_bytes) = (std::time::Instant::now(), have);
        loop {
            if CANCEL.load(Ordering::Relaxed) {
                bail!("CANCELLED: download cancelled. Progress is kept and resumes next time.");
            }
            let elapsed = started.elapsed();
            if drop_if_slow
                && elapsed > GRACE
                && (written - start_bytes) / elapsed.as_secs().max(1) < MIN_BYTES_PER_SECOND
            {
                out.flush()?;
                bail!("This download server is slow; trying another one");
            }
            let count = response
                .read(&mut buffer)
                .context("The download was interrupted. Try again; it resumes where it stopped.")?;
            if count == 0 {
                break;
            }
            out.write_all(&buffer[..count])?;
            written += count as u64;
            set(|s| s.downloaded = written.min(SIZE));
        }
        out.flush()?;
    }
    ensure!(
        fs::metadata(&part).map(|m| m.len()).unwrap_or(0) == SIZE,
        "The download was incomplete"
    );
    set(|s| s.phase = "verifying");
    if crate::storage::hash_file(&part)? != SHA256 {
        let _ = fs::remove_file(&part);
        bail!("Checksum mismatch: the downloaded file was removed");
    }
    fs::rename(&part, msi)?;
    Ok(())
}

/// Administrative install: unpacks the MSI into `target` without installing.
#[cfg(windows)]
fn unpack(msi: &Path, target: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    fs::create_dir_all(target)?;
    let mut command = crate::process::command("msiexec.exe");
    // msiexec parses its own command line, so pass it exactly as written.
    command.raw_arg(format!(
        "/a \"{}\" /qn TARGETDIR=\"{}\"",
        crate::process::native_path(msi).display(),
        crate::process::native_path(target).display()
    ));
    crate::process::run(command, Duration::from_secs(1500), &CANCEL)
        .context("Unpacking the PowerPoint converter failed")?;
    Ok(())
}
#[cfg(not(windows))]
fn unpack(_msi: &Path, _target: &Path) -> Result<()> {
    bail!("The PowerPoint converter download is only available on Windows")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_download_facts_are_consistent() {
        assert_eq!(SHA256.len(), 64);
        assert!(FILE_NAME.contains(VERSION));
        assert!(URLS.iter().all(|u| u.starts_with("https://") && u.contains("documentfoundation.org")));
        assert!(installed().is_none() || ROOT.get().is_some());
    }
    #[test]
    #[ignore = "downloads the real 356 MB converter into a temporary folder and converts a deck with it"]
    fn real_download_unpacks_and_converts_a_pptx() {
        let root = std::env::temp_dir().join(format!("ppt2vid-converter-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        init(&root);
        assert!(installed().is_none());
        start().unwrap();
        while status(false).downloading {
            std::thread::sleep(Duration::from_millis(500));
        }
        let state = status(false);
        assert!(state.error.is_empty(), "{}", state.error);
        assert!(state.downloaded_copy);
        let soffice = installed().expect("converter installed");
        println!("converter at {}", soffice.display());
        // Convert a real deck with it.
        let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
        let runtime = crate::process::Runtime::new(resources);
        assert_eq!(runtime.converter().as_deref(), Some(soffice.as_path()));
        let out = root.join("slides");
        let deck = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/five-slides.pptx");
        let pages = crate::import::rasterize(&runtime, &deck, &out, &AtomicBool::new(false)).unwrap();
        println!("rendered {} slide images", pages.len());
        assert_eq!(pages.len(), 5);
        let _ = fs::remove_dir_all(root);
    }
}
