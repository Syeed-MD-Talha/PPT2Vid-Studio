//! Reusable CPU KittenTTS Nano engine. Retain one `KittenEngine` in a worker
//! and reuse it for successive slides. No Python interpreter is involved.

mod phonemizer;
mod text;

use anyhow::{ensure, Context, Result};
use ndarray::{s, Array2};
use ndarray_npy::NpzReader;
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const SAMPLE_RATE: u32 = 24_000;
pub const MODEL_FILE: &str = "kitten_tts_mini_v0_8.onnx";
pub const VOICES: [&str; 8] = [
    "Bella", "Jasper", "Luna", "Bruno", "Rosie", "Hugo", "Kiki", "Leo",
];

#[derive(Deserialize)]
struct Config {
    #[serde(rename = "type")]
    model_type: String,
    model_file: String,
    voices: String,
    voice_aliases: HashMap<String, String>,
    speed_priors: HashMap<String, f32>,
}

#[derive(Debug, Serialize)]
pub struct SynthesisStats {
    pub model: &'static str,
    pub device: &'static str,
    pub voice: String,
    pub speed: f32,
    pub threads: usize,
    pub sample_rate: u32,
    pub chunks: usize,
    pub audio_seconds: f64,
    pub generate_save_seconds: f64,
    pub real_time_factor: f64,
}

pub struct KittenEngine {
    session: Session,
    config: Config,
    voices_path: PathBuf,
    threads: usize,
    assets: PathBuf,
}

impl KittenEngine {
    pub fn load(assets: impl AsRef<Path>, threads: usize) -> Result<Self> {
        ensure!(
            (1..=16).contains(&threads),
            "Threads must be between 1 and 16"
        );
        let assets = assets
            .as_ref()
            .canonicalize()
            .context("Asset folder missing; run setup.ps1")?;
        let config: Config = serde_json::from_reader(File::open(assets.join("config.json"))?)?;
        ensure!(
            config.model_type == "ONNX2"
                && config.model_file == MODEL_FILE
                && config.voices == "voices.npz",
            "Expected Kitten Mini 0.8 assets"
        );
        let runtime = if cfg!(windows) {
            "onnxruntime.dll"
        } else if cfg!(target_os = "macos") {
            "libonnxruntime.dylib"
        } else {
            "libonnxruntime.so"
        };
        let runtime = assets.join(runtime);
        ensure!(
            runtime.is_file(),
            "Missing {}; run setup.ps1",
            runtime.display()
        );
        ort::init_from(runtime.display().to_string())
            .with_name("rust-kitten-tts")
            .commit()?;
        phonemizer::initialize(&assets)?;
        let session = Session::builder()?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .with_intra_threads(threads)?
            .with_inter_threads(1)?
            .commit_from_file(assets.join(MODEL_FILE))?;
        Ok(Self {
            session,
            voices_path: assets.join("voices.npz"),
            config,
            threads,
            assets,
        })
    }

    /// Emit one completed sentence/chunk at a time; callers can write, play,
    /// or forward it to Tauri. Memory does not grow with narration duration.
    pub fn synthesize_chunks(
        &mut self,
        text: &str,
        voice: &str,
        speed: f32,
        mut consume: impl FnMut(&[f32]) -> Result<()>,
    ) -> Result<usize> {
        ensure!(!text.trim().is_empty(), "Text must not be empty");
        ensure!(!text.contains('\0'), "Text must not contain NUL characters");
        ensure!(
            speed.is_finite() && (0.5..=2.0).contains(&speed),
            "Speed must be between 0.5 and 2.0"
        );
        let voice_id = self
            .config
            .voice_aliases
            .get(voice)
            .context("Unknown voice; use --list-voices")?;
        let prior = *self.config.speed_priors.get(voice_id).unwrap_or(&1.0);
        let mut archive = NpzReader::new(File::open(&self.voices_path)?)?;
        let styles: Array2<f32> = archive.by_name(&format!("{voice_id}.npy"))?;
        ensure!(
            styles.nrows() > 0 && styles.ncols() > 0,
            "Voice style matrix is empty"
        );
        let mut count = 0;
        for chunk in text::chunks(text) {
            let phonemes = phonemizer::phonemize(&chunk)?;
            let ids = text::tokens(&phonemes);
            ensure!(ids.len() > 3, "No supported phonemes in input");
            ensure!(
                ids.len() <= 512,
                "Phoneme input exceeds 512 tokens; use shorter sentences"
            );
            let row = chunk.chars().count().min(styles.nrows() - 1);
            let style = styles.slice(s![row..row + 1, ..]).to_owned();
            let outputs = self.session.run(ort::inputs! {
                "input_ids" => Tensor::from_array(([1usize, ids.len()], ids.into_boxed_slice()))?,
                "style" => Tensor::from_array(style)?,
                "speed" => Tensor::from_array(([1usize], vec![speed * prior].into_boxed_slice()))?,
            })?;
            let (_, samples) = outputs[0].try_extract_tensor::<f32>()?;
            // Match the model wrapper's removal of decoder padding.
            ensure!(samples.len() > 5000, "Model returned no usable audio");
            let samples = &samples[..samples.len() - 5000];
            ensure!(
                samples.iter().all(|x| x.is_finite()),
                "Model produced non-finite samples"
            );
            consume(samples)?;
            count += 1;
        }
        ensure!(count > 0, "No audio was generated");
        Ok(count)
    }

    pub fn synthesize_to_wav(
        &mut self,
        text: &str,
        voice: &str,
        speed: f32,
        output: impl AsRef<Path>,
    ) -> Result<SynthesisStats> {
        self.synthesize_to_wav_cancellable(
            text,
            voice,
            speed,
            output,
            &std::sync::atomic::AtomicBool::new(false),
        )
    }
    pub fn synthesize_to_wav_cancellable(
        &mut self,
        text: &str,
        voice: &str,
        speed: f32,
        output: impl AsRef<Path>,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<SynthesisStats> {
        ensure!(
            !cancel.load(std::sync::atomic::Ordering::Relaxed),
            "CANCELLED: speech generation cancelled"
        );
        ensure!(
            !text.trim().is_empty() && !text.contains('\0'),
            "Provide nonempty text without NUL characters"
        );
        ensure!(
            self.config.voice_aliases.contains_key(voice),
            "Unknown voice; use --list-voices"
        );
        ensure!(
            speed.is_finite() && (0.5..=2.0).contains(&speed),
            "Speed must be between 0.5 and 2.0"
        );
        let output = output.as_ref();
        ensure!(
            output
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("wav")),
            "Output must end in .wav"
        );
        let parent = output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        std::fs::create_dir_all(parent)?;
        let resolved = parent
            .canonicalize()?
            .join(output.file_name().context("Invalid output path")?);
        ensure!(
            !resolved.starts_with(&self.assets),
            "Save audio outside the assets directory"
        );
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let started = Instant::now();
        let mut writer = hound::WavWriter::create(output, spec)?;
        let mut samples_written = 0usize;
        let result = self.synthesize_chunks(text, voice, speed, |samples| {
            ensure!(
                !cancel.load(std::sync::atomic::Ordering::Relaxed),
                "CANCELLED: speech generation cancelled"
            );
            for &sample in samples {
                writer.write_sample((sample.clamp(-1.0, 1.0) * 32767.0).round() as i16)?;
            }
            samples_written += samples.len();
            Ok(())
        });
        writer.finalize()?;
        let chunks = result?;
        let generate_save_seconds = started.elapsed().as_secs_f64();
        let audio_seconds = samples_written as f64 / SAMPLE_RATE as f64;
        Ok(SynthesisStats {
            model: "KittenML/kitten-tts-mini-0.8",
            device: "cpu",
            voice: voice.into(),
            speed,
            threads: self.threads,
            sample_rate: SAMPLE_RATE,
            chunks,
            audio_seconds,
            generate_save_seconds,
            real_time_factor: generate_save_seconds / audio_seconds,
        })
    }
}

#[cfg(test)]
mod native_parity {
    #[test]
    #[ignore = "requires local eSpeak assets; run setup.ps1 first"]
    fn tokens_match_the_python_reference() -> anyhow::Result<()> {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../resources/models/mini")
            .canonicalize()?;
        super::phonemizer::initialize(&assets)?;
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/phonemes.json"))?;
        for case in cases.as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let phonemes = super::phonemizer::phonemize(text)?;
            let tokens = super::text::tokens(&phonemes);
            let expected: Vec<i64> = case["tokens"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            assert_eq!(
                tokens, expected,
                "Token mismatch for {text:?}: {phonemes:?}"
            );
        }
        Ok(())
    }
}
