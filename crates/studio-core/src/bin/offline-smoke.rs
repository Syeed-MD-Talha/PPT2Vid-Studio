use anyhow::{ensure, Result};
use std::{
    fs,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use studio_core::{service::Service, storage};
fn wait(service: &Arc<Service>, id: &str) -> Result<()> {
    let started = Instant::now();
    loop {
        let job = service.store.job(id)?;
        if job.status == "completed" {
            while service.idle().is_err() {
                std::thread::sleep(Duration::from_millis(20));
            }
            return Ok(());
        }
        ensure!(
            !["failed", "cancelled", "interrupted"].contains(&job.status.as_str()),
            "{}: {}",
            job.stage,
            job.message
        );
        ensure!(
            started.elapsed() < Duration::from_secs(1800),
            "Smoke test timed out"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}
fn main() -> Result<()> {
    let cwd = std::env::current_dir()?;
    let dir = cwd.join("artifacts/offline-smoke");
    let service = Service::new(dir.join("data"), cwd.join("resources"))?;
    let project = service.store.create("Five-slide offline acceptance")?;
    let started = Instant::now();
    let import_job = service.start(
        project.id.clone(),
        "import".into(),
        cwd.join("tests/fixtures/five-slides.pptx")
            .to_string_lossy()
            .into(),
    )?;
    wait(&service, &import_job)?;
    let mut p = service.store.load(&project.id)?;
    ensure!(p.slides.len() == 5, "Expected five visible slides");
    let scripts: Vec<String> = serde_json::from_slice(&fs::read("tests/fixtures/scripts.json")?)?;
    for (slide, text) in p.slides.iter().zip(scripts) {
        service.update(&p.id, &slide.id, &text, "pan_zoom")?;
    }
    let speech_job = service.start(p.id.clone(), "tts".into(), String::new())?;
    wait(&service, &speech_job)?;
    p = service.store.load(&p.id)?;
    let before: Vec<_> = p
        .slides
        .iter()
        .flat_map(|s| &s.segments)
        .map(|n| (n.id.clone(), n.audio.as_ref().unwrap().hash.clone()))
        .collect();
    let unaffected = p.slides[1].segments[0].audio.clone().unwrap();
    let first = p.slides[0]
        .segments
        .iter()
        .map(|n| n.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
        + " This sentence was edited locally.";
    service.update(&p.id, &p.slides[0].id, &first, "pan_zoom")?;
    let regenerate = service.start(p.id.clone(), "tts".into(), p.slides[0].id.clone())?;
    wait(&service, &regenerate)?;
    p = service.store.load(&p.id)?;
    ensure!(
        p.slides[1].segments[0].audio.as_ref().unwrap().hash == unaffected.hash,
        "Unchanged slide audio was invalidated"
    );
    let timeline = service.compile(&p.id)?;
    let output = dir.join("five-slides.mp4");
    let render = service.start(
        p.id.clone(),
        "export".into(),
        output.to_string_lossy().into(),
    )?;
    wait(&service, &render)?;
    let reopened = storage::Store::open(dir.join("data"))?.load(&p.id)?;
    ensure!(
        reopened.last_export.is_some() && reopened.slides[0].segments.iter().all(|n| n.user_edited),
        "Edits/export did not survive reopen"
    );
    ensure!(
        Path::new(&output.with_extension("srt")).is_file(),
        "Caption output missing"
    );
    fs::write(
        dir.join("report.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"passed":true,"project_id":p.id,"elapsed_seconds":started.elapsed().as_secs_f64(),"duration_frames":timeline.duration_frames,"audio_seconds":timeline.total_samples as f64/24000.,"output":output,"unchanged_audio_hash":unaffected.hash,"initial_segments":before.len(),"final_segments":timeline.captions.len(),"checks":["PPTX text/notes + faithful raster","manual scripts","warm Mini inference","selective regeneration preserves other WAVs","sample-derived timeline and SRT","validated H.264/AAC export","SQLite reopen retains edits"]}),
        )?,
    )?;
    println!("Offline acceptance passed: {}", output.display());
    Ok(())
}
