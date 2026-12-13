use crate::{domain::Timeline, storage};
use anyhow::{ensure, Result};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

// Bump when render semantics, composition or codec settings change.
const RENDER_VERSION: &str = "ppt2vid-0.3.0-render-1";
pub(crate) fn fingerprint(root: &Path, timeline: &Timeline) -> Result<String> {
    let canonical = root.canonicalize()?;
    let mut assets = BTreeSet::new();
    assets.insert(&timeline.audio);
    for scene in &timeline.scenes {
        assets.insert(&scene.image);
        for stage in &scene.stages {
            assets.insert(&stage.image);
        }
    }
    let mut hashes = Vec::new();
    for asset in assets {
        let path = root.join(asset).canonicalize()?;
        ensure!(path.starts_with(&canonical), "Video asset escaped project");
        hashes.push((asset, storage::hash_file(&path)?));
    }
    Ok(storage::hash(serde_json::to_vec(&(
        RENDER_VERSION,
        timeline,
        hashes,
    ))?))
}
pub(crate) fn find(root: &Path, fingerprint: &str) -> Option<PathBuf> {
    let directory = root.join("video-cache");
    let metadata: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join("verified.json")).ok()?).ok()?;
    if metadata["fingerprint"].as_str()? != fingerprint {
        return None;
    }
    let path = directory.join("verified.mp4");
    if metadata["sha256"].as_str()? != storage::hash_file(&path).ok()? {
        return None;
    }
    Some(path)
}
pub(crate) fn save(root: &Path, fingerprint: &str, source: &Path) -> Result<PathBuf> {
    let directory = root.join("video-cache");
    fs::create_dir_all(&directory)?;
    let path = directory.join("verified.mp4");
    let temporary = directory.join("verified.partial.mp4");
    fs::copy(source, &temporary)?;
    let hash = storage::hash_file(&temporary)?;
    fs::rename(temporary, &path)?;
    let temporary = directory.join("verified.json.tmp");
    fs::write(
        &temporary,
        serde_json::to_vec(&serde_json::json!({"fingerprint":fingerprint,"sha256":hash}))?,
    )?;
    fs::rename(temporary, directory.join("verified.json"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_modified_video_is_never_reused() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let source = root.join("source.mp4");
        fs::write(&source, b"synthetic cache integrity fixture").unwrap();
        let cached = save(&root, "first-fingerprint", &source).unwrap();
        assert!(find(&root, "first-fingerprint").is_some());
        assert!(find(&root, "changed-fingerprint").is_none());
        fs::write(cached, b"modified").unwrap();
        assert!(find(&root, "first-fingerprint").is_none());
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn captions_motion_and_actual_asset_bytes_invalidate_the_cache() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("slide.png"), b"first image bytes").unwrap();
        fs::write(root.join("audio.wav"), b"first audio bytes").unwrap();
        let mut timeline = Timeline {
            schema_version: 1,
            fps: 30,
            width: 1920,
            height: 1080,
            duration_frames: 30,
            sample_rate: 24000,
            total_samples: 24000,
            audio: "audio.wav".into(),
            captions_enabled: true,
            scenes: vec![crate::domain::Scene {
                slide_id: "s1".into(),
                image: "slide.png".into(),
                start_frame: 0,
                duration_frames: 30,
                effect: "fade".into(),
                stages: vec![],
                focus: vec![],
            }],
            captions: vec![crate::domain::Caption {
                text: "First caption".into(),
                start_frame: 0,
                end_frame: 30,
                start_sample: 0,
                end_sample: 24000,
            }],
        };
        let original = fingerprint(&root, &timeline).unwrap();
        timeline.captions[0].text = "Changed caption".into();
        assert_ne!(fingerprint(&root, &timeline).unwrap(), original);
        timeline.captions[0].text = "First caption".into();
        timeline.scenes[0].effect = "none".into();
        assert_ne!(fingerprint(&root, &timeline).unwrap(), original);
        timeline.scenes[0].effect = "fade".into();
        fs::write(root.join("slide.png"), b"changed image bytes").unwrap();
        assert_ne!(fingerprint(&root, &timeline).unwrap(), original);
        fs::write(root.join("slide.png"), b"first image bytes").unwrap();
        fs::write(root.join("audio.wav"), b"changed audio bytes").unwrap();
        assert_ne!(fingerprint(&root, &timeline).unwrap(), original);
        let _ = fs::remove_dir_all(root);
    }
}
