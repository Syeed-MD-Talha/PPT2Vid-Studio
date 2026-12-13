use crate::{domain::*, performance, storage};
use anyhow::{ensure, Context, Result};
use rust_kitten_tts::KittenEngine;
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    sync::{atomic::AtomicBool, Mutex},
    time::Instant,
};

struct Task {
    relative: String,
    text: String,
    positions: Vec<(usize, usize)>,
}
fn tasks(project: &Project, selected: &str) -> Vec<Task> {
    let mut tasks: BTreeMap<String, Task> = BTreeMap::new();
    for (si, slide) in project.slides.iter().enumerate() {
        for (ni, segment) in slide.segments.iter().enumerate() {
            if !selected.is_empty() && selected != slide.id && selected != segment.id {
                continue;
            }
            let key = storage::hash(format!(
                "mini-c0272566|normalizer-1|{}|{}|{}",
                project.settings.voice, project.settings.speed, segment.text
            ));
            tasks
                .entry(key.clone())
                .or_insert_with(|| Task {
                    relative: format!("audio/{key}.wav"),
                    text: segment.text.clone(),
                    positions: Vec::new(),
                })
                .positions
                .push((si, ni));
        }
    }
    // Queue in presentation order, while deduplicating identical recordings.
    let mut tasks: Vec<_> = tasks.into_values().collect();
    tasks.sort_by_key(|task| task.positions[0]);
    tasks
}
fn asset(path: &Path, relative: &str, settings: &Settings) -> Result<AudioAsset> {
    let reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    ensure!(
        reader.duration() > 0
            && spec.sample_rate == 24000
            && spec.channels == 1
            && spec.bits_per_sample == 16
            && spec.sample_format == hound::SampleFormat::Int,
        "Invalid cached WAV"
    );
    Ok(AudioAsset {
        path: relative.into(),
        hash: storage::hash_file(path)?,
        samples: u64::from(reader.duration()),
        sample_rate: 24000,
        voice: settings.voice.clone(),
        speed: settings.speed,
        model: "KittenML/kitten-tts-mini-0.8@c0272566".into(),
    })
}

pub(crate) fn run(
    project: &mut Project,
    selected: &str,
    root: &Path,
    resources: &Path,
    engines: &mut Vec<KittenEngine>,
    cancel: &AtomicBool,
    mut completed: impl FnMut(&Project, usize, usize, usize) -> Result<()>,
) -> Result<serde_json::Value> {
    let tasks = tasks(project, selected);
    let total: usize = tasks.iter().map(|t| t.positions.len()).sum();
    ensure!(total > 0, "Write narration before generating speech");
    fs::create_dir_all(root.join("audio"))?;
    let settings = project.settings.clone();
    let mut pending = Vec::new();
    let mut done = 0;
    let mut cached = 0;
    for task in tasks {
        crate::service::check_cancel(cancel)?;
        let path = root.join(&task.relative);
        if let Ok(audio) = asset(&path, &task.relative, &settings) {
            for &(si, ni) in &task.positions {
                project.slides[si].segments[ni].audio = Some(audio.clone());
            }
            done += task.positions.len();
            cached += 1;
            completed(project, done, total, task.positions[0].0)?;
        } else {
            pending.push(task);
        }
    }
    let generated = pending.len();
    let workers = performance::speech_workers(generated);
    let load = Instant::now();
    while generated > 0 && engines.len() < workers {
        crate::service::check_cancel(cancel)?;
        engines.push(
            KittenEngine::load(resources.join("models/mini"), 2)
                .context("TTS_MODEL_MISSING: verify Mini model assets and native runtimes")?,
        );
    }
    let load_seconds = load.elapsed().as_secs_f64();
    let pool: Vec<_> = engines.iter_mut().take(workers).map(Mutex::new).collect();
    crate::parallel::run_workers(
        pending,
        workers,
        cancel,
        |worker, task| {
            crate::service::check_cancel(cancel)?;
            let path = root.join(&task.relative);
            let temporary = path.with_extension(format!("{}.tmp.wav", uuid::Uuid::new_v4()));
            let result = (|| {
                pool[worker]
                    .lock()
                    .map_err(|_| anyhow::anyhow!("Speech worker must be restarted"))?
                    .synthesize_to_wav_cancellable(
                        &task.text,
                        &settings.voice,
                        settings.speed,
                        &temporary,
                        cancel,
                    )?;
                crate::service::check_cancel(cancel)?;
                let audio = asset(&temporary, &task.relative, &settings)?;
                fs::rename(&temporary, &path)?;
                Ok((task, audio))
            })();
            if result.is_err() {
                let _ = fs::remove_file(temporary);
            }
            result
        },
        |(task, audio)| {
            crate::service::check_cancel(cancel)?;
            for &(si, ni) in &task.positions {
                project.slides[si].segments[ni].audio = Some(audio.clone());
            }
            done += task.positions.len();
            completed(project, done, total, task.positions[0].0)
        },
    )?;
    Ok(
        serde_json::json!({"clips":total,"unique_generated":generated,"unique_cached":cached,
        "workers":if generated == 0 {0} else {workers},"threads_per_worker":2,"model_load_seconds":load_seconds}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identical_sentences_share_a_recording_but_keep_each_position() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let store = storage::Store::open(&root).unwrap();
        let mut p = store.create("Deduplication").unwrap();
        p.slides = crate::import::extract_pptx(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/five-slides.pptx"),
        )
        .unwrap();
        for slide in &mut p.slides {
            slide.segments = vec![Segment {
                id: format!("{}_n001", slide.id),
                text: "Same recording.".into(),
                user_edited: false,
                evidence_element_ids: vec![],
                audio: None,
            }];
        }
        let work = tasks(&p, "");
        assert_eq!(work.len(), 1);
        assert_eq!(work[0].positions.len(), 5);
        assert_eq!(tasks(&p, &p.slides[1].id)[0].positions, vec![(1, 0)]);
        let old_key = work[0].relative.clone();
        p.settings.speed = 1.2;
        assert_ne!(tasks(&p, "")[0].relative, old_key);
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    #[ignore = "requires native speech model"]
    fn parallel_speech_saves_each_clip_and_a_cached_retry_loads_no_model() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let store =
            storage::Store::open(workspace.join("artifacts/parallel-speech-smoke")).unwrap();
        let mut p = store.create("Parallel speech test").unwrap();
        p.slides = crate::import::extract_pptx(&workspace.join("tests/fixtures/five-slides.pptx"))
            .unwrap();
        let texts = [
            "First, the request enters the system.",
            "Next, the queue receives the task.",
            "A worker checks the available information.",
            "The results appear on this slide.",
            "Finally, the application saves the completed video.",
        ];
        for (slide, text) in p.slides.iter_mut().zip(texts) {
            slide.segments = vec![Segment {
                id: format!("{}_n001", slide.id),
                text: text.into(),
                user_edited: false,
                evidence_element_ids: vec![],
                audio: None,
            }];
        }
        store.save(&p).unwrap();
        let root = store.project_dir(&p.id).unwrap();
        let mut engines = Vec::new();
        let stats = run(
            &mut p,
            "",
            &root,
            &workspace.join("resources"),
            &mut engines,
            &AtomicBool::new(false),
            |p, _, _, _| store.save(p),
        )
        .unwrap();
        assert_eq!(stats["unique_generated"], 5);
        assert!(p
            .slides
            .iter()
            .all(|s| s.segments[0].audio.as_ref().unwrap().samples > 0));
        assert!(engines.len() <= 2);
        engines.clear();
        let cached = run(
            &mut p,
            "",
            &root,
            Path::new("missing-model-resources"),
            &mut engines,
            &AtomicBool::new(false),
            |p, _, _, _| store.save(p),
        )
        .unwrap();
        assert_eq!(cached["unique_generated"], 0);
        assert_eq!(cached["unique_cached"], 5);
        assert!(engines.is_empty());
        fs::write(
            root.join("speech-report.json"),
            serde_json::to_vec_pretty(&serde_json::json!({"first":stats,"cached":cached})).unwrap(),
        )
        .unwrap();
    }
}
