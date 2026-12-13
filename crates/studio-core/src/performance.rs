use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Best-effort diagnostic metadata; never records text, URLs or credentials.
pub(crate) fn record(
    root: &Path,
    job: &str,
    stage: &str,
    elapsed: Duration,
    details: serde_json::Value,
) {
    let _ = (|| -> anyhow::Result<()> {
        uuid::Uuid::parse_str(job)?;
        let directory = root.join("performance");
        fs::create_dir_all(&directory)?;
        let path = directory.join(format!("{job}.json"));
        let mut report = fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .unwrap_or_else(|| serde_json::json!({"schema_version":1,"job_id":job}));
        report[stage] = serde_json::json!({"seconds":elapsed.as_secs_f64(),"details":details});
        report["updated_at"] =
            serde_json::json!(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs());
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(&report)?)?;
        fs::rename(temporary, path)?;
        Ok(())
    })();
}

pub(crate) fn speech_workers(tasks: usize) -> usize {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    workers_for(tasks, cpus, available_memory())
}
pub(crate) fn summary(root: &Path, job: &str) -> Option<String> {
    uuid::Uuid::parse_str(job).ok()?;
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join(format!("performance/{job}.json"))).ok()?)
            .ok()?;
    let mut parts = Vec::new();
    for (stage, label) in [
        ("ai", "Scripts"),
        ("speech", "Voiceover"),
        ("export", "Export"),
    ] {
        if let Some(seconds) = report[stage]["seconds"].as_f64() {
            let seconds = seconds.round() as u64;
            let cached = if stage == "export" && report[stage]["details"]["cache_hit"] == true {
                " (reused)"
            } else {
                ""
            };
            parts.push(format!(
                "{label} {}:{:02}{cached}",
                seconds / 60,
                seconds % 60
            ));
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}
fn workers_for(tasks: usize, cpus: usize, free: Option<u64>) -> usize {
    if tasks > 1 && cpus >= 4 && free.is_some_and(|b| b >= 1536 * 1024 * 1024) {
        2
    } else {
        1
    }
}
fn available_memory() -> Option<u64> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut memory: MEMORYSTATUSEX = std::mem::zeroed();
        memory.dwLength = std::mem::size_of_val(&memory) as u32;
        if GlobalMemoryStatusEx(&mut memory) != 0 {
            return Some(memory.ullAvailPhys);
        }
    }
    None
}
#[cfg(test)]
mod tests {
    #[test]
    fn low_memory_and_small_jobs_stay_serial() {
        let gib = 1024 * 1024 * 1024;
        assert_eq!(super::workers_for(20, 16, Some(2 * gib)), 2);
        assert_eq!(super::workers_for(20, 16, Some(gib)), 1);
        assert_eq!(super::workers_for(1, 16, Some(8 * gib)), 1);
        assert_eq!(super::workers_for(20, 2, Some(8 * gib)), 1);
        assert_eq!(super::workers_for(20, 16, None), 1);
    }
}
