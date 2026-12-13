use anyhow::{ensure, Result};
use std::{fs, sync::atomic::AtomicBool};
use studio_core::{
    animation::{self, StageSelection},
    domain::*,
    import,
    process::Runtime,
    storage, timeline,
};
fn main() -> Result<()> {
    let cwd = std::env::current_dir()?;
    let runtime = Runtime::new(cwd.join("resources"));
    let root = cwd.join("artifacts/reveal-smoke");
    fs::create_dir_all(root.join("slides"))?;
    let source = cwd.join("tests/fixtures/workflow-six-nodes.pptx");
    let source_hash = storage::hash_file(&source)?;
    let cancel = AtomicBool::new(false);
    let mut slide = import::extract_pptx(&source)?.remove(0);
    let original = import::rasterize(&runtime, &source, &root.join("original"), &cancel)?.remove(0);
    fs::copy(original, root.join("slides/original.png"))?;
    slide.image = "slides/original.png".into();
    let names = [
        "Clinician",
        "Triage",
        "Scheduler",
        "Coder",
        "Sandbox",
        "Verifier",
    ];
    let scripts = [
        "A clinician submits the request.",
        "Triage determines its priority.",
        "The scheduler chooses the next step.",
        "The coder prepares the change.",
        "The sandbox isolates the work.",
        "The verifier checks the result.",
    ];
    let mut groups = Vec::new();
    let mut arrows: Vec<_> = slide
        .elements
        .iter()
        .filter(|e| e.text.is_empty() && e.bbox.as_ref().is_some_and(|b| b.w > 0. && b.h < 0.02))
        .collect();
    arrows.sort_by(|a, b| {
        a.bbox
            .as_ref()
            .unwrap()
            .x
            .total_cmp(&b.bbox.as_ref().unwrap().x)
    });
    ensure!(arrows.len() == 5, "Expected five original connectors");
    for (i, name) in names.iter().enumerate() {
        let node = slide
            .elements
            .iter()
            .find(|e| e.text == *name)
            .expect("Node text missing");
        let mut ids = vec![node.id.clone()];
        if i > 0 {
            ids.push(arrows[i - 1].id.clone());
        }
        groups.push(StageSelection {
            segment_id: format!("s001_n{:03}", i + 1),
            element_ids: ids,
        });
    }
    slide.segments = scripts
        .iter()
        .enumerate()
        .map(|(i, text)| Segment {
            id: format!("s001_n{:03}", i + 1),
            text: (*text).into(),
            user_edited: true,
            evidence_element_ids: vec![],
            audio: None,
        })
        .collect();
    slide.reveal_stages = animation::build_reveals(
        &runtime,
        &source,
        &slide,
        &root,
        &groups,
        &cancel,
        |n, total| {
            println!("Rendered stage {n}/{total}");
            Ok(())
        },
    )?;
    slide.effect = "none".into();
    ensure!(
        source_hash == storage::hash_file(&source)?,
        "Original PPTX changed"
    );
    let mut engine = rust_kitten_tts::KittenEngine::load(runtime.resources.join("models/mini"), 2)?;
    fs::create_dir_all(root.join("audio"))?;
    for segment in &mut slide.segments {
        let relative = format!("audio/{}.wav", segment.id);
        let path = root.join(&relative);
        if !path.is_file() {
            engine.synthesize_to_wav(&segment.text, "Jasper", 1., &path)?;
        }
        let reader = hound::WavReader::open(&path)?;
        segment.audio = Some(AudioAsset {
            path: relative,
            hash: storage::hash_file(&path)?,
            samples: reader.duration().into(),
            sample_rate: 24000,
            voice: "Jasper".into(),
            speed: 1.,
            model: "mini-0.8".into(),
        });
    }
    let p = Project {
        schema_version: 1,
        id: uuid::Uuid::new_v4().to_string(),
        title: "Six node progressive reveal".into(),
        created_at: 0,
        updated_at: 0,
        source: None,
        source_sha256: Some(source_hash),
        settings: Settings {
            speed: 1.,
            ..Default::default()
        },
        slides: vec![slide],
        last_export: None,
    };
    let t = timeline::compile(&p, &root)?;
    let output = root.join("six-node-reveal.mp4");
    runtime.render(
        &root,
        &root.join("timeline/compiled.json"),
        &output,
        &cancel,
    )?;
    studio_core::service::verify_video(&runtime, &output, &t, &cancel)?;
    fs::write(root.join("project.json"), serde_json::to_vec_pretty(&p)?)?;
    fs::write(
        root.join("report.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"passed":true,"nodes":6,"connectors":5,"source_unchanged":true,"frames":t.duration_frames,"output":output,"stages":p.slides[0].reveal_stages}),
        )?,
    )?;
    println!(
        "Verified genuine progressive workflow: {}",
        output.display()
    );
    Ok(())
}
