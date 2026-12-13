use anyhow::{bail, Context, Result};
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}
pub fn run(command: Command, timeout: Duration, cancel: &AtomicBool) -> Result<String> {
    run_with_progress(command, timeout, cancel, |_| {})
}
pub fn run_with_progress(
    mut command: Command,
    timeout: Duration,
    cancel: &AtomicBool,
    mut on_line: impl FnMut(&str),
) -> Result<String> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Unable to start local processing tool")?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let (send, receive) = std::sync::mpsc::channel();
    let out = std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout.take(2_000_000));
        let mut data = Vec::new();
        let mut line = Vec::new();
        while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            data.extend_from_slice(&line);
            let _ = send.send(String::from_utf8_lossy(&line).into_owned());
            line.clear();
        }
        data
    });
    let err = std::thread::spawn(move || {
        let mut data = Vec::new();
        let _ = stderr.take(2_000_000).read_to_end(&mut data);
        data
    });
    let started = Instant::now();
    loop {
        for line in receive.try_iter() {
            on_line(&line);
        }
        if cancel.load(Ordering::Relaxed) || started.elapsed() > timeout {
            // Kill the entire tree, including Chrome/encoder children.
            #[cfg(windows)]
            {
                let _ = self::command("taskkill.exe")
                    .args(["/PID", &child.id().to_string(), "/T", "/F"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            let _ = child.kill();
            let _ = child.wait();
            bail!(if cancel.load(Ordering::Relaxed) {
                "CANCELLED: operation cancelled"
            } else {
                "TIMEOUT: processing tool exceeded its time limit"
            });
        }
        if let Some(status) = child.try_wait()? {
            let output = String::from_utf8_lossy(&out.join().unwrap_or_default()).into_owned();
            for line in receive.try_iter() {
                on_line(&line);
            }
            let errors = String::from_utf8_lossy(&err.join().unwrap_or_default()).into_owned();
            if !status.success() {
                bail!(
                    "Local tool failed ({status}): {}",
                    errors.chars().take(1400).collect::<String>()
                );
            }
            return Ok(output);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
#[derive(Clone)]
pub struct Runtime {
    pub resources: PathBuf,
    pub converter_override: Arc<Mutex<Option<PathBuf>>>,
}
pub fn native_path(path: &Path) -> PathBuf {
    let display = path.to_string_lossy();
    if let Some(regular) = display.strip_prefix(r"\\?\") {
        PathBuf::from(regular)
    } else {
        path.to_path_buf()
    }
}
impl Runtime {
    pub fn new(resources: PathBuf) -> Self {
        Self {
            resources,
            converter_override: Arc::new(Mutex::new(None)),
        }
    }
    pub fn tool(&self, name: &str) -> Result<PathBuf> {
        if matches!(name, "ffmpeg" | "ffprobe") {
            let compositor = self
                .resources
                .join("runtime/compositor")
                .join(format!("{name}.exe"));
            if compositor.is_file() {
                return Ok(compositor);
            }
        }
        let bundled = self.resources.join("runtime").join(format!("{name}.exe"));
        if bundled.is_file() {
            return Ok(bundled);
        }
        bail!("DEPENDENCY_MISSING: bundled {name}.exe is missing. Run npm run prepare:runtime and rebuild.")
    }
    pub fn converter(&self) -> Option<PathBuf> {
        if let Some(path) = self
            .converter_override
            .lock()
            .unwrap()
            .as_ref()
            .filter(|p| p.is_file())
        {
            return Some(path.clone());
        }
        // A converter the app downloaded itself comes first; it is known to work.
        if let Some(path) = crate::converter_download::installed() {
            return Some(path);
        }
        let candidates = [
            self.resources
                .parent()
                .unwrap_or(Path::new("."))
                .join("vendor/libreoffice/program/soffice.exe"),
            PathBuf::from("C:/Program Files/LibreOffice/program/soffice.exe"),
            PathBuf::from("C:/Program Files (x86)/LibreOffice/program/soffice.exe"),
        ];
        candidates.into_iter().find(|p| p.is_file())
    }
    pub fn render(
        &self,
        project: &Path,
        timeline: &Path,
        output: &Path,
        cancel: &AtomicBool,
    ) -> Result<String> {
        self.render_with_progress(project, timeline, output, cancel, |_| {})
    }
    pub fn render_with_progress(
        &self,
        project: &Path,
        timeline: &Path,
        output: &Path,
        cancel: &AtomicBool,
        mut on_progress: impl FnMut(f64),
    ) -> Result<String> {
        let compiled: crate::domain::Timeline = serde_json::from_slice(&fs::read(timeline)?)?;
        if crate::flat_render::supported(&compiled) && self.tool("flat-ffmpeg").is_ok() {
            let result = crate::flat_render::render(
                self,
                project,
                &compiled,
                output,
                cancel,
                &mut on_progress,
            );
            if result.is_ok() || cancel.load(Ordering::Relaxed) {
                let _ = fs::write(
                    project.join("timeline/render-report.json"),
                    br#"{"backend":"native-ffmpeg"}"#,
                );
                return result;
            }
            // A native filter/codec failure can use the existing renderer.
        }
        let _ = fs::write(
            project.join("timeline/render-report.json"),
            br#"{"backend":"remotion"}"#,
        );
        let mut cmd = command(self.tool("node")?);
        cmd.arg(native_path(&self.resources.join("worker/worker.cjs")))
            .arg("render")
            .arg(native_path(project))
            .arg(native_path(timeline))
            .arg(native_path(output))
            .arg(native_path(&self.resources));
        cmd.env_clear();
        for key in [
            "SystemRoot",
            "WINDIR",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "LOCALAPPDATA",
        ] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
        cmd.env("PATH", self.resources.join("runtime"));
        run_with_progress(cmd, Duration::from_secs(3600), cancel, |line| {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                if v["type"] == "progress" {
                    if let Some(p) = v["progress"].as_f64().filter(|p| (0.0..=1.0).contains(p)) {
                        on_progress(p);
                    }
                }
            }
        })
    }
}
pub fn cancellation() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}
