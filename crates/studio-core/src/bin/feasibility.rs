use anyhow::{ensure, Result};
use rust_kitten_tts::KittenEngine;
use std::{fs, sync::atomic::AtomicBool, time::Instant};
use studio_core::{import, process::Runtime};
fn memory_mib() -> f64 {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::{
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::GetCurrentProcess,
        };
        let mut info: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        info.cb = std::mem::size_of_val(&info) as u32;
        if GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut info,
            std::mem::size_of_val(&info) as u32,
        ) != 0
        {
            return info.PeakWorkingSetSize as f64 / 1048576.;
        }
    }
    0.
}
fn main() -> Result<()> {
    let cwd = std::env::current_dir()?;
    let runtime = Runtime::new(cwd.join("resources"));
    let action = std::env::args().nth(1).unwrap_or("tts".into());
    fs::create_dir_all("artifacts/m0")?;
    let cancel = AtomicBool::new(false);
    match action.as_str() {
        "tts" => {
            let started = Instant::now();
            let mut engine = KittenEngine::load(runtime.resources.join("models/mini"), 2)?;
            let load = started.elapsed().as_secs_f64();
            let sentence="This local speech engine turns presentation scripts into clear spoken narration on your own computer.";
            let words: Vec<_> = sentence.split_whitespace().collect();
            let mut results = Vec::new();
            for voice in ["Jasper", "Luna"] {
                for count in [15, 150, 500] {
                    let text = words
                        .iter()
                        .cycle()
                        .take(count)
                        .copied()
                        .collect::<Vec<_>>()
                        .join(" ")
                        + ".";
                    let path = format!("artifacts/m0/{voice}-{count}.wav");
                    let stats = engine.synthesize_to_wav(&text, voice, 1., &path)?;
                    let reader = hound::WavReader::open(&path)?;
                    ensure!(
                        reader.spec().sample_rate == 24000
                            && reader.spec().channels == 1
                            && reader.duration() > 0,
                        "Invalid WAV"
                    );
                    println!(
                        "{voice} {count} words: {:.2}s generate, {:.2}s audio, RTF {:.3}",
                        stats.generate_save_seconds, stats.audio_seconds, stats.real_time_factor
                    );
                    results.push(serde_json::json!({"words":count,"stats":stats,"peak_working_set_mib":memory_mib()}));
                }
            }
            fs::write(
                "artifacts/m0/tts-benchmark.json",
                serde_json::to_vec_pretty(
                    &serde_json::json!({"cold_load_seconds":load,"threads":2,"logical_processors":std::thread::available_parallelism()?.get(),"processor":std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default(),"runs":results}),
                )?,
            )?;
        }
        "import" => {
            let source = cwd.join("tests/fixtures/five-slides.pptx");
            let slides = import::extract_pptx(&source)?;
            ensure!(slides.len() == 5, "Expected five slides");
            ensure!(
                slides
                    .iter()
                    .all(|s| !s.notes.is_empty() && !s.text.is_empty()),
                "Missing notes/text"
            );
            let images =
                import::rasterize(&runtime, &source, &cwd.join("artifacts/m0/slides"), &cancel)?;
            ensure!(images.len() == 5, "Missing slide images");
            fs::write(
                "artifacts/m0/extracted-slides.json",
                serde_json::to_vec_pretty(&slides)?,
            )?;
            // Rasterize the converter's PDF separately to prove direct PDF import too.
            let pdf = cwd.join("artifacts/m0/slides/five-slides.pdf");
            let pages = import::rasterize(
                &runtime,
                &pdf,
                &cwd.join("artifacts/m0/pdf-slides"),
                &cancel,
            )?;
            ensure!(pages.len() == 5, "PDF page count mismatch");
            println!("PPTX extraction, notes, grouped fallback, conversion and direct PDF rendering: 5 pages each.");
        }
        "render" => {
            let output = cwd.join("artifacts/m0/ten-seconds.mp4");
            studio_core::feasibility::demo(
                &runtime,
                &cwd.join("artifacts/m0/demo"),
                &output,
                &cancel,
            )?;
            println!("{}", output.display());
        }
        _ => anyhow::bail!("Use tts, import or render"),
    }
    Ok(())
}
