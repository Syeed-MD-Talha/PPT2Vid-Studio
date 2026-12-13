//! Exercise the production renderer against an existing local test timeline.
use anyhow::{Context, Result};
use std::{path::PathBuf, sync::atomic::AtomicBool, time::Instant};
fn main() -> Result<()> {
    let arguments: Vec<_> = std::env::args().collect();
    let root = PathBuf::from(
        arguments
            .get(1)
            .context("Supply project directory and output MP4")?,
    )
    .canonicalize()?;
    let output = PathBuf::from(arguments.get(2).context("Supply output MP4")?);
    let runtime = studio_core::process::Runtime::new(std::env::current_dir()?.join("resources"));
    let started = Instant::now();
    runtime.render(
        &root,
        &root.join("timeline/compiled.json"),
        &output,
        &AtomicBool::new(false),
    )?;
    let seconds = started.elapsed().as_secs_f64();
    let report = serde_json::json!({"seconds":seconds,"renderer":serde_json::from_slice::<serde_json::Value>(&std::fs::read(root.join("timeline/render-report.json"))?)?});
    std::fs::write(
        output.with_extension("json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("{}", report);
    Ok(())
}
