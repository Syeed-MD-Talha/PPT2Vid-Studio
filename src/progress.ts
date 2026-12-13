import type { Job } from "./types";
export function progressLabel(
  job: Pick<Job, "kind" | "stage" | "completed" | "total">,
  slides: number,
) {
  const slide = job.stage.match(/slide (\d+) of (\d+)/i);
  if (slide) return `Slide ${slide[1]} of ${slide[2]}`;
  if (/Generating narration|Loading local Mini voice model|Preparing local voice workers/i.test(job.stage))
    return `${slides} slides · generating voiceover`;
  if (/Rendering video/.test(job.stage) && job.total === 100)
    return `${job.completed}% rendered · ${slides} slides`;
  if (job.kind === "auto_video") return `${slides} slides · ${job.stage}`;
  return `${job.completed} of ${job.total} steps`;
}
