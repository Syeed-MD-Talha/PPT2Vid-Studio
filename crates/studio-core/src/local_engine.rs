//! Built-in offline vision engine: a private llama.cpp server running Qwen3.5 2B
//! (Apache-2.0) with its image encoder. Nothing here needs Ollama or any other
//! installed software. The model is chosen for reading accuracy; users who need
//! speed can use a cloud provider instead.
//!
//! * The server binary is bundled in `resources/runtime/llama` (see
//!   `scripts/fetch-llama.ps1`).
//! * The model files are downloaded once, on request, into the app data folder
//!   and verified with SHA-256 before use.
//! * The server listens only on 127.0.0.1 and is stopped when the app exits.
use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock,
    },
    time::{Duration, Instant},
};

pub const PORT: u16 = 18491;
pub const BASE_URL: &str = "http://127.0.0.1:18491/v1";
pub const MODEL_ID: &str = "qwen3.5-2b";
const REPO: &str = "unsloth/Qwen3.5-2B-GGUF";
const REVISION: &str = "f6d5376be1edb4d416d56da11e5397a961aca8ae";
/// Folders of earlier built-in models, removed once the current one is verified.
const RETIRED_MODELS: [&str; 1] = ["lfm2-vl-1.6b"];

struct ModelFile {
    name: &'static str,
    size: u64,
    sha256: &'static str,
}
const MODEL: ModelFile = ModelFile {
    name: "Qwen3.5-2B-Q8_0.gguf",
    size: 2_012_012_800,
    sha256: "1b04acba824817554f4ce23639bc8495ff70453b8fcb047900c731521021f2c1",
};
const PROJECTOR: ModelFile = ModelFile {
    name: "mmproj-F16.gguf",
    size: 668_227_264,
    sha256: "7035e9cb8d7c6a9681d07eef9a364783e86ea4cd73faab2eabb4f43a101830c7",
};
const FILES: [&ModelFile; 2] = [&MODEL, &PROJECTOR];

static PATHS: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
static SERVER: Mutex<Option<Child>> = Mutex::new(None);
static DOWNLOAD: Mutex<Progress> = Mutex::new(Progress::new());
static CANCEL_DOWNLOAD: AtomicBool = AtomicBool::new(false);

struct Progress {
    running: bool,
    downloaded: u64,
    error: String,
}
impl Progress {
    const fn new() -> Self {
        Self {
            running: false,
            downloaded: 0,
            error: String::new(),
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Status {
    /// The bundled llama.cpp server is present.
    pub engine_ready: bool,
    /// Both model files were downloaded and verified.
    pub model_ready: bool,
    pub downloading: bool,
    pub downloaded: u64,
    pub total: u64,
    pub error: String,
}

/// Records where the bundled runtime and the user's data folder are.
pub fn init(resources: &Path, data_root: &Path) {
    let _ = PATHS.set((resources.to_path_buf(), data_root.to_path_buf()));
}
fn paths() -> Result<&'static (PathBuf, PathBuf)> {
    PATHS
        .get()
        .context("The built-in local model is not initialised")
}
fn server_exe() -> Result<PathBuf> {
    Ok(paths()?.0.join("runtime/llama/llama-server.exe"))
}
fn model_dir() -> Result<PathBuf> {
    Ok(paths()?.1.join("models").join(MODEL_ID))
}
fn marker(dir: &Path) -> PathBuf {
    dir.join("verified.json")
}
fn total_bytes() -> u64 {
    FILES.iter().map(|f| f.size).sum()
}
fn files_present(dir: &Path) -> bool {
    FILES.iter().all(|f| {
        fs::metadata(dir.join(f.name)).is_ok_and(|m| m.is_file() && m.len() == f.size)
    })
}
/// A model is trusted only after a full SHA-256 check recorded in `verified.json`.
fn model_verified(dir: &Path) -> bool {
    files_present(dir)
        && fs::read(marker(dir))
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .is_some_and(|v| v["revision"] == REVISION)
}

pub fn status() -> Status {
    let (engine_ready, model_ready) = match (server_exe(), model_dir()) {
        (Ok(exe), Ok(dir)) => (exe.is_file(), model_verified(&dir)),
        _ => (false, false),
    };
    let progress = DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner());
    Status {
        engine_ready,
        model_ready,
        downloading: progress.running,
        downloaded: if model_ready {
            total_bytes()
        } else {
            progress.downloaded
        },
        total: total_bytes(),
        error: progress.error.clone(),
    }
}

fn set_progress(update: impl FnOnce(&mut Progress)) {
    update(&mut DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner()));
}

/// Starts the one-time model download on a background thread. Poll [`status`].
pub fn start_download() -> Result<()> {
    let dir = model_dir()?;
    {
        let mut progress = DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner());
        if progress.running {
            return Ok(());
        }
        *progress = Progress::new();
        progress.running = true;
    }
    CANCEL_DOWNLOAD.store(false, Ordering::Relaxed);
    std::thread::spawn(move || {
        let result = download_all(&dir);
        set_progress(|p| {
            p.running = false;
            if let Err(e) = result {
                p.error = format!("{e:#}");
            }
        });
    });
    Ok(())
}
pub fn cancel_download() {
    CANCEL_DOWNLOAD.store(true, Ordering::Relaxed);
}

pub(crate) fn download_client() -> Result<reqwest::blocking::Client> {
    Ok(reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .timeout(None)
        // Hugging Face serves files from a CDN. Follow redirects, HTTPS only.
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.url().scheme() == "https" && attempt.previous().len() < 5 {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()?)
}
fn download_all(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let client = download_client()?;
    let mut finished = 0u64;
    for file in FILES {
        let path = dir.join(file.name);
        let intact = fs::metadata(&path).is_ok_and(|m| m.len() == file.size)
            && crate::storage::hash_file(&path)? == file.sha256;
        if !intact {
            download_file(&client, file, &path, finished)?;
        }
        finished += file.size;
        set_progress(|p| p.downloaded = finished);
    }
    fs::write(
        marker(dir),
        serde_json::to_vec_pretty(&serde_json::json!({
            "model": REPO,
            "revision": REVISION,
            "files": FILES.iter().map(|f| serde_json::json!({"name": f.name, "sha256": f.sha256})).collect::<Vec<_>>(),
        }))?,
    )?;
    // Free the disk space of models this version no longer uses. Only the known,
    // app-owned folders inside the models directory are touched.
    if let Some(models) = dir.parent() {
        for retired in RETIRED_MODELS {
            let old = models.join(retired);
            if old != dir && old.is_dir() {
                let _ = fs::remove_dir_all(old);
            }
        }
    }
    Ok(())
}
fn download_file(
    client: &reqwest::blocking::Client,
    file: &ModelFile,
    path: &Path,
    finished: u64,
) -> Result<()> {
    let part = path.with_extension("gguf.part");
    let mut have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have > file.size {
        let _ = fs::remove_file(&part);
        have = 0;
    }
    let url = format!("https://huggingface.co/{REPO}/resolve/{REVISION}/{}", file.name);
    let mut request = client.get(url);
    if have > 0 {
        request = request.header("Range", format!("bytes={have}-"));
    }
    let mut response = request
        .send()
        .context("Could not reach Hugging Face. Check your internet connection and retry; the download resumes.")?;
    let status = response.status().as_u16();
    if status == 416 {
        // The partial file is already complete (or stale); verify below.
    } else {
        ensure!(
            status == 200 || status == 206,
            "Model download failed (HTTP {status}). Retry later."
        );
        if status == 200 && have > 0 {
            have = 0; // Server ignored the range; start over.
        }
        let mut out = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(have > 0)
            .truncate(have == 0)
            .open(&part)?;
        let mut buffer = vec![0u8; 256 * 1024];
        let mut written = have;
        loop {
            if CANCEL_DOWNLOAD.load(Ordering::Relaxed) {
                bail!("CANCELLED: model download cancelled. Progress is kept and resumes next time.");
            }
            let count = response
                .read(&mut buffer)
                .context("The model download was interrupted. Retry; it resumes where it stopped.")?;
            if count == 0 {
                break;
            }
            out.write_all(&buffer[..count])?;
            written += count as u64;
            set_progress(|p| p.downloaded = finished + written.min(file.size));
        }
        out.flush()?;
    }
    ensure!(
        fs::metadata(&part).map(|m| m.len()).unwrap_or(0) == file.size,
        "The model download was incomplete. Retry; it resumes where it stopped."
    );
    if crate::storage::hash_file(&part)? != file.sha256 {
        let _ = fs::remove_file(&part);
        bail!("Checksum mismatch for {}; the partial file was removed. Retry the download.", file.name);
    }
    fs::rename(&part, path)?;
    Ok(())
}

fn health_client() -> Result<reqwest::blocking::Client> {
    Ok(reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(3))
        .no_proxy()
        .build()?)
}
fn healthy(client: &reqwest::blocking::Client) -> bool {
    client
        .get(format!("http://127.0.0.1:{PORT}/health"))
        .send()
        .is_ok_and(|r| r.status().is_success())
}
/// True when the server on our port is running the current model file. A server
/// left over from an earlier version (an older model) must not be reused.
fn serves_current_model(client: &reqwest::blocking::Client) -> bool {
    client
        .get(format!("http://127.0.0.1:{PORT}/v1/models"))
        .send()
        .ok()
        .and_then(|r| r.json::<serde_json::Value>().ok())
        .and_then(|v| v["data"].as_array().cloned())
        .is_some_and(|models| {
            models
                .iter()
                .filter_map(|m| m["id"].as_str())
                .any(|id| id.contains(MODEL.name))
        })
}

/// Makes sure the private server is running and has the model loaded. Safe to call
/// from several worker threads; the first caller starts it and the others wait.
pub fn ensure_running(cancel: &AtomicBool) -> Result<()> {
    let mut guard = SERVER.lock().unwrap_or_else(|e| e.into_inner());
    let client = health_client()?;
    if let Some(child) = guard.as_mut() {
        if child.try_wait()?.is_none() && healthy(&client) {
            return Ok(());
        }
        let _ = child.kill();
        let _ = child.wait();
        *guard = None;
    } else if healthy(&client) {
        // A server from an earlier session of this app is still up on our port.
        ensure!(
            serves_current_model(&client),
            "LOCAL_ENGINE: another program, or an older version of this app's engine, is using port {PORT}. Close other PPT2Vid Studio windows (or restart Windows) and try again."
        );
        return Ok(());
    }
    let exe = server_exe()?;
    ensure!(
        exe.is_file(),
        "DEPENDENCY_MISSING: the bundled local engine is missing. Run npm run prepare:runtime and rebuild."
    );
    let dir = model_dir()?;
    ensure!(
        model_verified(&dir),
        "LOCAL_MODEL_MISSING: download the built-in vision model in Settings first."
    );
    let logs = paths()?.1.join("logs");
    fs::create_dir_all(&logs)?;
    let log_path = logs.join("llama-server.log");
    let log = fs::File::create(&log_path)?;
    let mut command = crate::process::command(&exe);
    command
        .current_dir(exe.parent().context("Local engine folder is missing")?)
        .arg("-m")
        .arg(dir.join(MODEL.name))
        .arg("--mmproj")
        .arg(dir.join(PROJECTOR.name))
        .args(["--host", "127.0.0.1", "--port", &PORT.to_string()])
        // One request at a time; slides are queued by the app.
        .args(["--parallel", "1", "-c", "8192", "--no-webui"])
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log));
    let mut child = command
        .spawn()
        .context("Unable to start the built-in local engine")?;
    bind_to_app_lifetime(&child);
    let started = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("CANCELLED: operation cancelled");
        }
        if let Some(status) = child.try_wait()? {
            let tail = fs::read_to_string(&log_path).unwrap_or_default();
            let tail: String = tail
                .lines()
                .rev()
                .take(6)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n");
            bail!("LOCAL_ENGINE: the built-in engine stopped ({status}). {tail}");
        }
        if healthy(&client) {
            break;
        }
        if started.elapsed() > Duration::from_secs(300) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("LOCAL_ENGINE: the built-in model did not finish loading in 5 minutes.");
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    *guard = Some(child);
    Ok(())
}

/// Stops the private server. Called when the app exits.
pub fn shutdown() {
    let mut guard = SERVER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut child) = guard.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Windows kills the server automatically if the app crashes or is force-closed.
#[cfg(windows)]
fn bind_to_app_lifetime(child: &Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    static JOB: OnceLock<usize> = OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return 0;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        // The handle is intentionally kept open for the life of the process.
        job as usize
    });
    if job != 0 {
        unsafe {
            AssignProcessToJobObject(job as *mut std::ffi::c_void, child.as_raw_handle());
        }
    }
}
#[cfg(not(windows))]
fn bind_to_app_lifetime(_child: &Child) {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_manifest_sizes_add_up() {
        assert_eq!(total_bytes(), 2_012_012_800 + 668_227_264);
        assert!(!RETIRED_MODELS.contains(&MODEL_ID));
        assert!(FILES.iter().all(|f| f.sha256.len() == 64));
    }
    #[test]
    #[ignore = "starts the real bundled engine; needs resources/runtime/llama and network or a downloaded model"]
    fn real_engine_passes_the_app_vision_probe() {
        let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
        let data = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap())
            .join("studio.ppt2vid.desktop");
        init(&resources, &data);
        start_download().unwrap();
        while status().downloading {
            std::thread::sleep(Duration::from_millis(500));
        }
        let state = status();
        assert!(state.error.is_empty(), "{}", state.error);
        assert!(state.engine_ready && state.model_ready);
        let mut config = crate::ai_settings::AiSettings {
            provider: "local".into(),
            ..Default::default()
        };
        config.normalize().unwrap();
        let started = Instant::now();
        let result = crate::vision::test_vision(&config);
        println!("probe finished in {:?}", started.elapsed());
        shutdown();
        result.unwrap();
    }
    #[test]
    fn an_unverified_folder_is_never_trusted() {
        let dir = std::env::temp_dir().join(format!("ppt2vid-local-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        assert!(!model_verified(&dir));
        for f in FILES {
            let file = fs::File::create(dir.join(f.name)).unwrap();
            file.set_len(f.size).unwrap();
        }
        // Right sizes but no verification marker.
        assert!(files_present(&dir));
        assert!(!model_verified(&dir));
        let _ = fs::remove_dir_all(&dir);
    }
}
