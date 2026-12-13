use crate::domain::Settings;
use anyhow::{ensure, Context, Result};
use std::{fs, path::Path};

pub(crate) fn validate(settings: &Settings) -> Result<()> {
    ensure!(
        rust_kitten_tts::VOICES.contains(&settings.voice.as_str())
            && settings.speed.is_finite()
            && (0.5..=2.).contains(&settings.speed)
            && [720, 1080].contains(&settings.height),
        "Invalid voice/export settings"
    );
    Ok(())
}
pub(crate) fn load(root: &Path) -> Result<Settings> {
    let bytes = match fs::read(root.join("studio-preferences.json")) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Settings::default())
        }
        Err(error) => return Err(error.into()),
    };
    let settings: Settings = serde_json::from_slice(&bytes)
        .context("Saved voice/video preferences could not be read")?;
    validate(&settings)?;
    Ok(settings)
}
pub(crate) fn save(root: &Path, settings: &Settings) -> Result<()> {
    validate(settings)?;
    let temporary = root.join("studio-preferences.json.tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(settings)?)?;
    fs::rename(temporary, root.join("studio-preferences.json"))?;
    Ok(())
}
pub(crate) fn apply(project: &mut crate::domain::Project, settings: Settings) {
    if project.settings.voice != settings.voice || project.settings.speed != settings.speed {
        for slide in &mut project.slides {
            for segment in &mut slide.segments {
                segment.audio = None;
            }
        }
    }
    if project.settings != settings {
        project.last_export = None;
    }
    project.settings = settings;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_survive_restart_and_apply_only_to_new_projects() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let store = crate::storage::Store::open(&root).unwrap();
        let original = store.create("Original").unwrap();
        let settings = Settings {
            voice: "Luna".into(),
            speed: 1.15,
            captions: false,
            height: 720,
        };
        save(&root, &settings).unwrap();
        let reopened = crate::storage::Store::open(&root).unwrap();
        assert_eq!(load(&root).unwrap().voice, "Luna");
        let new_project = reopened.create("New").unwrap();
        assert_eq!(new_project.settings.voice, "Luna");
        assert_eq!(new_project.settings.height, 720);
        assert_eq!(
            reopened.load(&original.id).unwrap().settings.voice,
            original.settings.voice
        );
        let mut invalid = settings;
        invalid.voice = "unknown".into();
        assert!(save(&root, &invalid).is_err());
        assert_eq!(load(&root).unwrap().voice, "Luna");
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn changing_voice_clears_audio_but_preserves_the_script() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let store = crate::storage::Store::open(&root).unwrap();
        let mut p = store.create("Settings").unwrap();
        p.slides = crate::import::extract_pptx(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/five-slides.pptx"),
        )
        .unwrap();
        p.slides[0].segments = vec![crate::domain::Segment {
            id: "n1".into(),
            text: "Keep this narration.".into(),
            user_edited: true,
            evidence_element_ids: vec![],
            audio: Some(crate::domain::AudioAsset {
                path: "audio.wav".into(),
                hash: "".into(),
                samples: 24000,
                sample_rate: 24000,
                voice: "Jasper".into(),
                speed: 0.95,
                model: "mini".into(),
            }),
        }];
        p.last_export = Some("old.mp4".into());
        let mut settings = p.settings.clone();
        settings.voice = "Luna".into();
        apply(&mut p, settings);
        assert!(p.slides[0].segments[0].audio.is_none());
        assert_eq!(p.slides[0].segments[0].text, "Keep this narration.");
        assert!(p.last_export.is_none());
        let _ = fs::remove_dir_all(root);
    }
}
