import React from "react";
import { Composition, registerRoot } from "remotion";
import { Studio, type StudioProps } from "./compositions/Studio";
const defaults: StudioProps = {
  assetBase: "",
  timeline: {
    schema_version: 1,
    fps: 30,
    width: 1920,
    height: 1080,
    duration_frames: 300,
    sample_rate: 24000,
    total_samples: 240000,
    audio: "audio.wav",
    captions_enabled: true,
    scenes: [],
    captions: [],
  },
};
const Root = () => (
  <Composition
    id="Studio"
    component={Studio}
    width={1920}
    height={1080}
    fps={30}
    durationInFrames={300}
    defaultProps={defaults}
    calculateMetadata={({ props }) => ({
      durationInFrames: props.timeline.duration_frames,
      width: props.timeline.width,
      height: props.timeline.height,
      fps: 30,
    })}
  />
);
registerRoot(Root);
