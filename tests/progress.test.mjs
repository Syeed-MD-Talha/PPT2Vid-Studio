import test from "node:test";
import assert from "node:assert/strict";
import { progressLabel } from "../src/progress.ts";
test("speech clip totals are not presented as slide totals", () => {
  assert.equal(
    progressLabel(
      {
        kind: "auto_video",
        stage: "Voiceover · slide 3 of 13",
        completed: 11,
        total: 66,
      },
      13,
    ),
    "Slide 3 of 13",
  );
  assert.equal(
    progressLabel(
      {
        kind: "auto_video",
        stage: "Generating narration",
        completed: 11,
        total: 66,
      },
      13,
    ),
    "13 slides · generating voiceover",
  );
});
test("script and render counters have explicit units", () => {
  assert.equal(
    progressLabel(
      {
        kind: "auto_video",
        stage: "Writing script · slide 6 of 13 · extracted text",
        completed: 5,
        total: 13,
      },
      13,
    ),
    "Slide 6 of 13",
  );
  assert.equal(
    progressLabel(
      {
        kind: "auto_video",
        stage: "Rendering video · 42%",
        completed: 42,
        total: 100,
      },
      13,
    ),
    "42% rendered · 13 slides",
  );
});
