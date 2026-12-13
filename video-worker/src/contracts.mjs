import { z } from "zod";
const asset = z
  .string()
  .min(1)
  .max(300)
  .refine(
    (s) =>
      !s.includes("..") &&
      !s.includes(":") &&
      !s.includes("\\") &&
      !s.startsWith("/") &&
      !s.includes("\0"),
    "Asset must be a safe project-relative path",
  );
const integer = z.number().int().nonnegative().max(100_000_000);
export const TimelineSchema = z
  .object({
    schema_version: z.literal(1),
    fps: z.literal(30),
    width: z.union([z.literal(1920), z.literal(1280)]),
    height: z.union([z.literal(1080), z.literal(720)]),
    duration_frames: integer.min(1).max(30 * 60 * 60),
    sample_rate: z.literal(24000),
    total_samples: integer,
    audio: asset,
    captions_enabled: z.boolean(),
    scenes: z
      .array(
        z
          .object({
            slide_id: z.string(),
            image: asset,
            start_frame: integer,
            duration_frames: integer.min(1),
            effect: z.enum(["fade", "pan_zoom", "none"]),
            stages: z
              .array(z.object({ at_frame: integer, image: asset }).strict())
              .max(8)
              .default([]),
            focus: z
              .array(
                z
                  .object({
                    start_frame: integer,
                    end_frame: integer,
                    bbox: z
                      .object({
                        x: z.number().finite().min(0).max(1),
                        y: z.number().finite().min(0).max(0.83),
                        w: z.number().finite().positive().max(1),
                        h: z.number().finite().positive().max(0.83),
                      })
                      .strict(),
                  })
                  .strict(),
              )
              .max(20)
              .default([]),
          })
          .strict(),
      )
      .min(1)
      .max(50),
    captions: z
      .array(
        z
          .object({
            text: z.string().max(4000),
            start_frame: integer,
            end_frame: integer,
            start_sample: integer,
            end_sample: integer,
          })
          .strict(),
      )
      .max(2000),
  })
  .strict()
  .superRefine((t, ctx) => {
    if (t.width * 9 !== t.height * 16)
      ctx.addIssue({ code: "custom", message: "Output must be 16:9" });
    let cursor = 0;
    for (const scene of t.scenes) {
      if (scene.start_frame !== cursor)
        ctx.addIssue({ code: "custom", message: "Scenes must be contiguous" });
      cursor = scene.start_frame + scene.duration_frames;
      let last = -1;
      for (const stage of scene.stages) {
        if (
          stage.at_frame <= last ||
          stage.at_frame >= scene.duration_frames ||
          (last === -1 && stage.at_frame !== 0)
        )
          ctx.addIssue({
            code: "custom",
            message: "Invalid reveal stage ordering",
          });
        last = stage.at_frame;
      }
      for (const f of scene.focus)
        if (
          f.start_frame >= f.end_frame ||
          f.end_frame > scene.duration_frames ||
          f.bbox.x + f.bbox.w > 1 ||
          f.bbox.y + f.bbox.h > 0.83
        )
          ctx.addIssue({
            code: "custom",
            message: "Focus cue is out of bounds",
          });
    }
    if (cursor !== t.duration_frames)
      ctx.addIssue({ code: "custom", message: "Scene duration mismatch" });
    for (const c of t.captions)
      if (
        c.end_frame <= c.start_frame ||
        c.end_frame > t.duration_frames ||
        c.end_sample <= c.start_sample ||
        c.end_sample > t.total_samples
      )
        ctx.addIssue({ code: "custom", message: "Invalid caption interval" });
  });
