import React from "react";
import {
  AbsoluteFill,
  Audio,
  Img,
  Sequence,
  interpolate,
  useCurrentFrame,
} from "remotion";
export type CompiledTimeline = {
  schema_version: number;
  fps: number;
  width: number;
  height: number;
  duration_frames: number;
  sample_rate: number;
  total_samples: number;
  audio: string;
  captions_enabled: boolean;
  scenes: {
    slide_id: string;
    image: string;
    start_frame: number;
    duration_frames: number;
    effect: string;
    stages?: { at_frame: number; image: string }[];
    focus?: {
      start_frame: number;
      end_frame: number;
      bbox: { x: number; y: number; w: number; h: number };
    }[];
  }[];
  captions: {
    text: string;
    start_frame: number;
    end_frame: number;
    start_sample: number;
    end_sample: number;
  }[];
};
export type StudioProps = {
  timeline: CompiledTimeline;
  assetBase: string;
  assetUrls?: Record<string, string>;
};
const url = (base: string, path: string) =>
  base + path.split("/").map(encodeURIComponent).join("/");
const SlideScene: React.FC<{
  scene: CompiledTimeline["scenes"][number];
  base: string;
  assetUrls?: Record<string, string>;
}> = ({ scene, base, assetUrls }) => {
  const f = useCurrentFrame();
  const opacity =
    scene.effect === "none"
      ? 1
      : interpolate(f, [0, Math.min(10, scene.duration_frames - 1)], [0, 1], {
          extrapolateRight: "clamp",
        });
  const scale =
    scene.effect === "pan_zoom"
      ? interpolate(f, [0, Math.max(1, scene.duration_frames - 1)], [1, 1.035])
      : 1;
  const staged =
    scene.stages?.filter((s) => s.at_frame <= f).at(-1)?.image || scene.image;
  const focus = scene.focus?.find((c) => f >= c.start_frame && f < c.end_frame);
  return (
    <AbsoluteFill style={{ background: "#10151c", overflow: "hidden" }}>
      <AbsoluteFill style={{ opacity, transform: `scale(${scale})` }}>
        <Img
          src={assetUrls?.[staged] ?? url(base, staged)}
          style={{ width: "100%", height: "100%", objectFit: "contain" }}
        />
        {focus && (
          <div
            style={{
              position: "absolute",
              left: `${focus.bbox.x * 100}%`,
              top: `${focus.bbox.y * 100}%`,
              width: `${focus.bbox.w * 100}%`,
              height: `${focus.bbox.h * 100}%`,
              border: "4px solid #c1ed95",
              boxShadow: "0 0 25px #c1ed9566",
              borderRadius: 10,
              boxSizing: "border-box",
            }}
          />
        )}
      </AbsoluteFill>
    </AbsoluteFill>
  );
};
export const Studio: React.FC<StudioProps> = ({
  timeline,
  assetBase,
  assetUrls,
}) => {
  const frame = useCurrentFrame();
  const caption = timeline.captions_enabled
    ? timeline.captions.find(
        (c) => frame >= c.start_frame && frame < c.end_frame,
      )
    : undefined;
  return (
    <AbsoluteFill style={{ background: "#10151c" }}>
      {timeline.scenes.map((s) => (
        <Sequence
          key={s.slide_id}
          from={s.start_frame}
          durationInFrames={s.duration_frames}
        >
          <SlideScene scene={s} base={assetBase} assetUrls={assetUrls} />
        </Sequence>
      ))}
      <Audio
        src={assetUrls?.[timeline.audio] ?? url(assetBase, timeline.audio)}
      />
      {caption && (
        <div
          style={{
            position: "absolute",
            bottom: "5%",
            left: "12%",
            right: "12%",
            textAlign: "center",
            fontFamily: "Arial, sans-serif",
            fontSize: timeline.height / 29,
            lineHeight: 1.35,
            color: "white",
          }}
        >
          <span
            style={{
              background: "rgba(0,0,0,.88)",
              padding: "10px 20px",
              boxDecorationBreak: "clone",
              WebkitBoxDecorationBreak: "clone",
              borderRadius: 6,
              whiteSpace: "pre-wrap",
            }}
          >
            {caption.text}
          </span>
        </div>
      )}
      <div
        style={{
          position: "absolute",
          bottom: 0,
          height: 4,
          left: 0,
          width: `${(100 * frame) / timeline.duration_frames}%`,
          background: "#b9ed80",
        }}
      />
    </AbsoluteFill>
  );
};
