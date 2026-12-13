import test from "node:test";
import assert from "node:assert/strict";
import { TimelineSchema } from "../video-worker/src/contracts.mjs";
const valid = () => ({
  schema_version: 1,
  fps: 30,
  width: 1920,
  height: 1080,
  duration_frames: 300,
  sample_rate: 24000,
  total_samples: 240000,
  audio: "timeline/master.wav",
  captions_enabled: true,
  scenes: [
    {
      slide_id: "s1",
      image: "slides/1.png",
      start_frame: 0,
      duration_frames: 300,
      effect: "fade",
    },
  ],
  captions: [
    {
      text: "Test",
      start_frame: 0,
      end_frame: 300,
      start_sample: 0,
      end_sample: 240000,
    },
  ],
});
test("valid compiled timeline is accepted", () =>
  assert.equal(TimelineSchema.parse(valid()).duration_frames, 300));
test("rejects remote assets and traversal", () => {
  for (const asset of [
    "https://example.com/a.wav",
    "../a.wav",
    "C:/a.wav",
    "slides\\a.wav",
  ]) {
    const t = valid();
    t.audio = asset;
    assert.equal(TimelineSchema.safeParse(t).success, false);
  }
});
test("rejects executable effects, broken timing, unknown fields", () => {
  const t = valid();
  t.scenes[0].effect = "eval";
  assert.equal(TimelineSchema.safeParse(t).success, false);
  const t2 = valid();
  t2.scenes[0].start_frame = 5;
  assert.equal(TimelineSchema.safeParse(t2).success, false);
  const t3 = valid();
  t3.code = "alert(1)";
  assert.equal(TimelineSchema.safeParse(t3).success, false);
});
