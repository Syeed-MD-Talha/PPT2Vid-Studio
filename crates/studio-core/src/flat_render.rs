//! Native raster-slide rendering. Advanced scenes continue through Remotion.
use crate::{
    domain::Timeline,
    process::{self, native_path, Runtime},
};
use anyhow::{ensure, Result};
use std::{fs, path::Path, sync::atomic::AtomicBool, time::Duration};

pub(crate) fn supported(t: &Timeline) -> bool {
    if t.fps != 30
        || !matches!((t.width, t.height), (1920, 1080) | (1280, 720))
        || t.duration_frames == 0
        || t.scenes.is_empty()
    {
        return false;
    }
    let mut end = 0;
    for s in &t.scenes {
        if s.start_frame != end
            || s.duration_frames == 0
            || !s.stages.is_empty()
            || !s.focus.is_empty()
            || !matches!(s.effect.as_str(), "none" | "fade")
        {
            return false;
        }
        let Some(next) = end.checked_add(s.duration_frames) else {
            return false;
        };
        end = next;
    }
    // Audio rounding can add the last frame to the final scene.
    end == t.duration_frames
        && t.captions
            .iter()
            .all(|c| c.start_frame < c.end_frame && c.end_frame <= t.duration_frames)
}
fn ass_time(frame: u64, fps: u32) -> String {
    let centis = frame * 100 / u64::from(fps);
    format!(
        "{}:{:02}:{:02}.{:02}",
        centis / 360000,
        centis / 6000 % 60,
        centis / 100 % 60,
        centis % 100
    )
}
fn caption_text(text: &str) -> String {
    // User/model text must never become ASS positioning/drawing commands.
    text.replace('\\', "＼")
        .replace('{', "｛")
        .replace('}', "｝")
        .replace('\r', "")
        .replace('\n', "\\N")
}
fn captions(t: &Timeline) -> String {
    let font = f64::from(t.height) / 29.;
    let horizontal = (f64::from(t.width) * 0.12).round() as u32;
    let bottom = (f64::from(t.height) * 0.05).round() as u32;
    let mut ass = format!("[Script Info]\nScriptType: v4.00+\nPlayResX: {}\nPlayResY: {}\nWrapStyle: 0\nScaledBorderAndShadow: yes\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,{font:.3},&H00FFFFFF,&H00FFFFFF,&H1F000000,&H1F000000,0,0,0,0,100,100,0,0,3,10,0,2,{horizontal},{horizontal},{bottom},1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n", t.width, t.height);
    if t.captions_enabled {
        for c in &t.captions {
            ass.push_str(&format!(
                "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
                ass_time(c.start_frame, t.fps),
                ass_time(c.end_frame, t.fps),
                caption_text(&c.text)
            ));
        }
    }
    ass
}
fn filters(t: &Timeline) -> String {
    let mut graph = String::new();
    for (index, s) in t.scenes.iter().enumerate() {
        graph.push_str(&format!("[{index}:v]scale={}:{}:force_original_aspect_ratio=decrease:flags=lanczos,pad={}:{}:(ow-iw)/2:(oh-ih)/2:color=0x10151c,setsar=1,format=yuv420p,loop=loop=-1:size=1:start=0,trim=end_frame={},setpts=PTS-STARTPTS",t.width,t.height,t.width,t.height,s.duration_frames));
        if s.effect == "fade" && s.duration_frames > 1 {
            graph.push_str(&format!(
                ",fade=t=in:start_frame=0:nb_frames={}:color=0x10151c",
                10.min(s.duration_frames - 1)
            ));
        }
        graph.push_str(&format!("[v{index}];\n"));
    }
    for i in 0..t.scenes.len() {
        graph.push_str(&format!("[v{i}]"));
    }
    graph.push_str(&format!("concat=n={}:v=1:a=0[slides];\n[slides]ass=filename=native-captions.ass[captioned];\ncolor=c=0xb9ed80:s={}x4:r={}:d={:.9}[bar];\n[captioned][bar]overlay=x='-w+w*t/{:.9}':y=H-h:shortest=1,format=yuv420p[out]\n",t.scenes.len(),t.width,t.fps,t.duration_frames as f64/f64::from(t.fps),t.duration_frames as f64/f64::from(t.fps)));
    graph
}
pub(crate) fn render(
    runtime: &Runtime,
    root: &Path,
    t: &Timeline,
    output: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64),
) -> Result<String> {
    ensure!(supported(t), "Native renderer cannot handle this animation");
    let canonical = root.canonicalize()?;
    let directory = root.join("timeline");
    fs::create_dir_all(&directory)?;
    fs::write(directory.join("native-captions.ass"), captions(t))?;
    fs::write(directory.join("native-filters.txt"), filters(t))?;
    let temporary = output.with_extension("native.partial.mp4");
    let mut command = process::command(runtime.tool("flat-ffmpeg")?);
    command.current_dir(&directory).args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostdin",
        "-y",
        "-filter_complex_threads",
        "2",
    ]);
    for scene in &t.scenes {
        let path = root.join(&scene.image).canonicalize()?;
        ensure!(path.starts_with(&canonical), "Slide image escaped project");
        command
            .args(["-framerate", "30", "-threads", "1", "-i"])
            .arg(native_path(&path));
    }
    let audio = root.join(&t.audio).canonicalize()?;
    ensure!(audio.starts_with(&canonical), "Audio escaped project");
    command
        .arg("-i")
        .arg(native_path(&audio))
        .args([
            "-filter_complex_script",
            "native-filters.txt",
            "-map",
            "[out]",
            "-map",
        ])
        .arg(format!("{}:a:0", t.scenes.len()))
        .args([
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "20",
            "-threads",
            "4",
            "-pix_fmt",
            "yuv420p",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-ar",
            "48000",
            "-r",
            "30",
            "-frames:v",
        ])
        .arg(t.duration_frames.to_string())
        .args(["-movflags", "+faststart", "-progress", "pipe:1", "-nostats"])
        .arg(native_path(&temporary));
    let result = process::run_with_progress(command, Duration::from_secs(3600), cancel, |line| {
        if let Some(frame) = line
            .trim()
            .strip_prefix("frame=")
            .and_then(|v| v.trim().parse::<u64>().ok())
        {
            progress((frame as f64 / t.duration_frames as f64).clamp(0., 1.));
        }
    });
    match result {
        Ok(log) => {
            let publish = crate::service::check_cancel(cancel)
                .and_then(|_| fs::rename(&temporary, output).map_err(Into::into));
            if let Err(error) = publish {
                let _ = fs::remove_file(temporary);
                return Err(error);
            }
            progress(1.);
            Ok(log)
        }
        Err(error) => {
            let _ = fs::remove_file(temporary);
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subtitles_cannot_inject_ass_commands_and_frame_times_do_not_start_late() {
        assert_eq!(caption_text("{\\pos(0,0)}\ntext"), "｛＼pos(0,0)｝\\Ntext");
        assert_eq!(ass_time(2, 30), "0:00:00.06");
        assert_eq!(ass_time(30, 30), "0:00:01.00");
    }
}
