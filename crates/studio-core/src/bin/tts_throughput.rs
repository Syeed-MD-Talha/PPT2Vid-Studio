//! Local synthetic throughput probe; never reads projects or provider credentials.
use anyhow::{ensure, Context, Result};
use rust_kitten_tts::KittenEngine;
use std::{path::PathBuf, sync::Barrier, time::Instant};

fn main() -> Result<()> {
    let arguments: Vec<_> = std::env::args().collect();
    let workers: usize = arguments
        .get(1)
        .context("Supply workers and threads")?
        .parse()?;
    let threads: usize = arguments
        .get(2)
        .context("Supply workers and threads")?
        .parse()?;
    ensure!(
        (1..=4).contains(&workers) && (1..=8).contains(&threads),
        "Invalid probe size"
    );
    let root = std::env::current_dir()?;
    let output = root.join(format!("artifacts/performance/tts-{workers}x{threads}"));
    std::fs::create_dir_all(&output)?;
    let texts = [
        "This presentation explains how the system receives a request and checks the available information.",
        "The next slide shows the main components and describes how they work together in practice.",
        "Each task receives a priority before the workers begin processing the incoming queue of requests.",
        "These results compare the measured response times and highlight the most useful improvements.",
        "The application stores the completed audio locally so that later exports can reuse the same recordings.",
        "A final review confirms that the narration matches the slide and that the captions remain synchronized.",
        "The diagram introduces the sequence of actions from the first input to the final output.",
        "We can now examine the example and explain what the audience should learn from this demonstration.",
    ];
    let wall = Instant::now();
    let mut engines = Vec::new();
    for _ in 0..workers {
        engines.push(KittenEngine::load(
            root.join("resources/models/mini"),
            threads,
        )?);
    }
    let load_seconds = wall.elapsed().as_secs_f64();
    let barrier = Barrier::new(workers);
    let generated = Instant::now();
    let runs = std::thread::scope(|scope| -> Result<Vec<_>> {
        let mut handles = Vec::new();
        for (worker, mut engine) in engines.into_iter().enumerate() {
            let barrier = &barrier;
            let output = &output;
            let texts = &texts;
            handles.push(scope.spawn(move || -> Result<Vec<_>> {
                barrier.wait();
                let mut runs = Vec::new();
                for index in (worker..texts.len()).step_by(workers) {
                    let path: PathBuf = output.join(format!("clip-{index}.wav"));
                    let stats = engine.synthesize_to_wav(texts[index], "Jasper", 1., &path)?;
                    let reader = hound::WavReader::open(path)?;
                    ensure!(
                        reader.spec().sample_rate == 24000 && reader.duration() > 0,
                        "Invalid output"
                    );
                    runs.push(stats);
                }
                Ok(runs)
            }));
        }
        let mut runs = Vec::new();
        for handle in handles {
            runs.extend(
                handle
                    .join()
                    .map_err(|_| anyhow::anyhow!("Probe worker panicked"))??,
            );
        }
        Ok(runs)
    })?;
    let generation_seconds = generated.elapsed().as_secs_f64();
    let audio_seconds: f64 = runs.iter().map(|s| s.audio_seconds).sum();
    let result = serde_json::json!({
        "workers": workers, "threads_per_worker": threads,
        "clips": runs.len(), "load_seconds": load_seconds,
        "generation_seconds": generation_seconds, "audio_seconds": audio_seconds,
        "throughput_rtf": generation_seconds / audio_seconds,
        "wall_seconds": wall.elapsed().as_secs_f64(),
        "logical_processors": std::thread::available_parallelism()?.get(),
        "runs": runs,
    });
    std::fs::write(
        output.join("report.json"),
        serde_json::to_vec_pretty(&result)?,
    )?;
    println!("workers={workers} threads={threads} generation={generation_seconds:.3}s audio={audio_seconds:.3}s RTF={:.3}", generation_seconds / audio_seconds);
    Ok(())
}
