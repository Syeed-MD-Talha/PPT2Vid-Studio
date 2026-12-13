use crate::{
    domain::*,
    import,
    process::{self, Runtime},
    storage::{self, Job, Store},
    timeline,
    vision::DeckContext,
};
use anyhow::{ensure, Context, Result};
use rust_kitten_tts::KittenEngine;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

#[cfg(test)]
mod auto_video_tests {
    use super::*;
    #[test]
    #[ignore = "requires prepared native model and rendering resources"]
    fn automatic_video_runs_drafts_speech_and_real_mp4_export() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let root = workspace.join("artifacts/vision-video-smoke");
        let service = Service::new(root.clone(), workspace.join("resources")).unwrap();
        let p = service.store.create("Automatic AI workflow smoke").unwrap();
        let cancel = AtomicBool::new(false);
        let mut job = Job {
            id: uuid::Uuid::new_v4().to_string(),
            project_id: p.id.clone(),
            kind: "auto_video".into(),
            status: "running".into(),
            stage: String::new(),
            completed: 0,
            total: 1,
            message: String::new(),
        };
        service
            .import(
                &mut job,
                &workspace.join("resources/demo/five-slides.pdf"),
                &cancel,
            )
            .unwrap();
        let mut imported = service.store.load(&p.id).unwrap();
        for slide in &mut imported.slides {
            slide.text.clear();
            slide.notes.clear();
            slide.elements.clear();
            slide.segments.clear();
        }
        service.store.save(&imported).unwrap();
        if let Ok(old) = crate::ai_settings::get(&root) {
            if old.config.provider == "custom" && old.config.model == "mock-vision-model" {
                let _ = keyring::Entry::new("PPT2Vid Studio", &old.config.key_slot())
                    .unwrap()
                    .delete_credential();
            }
        }
        let mock = crate::vision_test_server::MockVision::start(true);
        crate::ai_settings::save(&root, mock.config.clone(), "").unwrap();
        crate::ai_settings::verify(&root).unwrap();
        // Real HTTP image transport and settings gate; only remote inference is simulated.
        let observed_job = job.id.clone();
        let mut saw_render_progress = false;
        std::thread::scope(|scope| {
            let run = scope.spawn(|| service.auto_video(&mut job, "{}", &cancel));
            while !run.is_finished() {
                if let Ok(progress) = service.store.job(&observed_job) {
                    if progress.stage.starts_with("Rendering video ·") {
                        saw_render_progress = true;
                    }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            run.join().unwrap().unwrap();
        });
        assert!(
            saw_render_progress,
            "Renderer must report percentages before it exits"
        );
        let saved = service.store.load(&p.id).unwrap();
        assert!(saved
            .slides
            .iter()
            .all(|s| !s.segments.is_empty() && s.segments.iter().all(|n| n.audio.is_some())));
        let output = saved.last_export.as_ref().unwrap();
        assert!(fs::metadata(output).unwrap().len() > 1000);
        assert!(Path::new(output).with_extension("srt").is_file());
        let requests = mock.requests.lock().unwrap();
        assert_eq!(requests.len(), 6); // Vision probe + one screenshot per slide.
        let mut images = std::collections::HashSet::new();
        for request in requests.iter().skip(1) {
            let parts = request["messages"][1]["content"].as_array().unwrap();
            let text = parts.iter().find(|p| p["type"] == "text").unwrap()["text"]
                .as_str()
                .unwrap();
            assert!(
                text.contains("\"extracted_text\":\"\"") && text.contains("\"speaker_notes\":\"\"")
            );
            images.insert(storage::hash(
                parts.iter().find(|p| p["type"] == "image_url").unwrap()["image_url"]["url"]
                    .as_str()
                    .unwrap(),
            ));
        }
        assert_eq!(images.len(), 5);
        drop(requests);
        let project_root = service.store.project_dir(&p.id).unwrap();
        let render: serde_json::Value = serde_json::from_slice(
            &fs::read(project_root.join("timeline/render-report.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(render["backend"], "native-ffmpeg");
        let repeated = root.join(format!("cached-{}.mp4", job.id));
        service.export(&mut job, &repeated, &cancel).unwrap();
        assert_eq!(
            storage::hash_file(Path::new(output)).unwrap(),
            storage::hash_file(&repeated).unwrap()
        );
        let performance: serde_json::Value = serde_json::from_slice(
            &fs::read(project_root.join(format!("performance/{}.json", job.id))).unwrap(),
        )
        .unwrap();
        assert_eq!(performance["export"]["details"]["cache_hit"], true);
        fs::write(root.join("report.json"), serde_json::to_vec_pretty(&serde_json::json!({"test":"image-only slides via real HTTP to local vision fixture","project_id":p.id,"slides":saved.slides.len(),"output":output,"image_requests":images.len(),"saved_settings_gate":true,"native_speech":true,"real_render":true,"verified_mp4":true})).unwrap()).unwrap();
    }
    fn setup() -> (Arc<Service>, Project, Job, AutoVideo) {
        let root = std::env::temp_dir().join(format!("ppt2vid-auto-{}", uuid::Uuid::new_v4()));
        let service = Service::new(root, PathBuf::from("unused-resources")).unwrap();
        let mut project = service.store.create("Automatic video test").unwrap();
        project.slides = import::extract_pptx(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/five-slides.pptx"),
        )
        .unwrap();
        for slide in &mut project.slides {
            slide.image = "fixture.png".into();
        }
        service.store.save(&project).unwrap();
        let job = Job {
            id: uuid::Uuid::new_v4().to_string(),
            project_id: project.id.clone(),
            kind: "auto_video".into(),
            status: "running".into(),
            stage: String::new(),
            completed: 0,
            total: 1,
            message: String::new(),
        };
        let options = AutoVideo {
            provider: "vultr".into(),
            model: "model".into(),
            consent: true,
            output: service
                .store
                .root
                .join("video.mp4")
                .to_string_lossy()
                .into_owned(),
            replace_existing: false,
        };
        (service, project, job, options)
    }
    fn draft(slide: &Slide, _: &DeckContext, _: &AtomicBool) -> Result<(Vec<Segment>, Vec<String>)> {
        Ok((
            vec![Segment {
                id: format!("{}_n001", slide.id),
                text: "Generated narration.".into(),
                user_edited: false,
                evidence_element_ids: vec![format!("{}_text", slide.id)],
                audio: None,
            }],
            vec!["AI vision draft: verify source facts.".into()],
        ))
    }
    #[test]
    fn each_slide_sees_the_outline_its_position_and_the_previous_narration() {
        let (service, _project, mut job, mut options) = setup();
        options.provider = "local".into(); // one worker: strictly in order
        let seen = Mutex::new(Vec::new());
        service
            .draft_all(&mut job, &options, &AtomicBool::new(false), |s, x, c| {
                seen.lock().unwrap().push((x.position, x.total, x.previous.clone(), x.outline.clone()));
                let (mut segments, warnings) = draft(s, x, c)?;
                segments[0].text = format!("Narration for slide {}.", x.position);
                Ok((segments, warnings))
            })
            .unwrap();
        let seen = seen.into_inner().unwrap();
        assert_eq!(seen.len(), 5);
        assert_eq!(seen[0].0, 1);
        assert_eq!(seen[0].2, "");
        for (i, (position, total, previous, outline)) in seen.iter().enumerate().skip(1) {
            assert_eq!((*position, *total), (i + 1, 5));
            assert_eq!(previous, &format!("Narration for slide {i}."));
            assert_eq!(outline.lines().count(), 5);
        }
    }
    #[test]
    fn all_slides_are_drafted_and_saved_with_a_backup() {
        let (service, project, mut job, options) = setup();
        service
            .draft_all(&mut job, &options, &AtomicBool::new(false), draft)
            .unwrap();
        let saved = service.store.load(&project.id).unwrap();
        assert!(saved
            .slides
            .iter()
            .all(|s| s.segments[0].text == "Generated narration."));
        let backup = service
            .store
            .project_dir(&project.id)
            .unwrap()
            .join(format!("history/before-ai-{}.json", job.id));
        let original: Project = serde_json::from_slice(&fs::read(backup).unwrap()).unwrap();
        assert_eq!(original.slides[0].text, project.slides[0].text);
        assert_eq!(job.completed, 5);
        assert_eq!(job.total, 5);
    }
    #[test]
    fn studio_preferences_update_the_current_project_and_reject_busy_changes() {
        let (service, project, _, _) = setup();
        let mut settings = project.settings.clone();
        settings.voice = "Luna".into();
        let saved = service
            .save_preferences(settings.clone(), Some(&project.id))
            .unwrap()
            .unwrap();
        assert_eq!(saved.settings.voice, "Luna");
        assert_eq!(service.preferences().unwrap().voice, "Luna");
        assert_eq!(
            service.store.create("Next project").unwrap().settings.voice,
            "Luna"
        );
        *service.active.lock().unwrap() = Some((
            uuid::Uuid::new_v4().to_string(),
            Arc::new(AtomicBool::new(false)),
        ));
        settings.voice = "Bella".into();
        assert!(service
            .save_preferences(settings, Some(&project.id))
            .is_err());
        assert_eq!(service.preferences().unwrap().voice, "Luna");
        assert_eq!(
            service.store.load(&project.id).unwrap().settings.voice,
            "Luna"
        );
    }
    #[test]
    fn failed_batch_saves_completed_slides_and_retry_reuses_them() {
        let (service, project, mut job, options) = setup();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        assert!(service
            .draft_all(&mut job, &options, &AtomicBool::new(false), |s, x, c| {
                calls.fetch_add(1, Ordering::SeqCst);
                if s.index == 2 {
                    anyhow::bail!("simulated provider failure");
                }
                draft(s, x, c)
            })
            .is_err());
        let partial = service.store.load(&project.id).unwrap();
        let completed = partial
            .slides
            .iter()
            .filter(|s| s.warnings.iter().any(|w| w.starts_with("AI vision draft:")))
            .count();
        assert!(completed > 0 && completed < 5);
        calls.store(0, Ordering::SeqCst);
        job.id = uuid::Uuid::new_v4().to_string();
        service
            .draft_all(&mut job, &options, &AtomicBool::new(false), |s, x, c| {
                calls.fetch_add(1, Ordering::SeqCst);
                draft(s, x, c)
            })
            .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 5 - completed);
    }
    #[test]
    fn manual_work_is_kept_unless_replacement_is_selected() {
        let (service, mut project, mut job, mut options) = setup();
        let (mut segments, _) = draft(&project.slides[0], &DeckContext::default(), &AtomicBool::new(false)).unwrap();
        segments[0].text = "My saved script.".into();
        segments[0].user_edited = true;
        project.slides[0].segments = segments;
        service.store.save(&project).unwrap();
        service
            .draft_all(&mut job, &options, &AtomicBool::new(false), draft)
            .unwrap();
        assert_eq!(
            service.store.load(&project.id).unwrap().slides[0].segments[0].text,
            "My saved script."
        );
        options.replace_existing = true;
        job.id = uuid::Uuid::new_v4().to_string();
        service
            .draft_all(&mut job, &options, &AtomicBool::new(false), |s, x, c| {
                assert!(s.segments.iter().all(|n| !n.user_edited));
                draft(s, x, c)
            })
            .unwrap();
        assert_eq!(
            service.store.load(&project.id).unwrap().slides[0].segments[0].text,
            "Generated narration."
        );
    }
    #[test]
    fn consent_empty_slides_output_paths_and_cancellation_are_checked() {
        let (service, mut project, mut job, mut options) = setup();
        options.consent = false;
        assert!(options.validate(&project).is_err());
        options.consent = true;
        options.output = "relative.mp4".into();
        assert!(options.validate(&project).is_err());
        options.output = service
            .store
            .root
            .join("video.mp4")
            .to_string_lossy()
            .into_owned();
        project.slides[0].text.clear();
        project.slides[0].notes.clear();
        project.slides[0].segments.clear();
        assert!(options.validate(&project).is_ok()); // Image-only slides are supported.
        project.slides[0].image.clear();
        assert!(options
            .validate(&project)
            .unwrap_err()
            .to_string()
            .contains("Slide 1"));
        let result = service.draft_all(&mut job, &options, &AtomicBool::new(true), |_, _, _| {
            panic!("cancelled job must not call provider")
        });
        assert!(result.is_err());
    }
}

pub struct Service {
    pub store: Store,
    pub runtime: Runtime,
    tts: Mutex<Vec<KittenEngine>>,
    active: Mutex<Option<(String, Arc<AtomicBool>)>>,
}
#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct AutoVideo {
    provider: String,
    model: String,
    consent: bool,
    output: String,
    #[serde(default)]
    replace_existing: bool,
}
impl AutoVideo {
    fn validate(&self, project: &Project) -> Result<()> {
        ensure!(self.consent, "Explicit provider upload consent is required");
        ensure!(!project.slides.is_empty(), "Import a presentation first");
        let output = Path::new(&self.output);
        ensure!(
            output.is_absolute()
                && output
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("mp4")),
            "Choose an absolute .mp4 output path"
        );
        for (i, slide) in project.slides.iter().enumerate() {
            let kept = !self.replace_existing
                && (slide.segments.iter().any(|n| n.user_edited)
                    || (!slide.segments.is_empty()
                        && slide
                            .warnings
                            .iter()
                            .any(|w| w.starts_with("AI vision draft:"))));
            ensure!(
                kept || !slide.image.is_empty(),
                "Slide {} has no rendered screenshot. Import the presentation again.",
                i + 1
            );
        }
        Ok(())
    }
}
impl Service {
    pub fn new(root: PathBuf, resources: PathBuf) -> Result<Arc<Self>> {
        let store = Store::open(root)?;
        store.recover()?;
        crate::local_engine::init(&resources, &store.root);
        crate::converter_download::init(&store.root);
        let runtime = Runtime::new(resources);
        if let Ok(bytes) = fs::read(store.root.join("converter.json")) {
            if let Ok(path) = serde_json::from_slice::<PathBuf>(&bytes) {
                if path.is_file()
                    && path
                        .file_name()
                        .is_some_and(|s| s.eq_ignore_ascii_case("soffice.exe"))
                {
                    *runtime.converter_override.lock().unwrap() = Some(path);
                }
            }
        }
        Ok(Arc::new(Self {
            store,
            runtime,
            tts: Mutex::new(Vec::new()),
            active: Mutex::new(None),
        }))
    }
    pub fn idle(&self) -> Result<()> {
        ensure!(
            self.active.lock().unwrap().is_none(),
            "BUSY: wait for the current job or cancel it before editing"
        );
        Ok(())
    }
    pub fn trash_project(&self, id: &str, restore: bool) -> Result<()> {
        let guard = self.active.lock().unwrap();
        ensure!(
            guard.is_none(),
            "Wait for generation to finish before changing projects"
        );
        if restore {
            self.store.restore(id)
        } else {
            self.store.trash(id)
        }
    }
    pub fn configure_converter(&self, path: &str) -> Result<()> {
        let operation_guard = self.active.lock().unwrap();
        ensure!(
            operation_guard.is_none(),
            "BUSY: wait for the current job or cancel it before editing"
        );
        let path = PathBuf::from(path).canonicalize()?;
        ensure!(
            path.file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("soffice.exe"))
                && path.is_file(),
            "Choose LibreOffice's soffice.exe"
        );
        fs::write(
            self.store.root.join("converter.json"),
            serde_json::to_vec(&path)?,
        )?;
        *self.runtime.converter_override.lock().unwrap() = Some(path);
        Ok(())
    }
    pub fn update(&self, id: &str, slide_id: &str, text: &str, effect: &str) -> Result<Project> {
        let operation_guard = self.active.lock().unwrap();
        ensure!(
            operation_guard.is_none(),
            "BUSY: wait for the current job or cancel it before editing"
        );
        ensure!(
            text.chars().count() <= 12000 && !text.contains('\0'),
            "Narration must be under 12,000 characters"
        );
        ensure!(
            matches!(effect, "fade" | "pan_zoom" | "none"),
            "Unsupported effect"
        );
        let mut p = self.store.load(id)?;
        let slide = p
            .slides
            .iter_mut()
            .find(|s| s.id == slide_id)
            .context("Slide not found")?;
        let lines = sentences(text);
        let old = slide.segments.clone();
        slide.segments = lines
            .into_iter()
            .enumerate()
            .map(|(i, text)| {
                let prior = old.iter().find(|s| s.text == text);
                Segment {
                    id: format!("{slide_id}_n{:03}", i + 1),
                    text,
                    user_edited: true,
                    evidence_element_ids: vec![],
                    audio: prior.and_then(|s| s.audio.clone()),
                }
            })
            .collect();
        slide.effect = effect.into();
        if old.iter().map(|s| &s.text).collect::<Vec<_>>()
            != slide.segments.iter().map(|s| &s.text).collect::<Vec<_>>()
        {
            slide.reveal_stages.clear();
            slide.focus_plan.clear();
        }
        self.store.save(&p)?;
        Ok(p)
    }
    pub fn reset_visuals(&self, id: &str, slide_id: &str) -> Result<Project> {
        let operation_guard = self.active.lock().unwrap();
        ensure!(
            operation_guard.is_none(),
            "BUSY: wait for the current job or cancel it before editing"
        );
        let mut p = self.store.load(id)?;
        let slide = p
            .slides
            .iter_mut()
            .find(|s| s.id == slide_id)
            .context("Slide not found")?;
        slide.reveal_stages.clear();
        slide.focus_plan.clear();
        slide.effect = "fade".into();
        self.store.save(&p)?;
        Ok(p)
    }
    pub fn settings(&self, id: &str, settings: Settings) -> Result<Project> {
        let operation_guard = self.active.lock().unwrap();
        ensure!(
            operation_guard.is_none(),
            "BUSY: wait for the current job or cancel it before editing"
        );
        crate::preferences::validate(&settings)?;
        let mut p = self.store.load(id)?;
        crate::preferences::apply(&mut p, settings);
        self.store.save(&p)?;
        Ok(p)
    }
    pub fn preferences(&self) -> Result<Settings> {
        crate::preferences::load(&self.store.root)
    }
    pub fn save_preferences(
        &self,
        settings: Settings,
        project_id: Option<&str>,
    ) -> Result<Option<Project>> {
        let guard = self.active.lock().unwrap();
        ensure!(
            guard.is_none(),
            "BUSY: wait for the current job before changing settings"
        );
        crate::preferences::validate(&settings)?;
        let mut project = project_id.map(|id| self.store.load(id)).transpose()?;
        crate::preferences::save(&self.store.root, &settings)?;
        if let Some(p) = project.as_mut() {
            crate::preferences::apply(p, settings);
            self.store.save(p)?;
        }
        Ok(project)
    }
    pub fn start(self: &Arc<Self>, id: String, kind: String, argument: String) -> Result<String> {
        self.store.load(&id)?;
        ensure!(
            matches!(
                kind.as_str(),
                "import" | "tts" | "export" | "demo" | "ai" | "reveals" | "auto_video"
            ),
            "Unknown job type"
        );
        let mut lock = self.active.lock().unwrap();
        ensure!(lock.is_none(), "BUSY: one processing job may run at a time");
        let job_id = uuid::Uuid::new_v4().to_string();
        let cancel = Arc::new(AtomicBool::new(false));
        let job = Job {
            id: job_id.clone(),
            project_id: id,
            kind,
            status: "queued".into(),
            stage: "Starting".into(),
            completed: 0,
            total: 1,
            message: String::new(),
        };
        self.store.put_job(&job)?;
        *lock = Some((job_id.clone(), cancel.clone()));
        let service = Arc::clone(self);
        std::thread::spawn(move || {
            let mut job = job;
            job.status = "running".into();
            let _ = service.store.put_job(&job);
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                match job.kind.as_str() {
                    "import" => service.import(&mut job, Path::new(&argument), &cancel),
                    "demo" => service.demo(&mut job, &cancel),
                    "tts" => service.speech(&mut job, &argument, &cancel),
                    "export" => service.export(&mut job, Path::new(&argument), &cancel),
                    "ai" => service.ai_job(&mut job, &argument, &cancel),
                    "auto_video" => service.auto_video(&mut job, &argument, &cancel),
                    "reveals" => service.reveals_job(&mut job, &argument, &cancel),
                    _ => unreachable!(),
                }
            }))
            .unwrap_or_else(|_| {
                Err(anyhow::anyhow!(
                    "WORKER_PANIC: operation stopped; completed assets are preserved"
                ))
            });
            match result {
                Ok(()) => {
                    job.status = "completed".into();
                    job.completed = job.total;
                    job.message = service
                        .store
                        .project_dir(&job.project_id)
                        .ok()
                        .and_then(|root| crate::performance::summary(&root, &job.id))
                        .unwrap_or_else(|| "Finished".into());
                }
                Err(e) => {
                    job.status = if cancel.load(Ordering::Relaxed) {
                        "cancelled"
                    } else {
                        "failed"
                    }
                    .into();
                    job.message = format!("{e:#}");
                }
            }
            *service.active.lock().unwrap() = None;
            let _ = service.store.put_job(&job);
        });
        Ok(job_id)
    }
    pub fn cancel(&self, id: &str) -> Result<()> {
        if let Some((current, flag)) = self.active.lock().unwrap().as_ref() {
            ensure!(id == current, "Job is not active");
            flag.store(true, Ordering::Relaxed);
        }
        Ok(())
    }
    fn progress(&self, job: &mut Job, stage: &str, completed: usize, total: usize) -> Result<()> {
        job.stage = stage.into();
        job.completed = completed;
        job.total = total;
        self.store.put_job(job)
    }
    fn import(&self, job: &mut Job, source: &Path, cancel: &AtomicBool) -> Result<()> {
        let source = source.canonicalize().context("Source file was not found")?;
        let extension = source
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        ensure!(
            ["pptx", "pdf"].contains(&extension.as_str()),
            "Choose a PPTX or PDF file"
        );
        ensure!(
            fs::metadata(&source)?.len() <= 100 * 1024 * 1024,
            "Input exceeds 100 MiB"
        );
        let mut magic = [0u8; 5];
        fs::File::open(&source)?.read_exact(&mut magic)?;
        ensure!(
            (extension == "pptx" && magic.starts_with(b"PK"))
                || (extension == "pdf" && magic == *b"%PDF-"),
            "File content does not match extension"
        );
        self.progress(job, "Extracting presentation", 0, 4)?;
        let root = self.store.project_dir(&job.project_id)?;
        let import_id = uuid::Uuid::new_v4().to_string();
        let relative = format!("imports/{import_id}");
        let stage = root.join(&relative);
        fs::create_dir_all(&stage)?;
        let copied = stage.join(format!("source.{extension}"));
        fs::copy(&source, &copied)?;
        let mut slides = if extension == "pptx" {
            import::extract_pptx(&copied)?
        } else {
            vec![]
        };
        self.progress(job, "Rendering original slides", 1, 4)?;
        check_cancel(cancel)?;
        let images = import::rasterize(&self.runtime, &copied, &stage.join("slides"), cancel)?;
        if extension == "pptx" {
            ensure!(
                slides.len() == images.len(),
                "Slide raster count does not match PPTX"
            );
        }
        let pdf_text = if extension == "pdf" {
            pdf_extract::extract_text_by_pages(&copied).unwrap_or_default()
        } else {
            Vec::new()
        };
        let pdf_visuals = if extension == "pdf" {
            import::pdf_visuals(&copied)
        } else {
            vec![]
        };
        for (i, image) in images.iter().enumerate() {
            let name = image.file_name().unwrap().to_string_lossy();
            let asset = format!("{relative}/slides/{name}");
            if extension == "pdf" {
                let bytes = fs::read(image)?;
                ensure!(bytes.len() > 24, "Invalid PNG");
                let width = u32::from_be_bytes(bytes[16..20].try_into()?);
                let height = u32::from_be_bytes(bytes[20..24].try_into()?);
                let text = pdf_text
                    .get(i)
                    .cloned()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                slides.push(Slide{id:format!("s{:03}",i+1),index:i,width,height,image:asset,needs_screenshot:pdf_visuals.get(i).copied().flatten(),title:text.lines().find(|s|!s.trim().is_empty()).unwrap_or("PDF slide").trim().into(),text,notes:String::new(),elements:vec![],warnings:vec!["PDF pages use flattened slide motion. Write narration or generate it from available text.".into()],segments:vec![],effect:"fade".into(),reveal_stages:vec![],focus_plan:vec![]});
            } else {
                slides[i].image = asset;
            }
            let notes = slides[i].notes.clone();
            slides[i].segments = sentences(&notes)
                .into_iter()
                .enumerate()
                .map(|(j, text)| Segment {
                    id: format!("{}_n{:03}", slides[i].id, j + 1),
                    text,
                    user_edited: false,
                    evidence_element_ids: vec![],
                    audio: None,
                })
                .collect();
        }
        check_cancel(cancel)?;
        self.progress(job, "Saving slides and notes", 3, 4)?;
        let mut p = self.store.load(&job.project_id)?;
        p.source = Some(format!("{relative}/source.{extension}"));
        p.source_sha256 = Some(storage::hash_file(&copied)?);
        p.slides = slides;
        p.last_export = None;
        self.store.save(&p)?;
        Ok(())
    }
    fn speech(&self, job: &mut Job, selected: &str, cancel: &AtomicBool) -> Result<()> {
        let started = std::time::Instant::now();
        let mut p = self.store.load(&job.project_id)?;
        let root = self.store.project_dir(&p.id)?;
        self.progress(job, "Preparing local voice workers", 0, p.slides.len())?;
        let mut engines = self
            .tts
            .lock()
            .map_err(|_| anyhow::anyhow!("Speech workers must be restarted"))?;
        let result = crate::speech::run(
            &mut p,
            selected,
            &root,
            &self.runtime.resources,
            &mut engines,
            cancel,
            |project, done, total, slide| {
                self.store.save(project)?;
                self.progress(
                    job,
                    &format!(
                        "Voiceover · slide {} of {}",
                        slide + 1,
                        project.slides.len()
                    ),
                    done,
                    total,
                )
            },
        );
        // Retain one warm session; release the extra model before video rendering.
        engines.truncate(1);
        crate::performance::record(
            &root,
            &job.id,
            "speech",
            started.elapsed(),
            result
                .as_ref()
                .cloned()
                .unwrap_or_else(|_| serde_json::json!({"completed":false})),
        );
        result.map(|_| ())
    }
    pub fn compile(&self, id: &str) -> Result<Timeline> {
        let operation_guard = self.active.lock().unwrap();
        ensure!(
            operation_guard.is_none(),
            "BUSY: wait for the current job or cancel it before editing"
        );
        timeline::compile(&self.store.load(id)?, &self.store.project_dir(id)?)
    }
    fn export(&self, job: &mut Job, output: &Path, cancel: &AtomicBool) -> Result<()> {
        let started = std::time::Instant::now();
        ensure!(
            output.is_absolute()
                && output
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("mp4")),
            "Choose an absolute .mp4 output path"
        );
        let parent = output.parent().context("Output folder missing")?;
        fs::create_dir_all(parent)?;
        ensure!(
            !parent
                .canonicalize()?
                .starts_with(self.runtime.resources.canonicalize()?),
            "Export outside application resources"
        );
        let mut p = self.store.load(&job.project_id)?;
        let root = self.store.project_dir(&p.id)?;
        self.progress(job, "Compiling measured audio and captions", 0, 3)?;
        let timeline = timeline::compile(&p, &root)?;
        check_cancel(cancel)?;
        let fingerprint = crate::export_cache::fingerprint(&root, &timeline)?;
        let cached = crate::export_cache::find(&root, &fingerprint);
        let cache_hit = cached.is_some();
        let mut render_seconds = 0.;
        let source = if let Some(cached) = cached {
            self.progress(job, "Reusing verified video · saving your export", 2, 3)?;
            cached
        } else {
            let staged = root.join(format!("export-{}.mp4", job.id));
            self.progress(job, "Rendering video", 0, 100)?;
            let render_started = std::time::Instant::now();
            let mut previous = usize::MAX;
            self.runtime.render_with_progress(
                &root,
                &root.join("timeline/compiled.json"),
                &staged,
                cancel,
                |progress| {
                    let percent = (progress * 100.).floor() as usize;
                    if percent != previous {
                        previous = percent;
                        let _ = self.progress(
                            job,
                            &format!("Rendering video · {percent}%"),
                            percent,
                            100,
                        );
                    }
                },
            )?;
            render_seconds = render_started.elapsed().as_secs_f64();
            self.progress(job, "Verifying H.264 and AAC output", 2, 3)?;
            verify_video(&self.runtime, &staged, &timeline, cancel)?;
            check_cancel(cancel)?;
            crate::export_cache::save(&root, &fingerprint, &staged)?
        };
        check_cancel(cancel)?;
        let temp = output.with_extension(format!("{}.partial.mp4", job.id));
        fs::copy(&source, &temp)?;
        if let Err(error) =
            check_cancel(cancel).and_then(|_| fs::rename(&temp, output).map_err(Into::into))
        {
            let _ = fs::remove_file(temp);
            return Err(error);
        }
        if p.settings.captions {
            fs::copy(
                root.join("timeline/captions.srt"),
                output.with_extension("srt"),
            )?;
        }
        p.last_export = Some(output.to_string_lossy().into());
        self.store.record_export(&p.id, output)?;
        self.store.save(&p)?;
        crate::performance::record(
            &root,
            &job.id,
            "export",
            started.elapsed(),
            serde_json::json!({"cache_hit":cache_hit,"render_seconds":render_seconds,"duration_frames":timeline.duration_frames,"fps":timeline.fps}),
        );
        Ok(())
    }
    fn ai_job(&self, job: &mut Job, argument: &str, cancel: &AtomicBool) -> Result<()> {
        let settings: serde_json::Value = serde_json::from_str(argument)?;
        let config = crate::ai_settings::ready(&self.store.root)?;
        let slide_id = settings["slide_id"].as_str().context("Slide ID missing")?;
        let mut p = self.store.load(&job.project_id)?;
        let index = p
            .slides
            .iter()
            .position(|s| s.id == slide_id)
            .context("Slide not found")?;
        let previous = match index {
            0 => String::new(),
            i => crate::vision::spoken(&p.slides[i - 1]),
        };
        let context = DeckContext::new(&p.slides, index, &previous);
        let slide = &mut p.slides[index];
        self.progress(job, "Drafting grounded narration with your provider", 0, 1)?;
        if settings["operation"] == "direct" {
            slide.focus_plan = crate::ai::direct(&config.provider, &config.model, slide, cancel)?;
            slide.effect = "fade".into();
            self.store.save(&p)?;
            return Ok(());
        }
        let (segments, warnings) = crate::vision::draft(
            &config,
            &self.store.project_dir(&job.project_id)?,
            slide,
            &context,
            cancel,
        )?;
        check_cancel(cancel)?;
        slide.segments = segments;
        slide.reveal_stages.clear();
        slide.focus_plan.clear();
        p.last_export = None;
        slide.warnings.extend(warnings);
        self.store.save(&p)?;
        Ok(())
    }
    fn auto_video(&self, job: &mut Job, argument: &str, cancel: &AtomicBool) -> Result<()> {
        let mut options: AutoVideo =
            serde_json::from_str(if argument.is_empty() { "{}" } else { argument })?;
        let config = crate::ai_settings::ready(&self.store.root)?;
        options.provider = config.provider.clone();
        options.model = config.model.clone();
        options.consent = config.upload_consent;
        options.replace_existing |= config.replace_existing;
        let mut p = self.store.load(&job.project_id)?;
        let root = self.store.project_dir(&job.project_id)?;
        let canonical_root = root.canonicalize()?;
        if p.slides.iter().any(|s| s.needs_screenshot.is_none()) {
            if let Some(source) = p
                .source
                .as_ref()
                .and_then(|s| root.join(s).canonicalize().ok())
                .filter(|s| s.starts_with(&canonical_root))
            {
                let hints = if source
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("pptx"))
                {
                    import::extract_pptx(&source)
                        .map(|slides| {
                            slides
                                .into_iter()
                                .map(|s| s.needs_screenshot)
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default()
                } else {
                    import::pdf_visuals(&source)
                };
                for (slide, hint) in p.slides.iter_mut().zip(hints) {
                    if slide.needs_screenshot.is_none() {
                        slide.needs_screenshot = hint;
                    }
                }
                self.store.save(&p)?;
            }
        }
        if options.output.is_empty() {
            let dir = if config.output_dir.is_empty() {
                root.join("exports")
            } else {
                PathBuf::from(&config.output_dir)
            };
            let title = p
                .title
                .chars()
                .map(|c| {
                    if "<>:\"/\\|?*".contains(c) || c.is_control() {
                        '_'
                    } else {
                        c
                    }
                })
                .collect::<String>();
            options.output = dir
                .join(format!(
                    "{}-{}.mp4",
                    title.trim_end_matches([' ', '.']),
                    &job.id[..8]
                ))
                .to_string_lossy()
                .into_owned();
        }
        options.validate(&p)?;
        check_cancel(cancel)?;
        self.progress(
            job,
            "Reading slide text and visual content",
            0,
            p.slides.len(),
        )?;
        for slide in &p.slides {
            check_cancel(cancel)?;
            if crate::vision::needs_screenshot(slide) {
                crate::vision::image_data(&root, slide)?;
            }
        }
        self.auto_video_with(job, &options, cancel, |slide, context, cancel| {
            crate::vision::draft(&config, &root, slide, context, cancel)
        })
    }
    fn auto_video_with(
        &self,
        job: &mut Job,
        options: &AutoVideo,
        cancel: &AtomicBool,
        draft: impl Fn(&Slide, &DeckContext, &AtomicBool) -> Result<(Vec<Segment>, Vec<String>)>
            + Sync,
    ) -> Result<()> {
        self.draft_all(job, options, cancel, draft)?;
        check_cancel(cancel)?;
        self.speech(job, "", cancel)?;
        check_cancel(cancel)?;
        self.export(job, Path::new(&options.output), cancel)
    }

    fn draft_all(
        &self,
        job: &mut Job,
        options: &AutoVideo,
        cancel: &AtomicBool,
        draft: impl Fn(&Slide, &DeckContext, &AtomicBool) -> Result<(Vec<Segment>, Vec<String>)>
            + Sync,
    ) -> Result<()> {
        let started = std::time::Instant::now();
        check_cancel(cancel)?;
        let mut p = self.store.load(&job.project_id)?;
        options.validate(&p)?;
        let root = self.store.project_dir(&p.id)?;
        let history = root.join("history");
        fs::create_dir_all(&history)?;
        fs::write(
            history.join(format!("before-ai-{}.json", job.id)),
            serde_json::to_vec_pretty(&p)?,
        )?;
        let total = p.slides.len();
        let mut pending = Vec::new();
        for (index, slide) in p.slides.iter().enumerate() {
            let kept = !options.replace_existing
                && (slide.segments.iter().any(|n| n.user_edited)
                    || (!slide.segments.is_empty()
                        && slide
                            .warnings
                            .iter()
                            .any(|w| w.starts_with("AI vision draft:"))));
            if kept {
                continue;
            }
            let mut source = slide.clone();
            if options.replace_existing {
                for segment in &mut source.segments {
                    segment.user_edited = false;
                }
            }
            pending.push((index, source));
        }
        let requests = pending.len();
        // What each slide says, so the next slide can continue from it. Slides being
        // rewritten start empty; kept slides contribute their current narration.
        let deck = p.slides.clone();
        let spoken = Mutex::new(
            deck.iter()
                .enumerate()
                .map(|(i, s)| {
                    if pending.iter().any(|(index, _)| *index == i) {
                        String::new()
                    } else {
                        crate::vision::spoken(s)
                    }
                })
                .collect::<Vec<_>>(),
        );
        // The built-in local model serves one slide at a time.
        let local = options.provider == "local";
        let workers = if local { 1 } else { requests.min(3) };
        let cached = total - requests;
        let mut done = cached;
        self.progress(
            job,
            &if local {
                "Writing scripts · built-in local model, one slide at a time".to_string()
            } else {
                format!("Writing scripts · {workers} parallel requests")
            },
            done,
            total,
        )?;
        let result = crate::parallel::run(
            pending,
            workers,
            cancel,
            |(index, slide)| {
                let previous = match index {
                    0 => String::new(),
                    i => spoken.lock().unwrap()[i - 1].clone(),
                };
                let context = DeckContext::new(&deck, index, &previous);
                let (segments, warnings) = draft(&slide, &context, cancel)
                .with_context(|| format!("AI narration failed on slide {}. Completed slides are saved; retry to continue.", index + 1))?;
                check_cancel(cancel)?;
                spoken.lock().unwrap()[index] = segments
                    .iter()
                    .map(|s| s.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                Ok((index, segments, warnings))
            },
            |(index, segments, warnings)| {
                check_cancel(cancel)?;
                let slide = &mut p.slides[index];
                slide.segments = segments;
                slide.focus_plan.clear();
                slide.reveal_stages.clear();
                slide.warnings.retain(|w| {
                    !w.starts_with("AI draft:")
                        && !w.starts_with("AI vision draft:")
                        && !w.starts_with("AI marked")
                });
                slide.warnings.extend(warnings);
                p.last_export = None;
                self.store.save(&p)?;
                done += 1;
                self.progress(
                    job,
                    &format!("Scripts saved · {done} of {total} slides"),
                    done,
                    total,
                )
            },
        );
        crate::performance::record(
            &root,
            &job.id,
            "ai",
            started.elapsed(),
            serde_json::json!({"requested_slides":requests,"cached_slides":cached,"workers":workers,"completed":result.is_ok()}),
        );
        result
    }
    fn demo(&self, job: &mut Job, cancel: &AtomicBool) -> Result<()> {
        self.import(
            job,
            &self.runtime.resources.join("demo/five-slides.pdf"),
            cancel,
        )?;
        let scripts: Vec<String> =
            serde_json::from_slice(&fs::read(self.runtime.resources.join("demo/scripts.json"))?)?;
        let mut p = self.store.load(&job.project_id)?;
        for (slide, script) in p.slides.iter_mut().zip(scripts) {
            slide.notes = script.clone();
            slide.segments = sentences(&script)
                .into_iter()
                .enumerate()
                .map(|(i, text)| Segment {
                    id: format!("{}_n{:03}", slide.id, i + 1),
                    text,
                    user_edited: false,
                    evidence_element_ids: vec![],
                    audio: None,
                })
                .collect();
        }
        self.store.save(&p)?;
        Ok(())
    }
    fn reveals_job(&self, job: &mut Job, argument: &str, cancel: &AtomicBool) -> Result<()> {
        let request: crate::animation::RevealRequest = serde_json::from_str(argument)?;
        let mut p = self.store.load(&job.project_id)?;
        let root = self.store.project_dir(&p.id)?;
        let index = p
            .slides
            .iter()
            .position(|s| s.id == request.slide_id)
            .context("Slide not found")?;
        let slide = p.slides[index].clone();
        let source = root.join(p.source.as_ref().context("Original PPTX source missing")?);
        self.progress(
            job,
            "Rendering clean progressive states",
            0,
            request.groups.len(),
        )?;
        let states = crate::animation::build_reveals(
            &self.runtime,
            &source,
            &slide,
            &root,
            &request.groups,
            cancel,
            |completed, total| {
                self.progress(job, "Rendering clean progressive states", completed, total)
            },
        )?;
        p.slides[index].reveal_stages = states;
        p.slides[index].effect = "none".into();
        self.store.save(&p)?;
        Ok(())
    }
}
pub fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    ensure!(
        !cancel.load(Ordering::Relaxed),
        "CANCELLED: operation cancelled; completed audio is preserved"
    );
    Ok(())
}
pub fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.chars().count() + word.chars().count() > 220 && !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
        if word.ends_with(['.', '!', '?'])
            && !matches!(
                word.to_lowercase().as_str(),
                "dr." | "mr." | "mrs." | "e.g." | "i.e."
            )
        {
            out.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}
pub fn verify_video(
    runtime: &Runtime,
    path: &Path,
    t: &Timeline,
    cancel: &AtomicBool,
) -> Result<()> {
    let mut cmd = process::command(runtime.tool("ffprobe")?);
    cmd.args([
        "-v",
        "error",
        "-show_streams",
        "-show_format",
        "-of",
        "json",
    ])
    .arg(path);
    let json = process::run(cmd, Duration::from_secs(30), cancel)?;
    let value: serde_json::Value = serde_json::from_str(&json)?;
    let streams = value["streams"]
        .as_array()
        .context("Video streams missing")?;
    ensure!(
        streams.iter().any(|s| s["codec_name"] == "h264"
            && s["width"] == t.width
            && s["height"] == t.height
            && s["r_frame_rate"] == "30/1"
            && s["pix_fmt"] == "yuv420p"),
        "RENDER_FAILURE: video format verification failed"
    );
    ensure!(
        streams
            .iter()
            .any(|s| s["codec_name"] == "aac" && s["sample_rate"] == "48000"),
        "RENDER_FAILURE: audio format verification failed"
    );
    let actual: f64 = value["format"]["duration"]
        .as_str()
        .context("Duration missing")?
        .parse()?;
    ensure!(
        (actual - t.duration_frames as f64 / 30.).abs() <= 0.2,
        "Export duration exceeds timing tolerance"
    );
    Ok(())
}
