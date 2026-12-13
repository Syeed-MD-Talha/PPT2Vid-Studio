use crate::{domain::*, process::Runtime, timeline};
use anyhow::{ensure, Context, Result};
use rust_kitten_tts::KittenEngine;
use std::{fs, path::Path, sync::atomic::AtomicBool};
pub fn demo(runtime: &Runtime, root: &Path, output: &Path, cancel: &AtomicBool) -> Result<()> {
    fs::create_dir_all(root.join("slides"))?;
    fs::create_dir_all(root.join("audio"))?;
    // The demo fixture is packaged so a release build needs no source checkout.
    fs::copy(
        runtime.resources.join("demo/slide.png"),
        root.join("slides/slide.png"),
    )?;
    let mut engine = KittenEngine::load(runtime.resources.join("models/mini"), 2)?;
    let script="This ten second clip is rendered locally, with a bundled worker, native Rust speech, and captions.";
    engine.synthesize_to_wav(script, "Jasper", 1., root.join("audio/generated.wav"))?;
    let mut reader = hound::WavReader::open(root.join("audio/generated.wav"))?;
    let samples = reader
        .samples::<i16>()
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut writer = hound::WavWriter::create(root.join("audio/demo.wav"), reader.spec())?;
    for i in 0..240_000 {
        writer.write_sample(*samples.get(i).unwrap_or(&0))?;
    }
    writer.finalize()?;
    let p = Project {
        schema_version: 1,
        id: "demo".into(),
        title: "Feasibility".into(),
        created_at: 0,
        updated_at: 0,
        source: None,
        source_sha256: None,
        last_export: None,
        settings: Settings {
            speed: 1.,
            ..Default::default()
        },
        slides: vec![Slide {
            id: "s001".into(),
            index: 0,
            width: 1920,
            height: 1080,
            image: "slides/slide.png".into(),
            needs_screenshot: None,
            title: "Demo".into(),
            text: script.into(),
            notes: String::new(),
            elements: vec![],
            warnings: vec![],
            effect: "pan_zoom".into(),
            reveal_stages: vec![],
            focus_plan: vec![],
            segments: vec![Segment {
                id: "n1".into(),
                text: script.into(),
                user_edited: true,
                evidence_element_ids: vec![],
                audio: Some(AudioAsset {
                    path: "audio/demo.wav".into(),
                    hash: String::new(),
                    samples: 240000,
                    sample_rate: 24000,
                    voice: "Jasper".into(),
                    speed: 1.,
                    model: "mini-0.8".into(),
                }),
            }],
        }],
    };
    let t = timeline::compile(&p, root)?;
    ensure!(t.duration_frames == 300, "Demo must be 300 frames");
    runtime.render(root, &root.join("timeline/compiled.json"), output, cancel)?;
    let mut cmd = crate::process::command(runtime.tool("ffprobe")?);
    cmd.args([
        "-v",
        "error",
        "-show_streams",
        "-show_format",
        "-of",
        "json",
    ])
    .arg(output);
    let probe = crate::process::run(cmd, std::time::Duration::from_secs(30), cancel)?;
    let value: serde_json::Value = serde_json::from_str(&probe)?;
    let streams = value["streams"].as_array().context("Missing streams")?;
    ensure!(
        streams.iter().any(|s| s["codec_name"] == "h264"
            && s["width"] == 1920
            && s["height"] == 1080
            && s["r_frame_rate"] == "30/1"),
        "Video verification failed"
    );
    ensure!(
        streams
            .iter()
            .any(|s| s["codec_name"] == "aac" && s["sample_rate"] == "48000"),
        "Audio verification failed"
    );
    fs::write(output.with_extension("probe.json"), probe)?;
    Ok(())
}
