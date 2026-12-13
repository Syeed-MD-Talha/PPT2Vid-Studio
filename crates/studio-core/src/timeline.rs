use crate::domain::*;
use anyhow::{ensure, Context, Result};
use std::{fs, path::Path};
pub const SAMPLE_RATE: u32 = 24_000;
pub fn frame(samples: u64) -> u64 {
    samples * 30 / u64::from(SAMPLE_RATE)
}
pub fn compile(project: &Project, root: &Path) -> Result<Timeline> {
    ensure!(!project.slides.is_empty(), "Import slides first");
    let mut scenes = Vec::new();
    let mut captions = Vec::new();
    let mut cursor = 0u64;
    fs::create_dir_all(root.join("timeline"))?;
    let temporary = root.join("timeline/master.tmp.wav");
    let mut writer = hound::WavWriter::create(
        &temporary,
        hound::WavSpec {
            channels: 1,
            sample_rate: SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    for slide in &project.slides {
        ensure!(
            !slide.segments.is_empty(),
            "Slide {} needs narration",
            slide.index + 1
        );
        ensure!(
            matches!(slide.effect.as_str(), "fade" | "pan_zoom" | "none"),
            "Unsupported flat-slide effect"
        );
        let start = cursor;
        let mut stages = Vec::new();
        let mut focus = Vec::new();
        if !slide.reveal_stages.is_empty() {
            ensure!(
                slide.reveal_stages.len() == slide.segments.len()
                    && slide
                        .reveal_stages
                        .iter()
                        .zip(&slide.segments)
                        .all(|(a, b)| a.segment_id == b.id),
                "Reveal states are stale; rebuild them after narration edits"
            );
        }
        for segment in &slide.segments {
            let asset = segment
                .audio
                .as_ref()
                .context("Generate narration audio before preview/export")?;
            ensure!(
                asset.voice == project.settings.voice && asset.speed == project.settings.speed,
                "Voice settings changed; regenerate speech"
            );
            let path = root.join(&asset.path).canonicalize()?;
            ensure!(
                path.starts_with(root.canonicalize()?),
                "Audio asset escaped project"
            );
            if !asset.hash.is_empty() {
                ensure!(
                    crate::storage::hash_file(&path)? == asset.hash,
                    "Cached audio checksum changed; regenerate speech"
                );
            }
            let mut reader = hound::WavReader::open(path)?;
            ensure!(
                reader.spec().sample_rate == SAMPLE_RATE
                    && reader.spec().channels == 1
                    && reader.spec().bits_per_sample == 16
                    && u64::from(reader.duration()) == asset.samples,
                "Invalid/stale audio asset"
            );
            for sample in reader.samples::<i16>() {
                writer.write_sample(sample?)?;
            }
            let end = cursor
                .checked_add(asset.samples)
                .context("Timeline overflow")?;
            if let Some(stage) = slide
                .reveal_stages
                .iter()
                .find(|s| s.segment_id == segment.id)
            {
                ensure!(
                    root.join(&stage.image).is_file(),
                    "Reveal raster is missing; rebuild reveals"
                );
                stages.push(StageChange {
                    at_frame: frame(cursor) - frame(start),
                    image: stage.image.clone(),
                });
            }
            for target in slide
                .focus_plan
                .iter()
                .filter(|f| f.segment_id == segment.id)
            {
                let element = slide
                    .elements
                    .iter()
                    .find(|e| e.id == target.element_id)
                    .context("Focus element missing")?;
                if let Some(b) = &element.bbox {
                    let ratio = slide.width as f64 / slide.height as f64;
                    let content_w = (ratio / (16. / 9.)).min(1.);
                    let content_h = ((16. / 9.) / ratio).min(1.);
                    let bbox = Bbox {
                        x: (1. - content_w) / 2. + b.x * content_w,
                        y: (1. - content_h) / 2. + b.y * content_h,
                        w: b.w * content_w,
                        h: b.h * content_h,
                    };
                    if bbox.x >= 0.
                        && bbox.y >= 0.
                        && bbox.w > 0.
                        && bbox.h > 0.
                        && bbox.x + bbox.w <= 1.
                        && bbox.y + bbox.h <= 0.83
                    {
                        focus.push(FocusCue {
                            start_frame: frame(cursor) - frame(start),
                            end_frame: frame(end) - frame(start),
                            bbox,
                        });
                    }
                }
            }
            captions.push(Caption {
                text: segment.text.clone(),
                start_frame: frame(cursor),
                end_frame: frame(end).max(frame(cursor) + 1),
                start_sample: cursor,
                end_sample: end,
            });
            cursor = end;
        }
        scenes.push(Scene {
            slide_id: slide.id.clone(),
            image: slide.image.clone(),
            start_frame: frame(start),
            duration_frames: frame(cursor).saturating_sub(frame(start)).max(1),
            effect: slide.effect.clone(),
            stages,
            focus,
        });
    }
    // Pad the master audio to the ceiling frame boundary. Voice samples remain gapless.
    let duration_frames = (cursor * 30).div_ceil(u64::from(SAMPLE_RATE));
    let padded = duration_frames * u64::from(SAMPLE_RATE) / 30;
    for _ in cursor..padded {
        writer.write_sample(0i16)?;
    }
    writer.finalize()?;
    fs::rename(temporary, root.join("timeline/master.wav"))?;
    if let Some(scene) = scenes.last_mut() {
        scene.duration_frames = duration_frames - scene.start_frame;
    }
    let timeline = Timeline {
        schema_version: 1,
        fps: 30,
        width: project.settings.height * 16 / 9,
        height: project.settings.height,
        duration_frames,
        sample_rate: SAMPLE_RATE,
        total_samples: cursor,
        audio: "timeline/master.wav".into(),
        captions_enabled: project.settings.captions,
        scenes,
        captions,
    };
    fs::write(root.join("timeline/captions.srt"), srt(&timeline))?;
    fs::write(
        root.join("timeline/compiled.json"),
        serde_json::to_vec_pretty(&timeline)?,
    )?;
    Ok(timeline)
}
fn timestamp(samples: u64) -> String {
    let ms = (samples * 1000 + 12_000) / 24_000;
    format!(
        "{:02}:{:02}:{:02},{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}
pub fn srt(timeline: &Timeline) -> String {
    timeline
        .captions
        .iter()
        .enumerate()
        .map(|(i, c)| {
            format!(
                "{}\n{} --> {}\n{}\n\n",
                i + 1,
                timestamp(c.start_sample),
                timestamp(c.end_sample),
                c.text.replace("-->", "→")
            )
        })
        .collect()
}
#[cfg(test)]
mod tests {
    #[test]
    fn hundreds_of_segments_do_not_accumulate_rounding_error() {
        let mut samples = 0;
        for _ in 0..1000 {
            samples += 24_001;
            let frames = super::frame(samples);
            assert!(samples as f64 / 800. - (frames as f64) < 1.);
        }
        assert_eq!(super::frame(samples), 30_001);
    }
    #[test]
    fn captions_use_measured_samples() {
        assert_eq!(super::timestamp(24_012), "00:00:01,001");
        assert_eq!(super::timestamp(86_400_000), "01:00:00,000");
    }
}
