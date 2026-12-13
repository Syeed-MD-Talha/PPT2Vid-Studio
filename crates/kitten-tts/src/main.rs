use anyhow::{ensure, Context, Result};
use clap::Parser;
use rust_kitten_tts::{KittenEngine, VOICES};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Parser)]
#[command(
    version,
    about = "Generate English speech using Kitten Nano on CPU, directly in Rust"
)]
struct Args {
    #[arg(long, default_value = "assets")]
    assets: PathBuf,
    #[arg(long, conflicts_with = "text_file")]
    text: Option<String>,
    #[arg(long)]
    text_file: Option<PathBuf>,
    #[arg(long, default_value = "Jasper")]
    voice: String,
    #[arg(long, default_value_t = 1.0, allow_hyphen_values = true)]
    speed: f32,
    #[arg(long, default_value_t = 2)]
    threads: usize,
    #[arg(long, default_value = "outputs/kitten.wav")]
    output: PathBuf,
    #[arg(long)]
    play: bool,
    #[arg(long)]
    list_voices: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.list_voices {
        println!("{}", VOICES.join(", "));
        return Ok(());
    }
    ensure!(
        VOICES.contains(&args.voice.as_str()),
        "Unknown voice. Choose: {}",
        VOICES.join(", ")
    );
    ensure!(
        args.speed.is_finite() && (0.5..=2.0).contains(&args.speed),
        "Speed must be between 0.5 and 2.0"
    );
    let text = if let Some(path) = &args.text_file {
        std::fs::read_to_string(path).with_context(|| format!("Cannot read {}", path.display()))?
    } else {
        args.text
            .clone()
            .unwrap_or_else(|| include_str!("../sample.txt").to_owned())
    };
    let text = text.trim_start_matches('\u{feff}').trim();
    ensure!(
        !text.is_empty() && !text.contains('\0'),
        "Provide nonempty text without NUL characters"
    );
    // WAV and JSON outputs must not overwrite the narration source.
    if let Some(source) = &args.text_file {
        let source = source.canonicalize()?;
        let cwd = std::env::current_dir()?;
        let output = if args.output.is_absolute() {
            args.output.clone()
        } else {
            cwd.join(&args.output)
        };
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent)?;
            let output = parent
                .canonicalize()?
                .join(output.file_name().context("Invalid output")?);
            ensure!(
                source != output && source != output.with_extension("json"),
                "Output would overwrite the input file"
            );
        }
    }
    let started = Instant::now();
    println!("Loading Kitten Nano on CPU ({} threads)...", args.threads);
    let mut engine = KittenEngine::load(&args.assets, args.threads)?;
    let load_seconds = started.elapsed().as_secs_f64();
    let stats = engine.synthesize_to_wav(text, &args.voice, args.speed, &args.output)?;
    let mut report = serde_json::to_value(&stats)?;
    report["load_setup_seconds"] = load_seconds.into();
    report["text_characters"] = text.chars().count().into();
    report["output"] = args.output.display().to_string().into();
    let metrics = args.output.with_extension("json");
    std::fs::write(&metrics, serde_json::to_string_pretty(&report)? + "\n")?;
    println!("Saved: {}", args.output.display());
    println!(
        "Load: {load_seconds:.2}s | Generate/save: {:.2}s | Audio: {:.2}s | RTF: {:.3}",
        stats.generate_save_seconds, stats.audio_seconds, stats.real_time_factor
    );
    println!("Metrics: {}", metrics.display());
    if args.play {
        play(&args.output)?;
    }
    Ok(())
}

#[cfg(windows)]
fn play(path: &std::path::Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command",
               "$ErrorActionPreference='Stop'; $p=New-Object System.Media.SoundPlayer; try { $p.SoundLocation=$env:KITTEN_PLAY_WAV; $p.Load(); $p.PlaySync() } finally { $p.Dispose() }"])
        .env("KITTEN_PLAY_WAV", path.canonicalize()?)
        .creation_flags(0x08000000)
        .status()?;
    ensure!(status.success(), "WAV saved, but playback failed");
    Ok(())
}

#[cfg(not(windows))]
fn play(path: &std::path::Path) -> Result<()> {
    println!(
        "Open {} in an audio player (--play is Windows-only).",
        path.display()
    );
    Ok(())
}
