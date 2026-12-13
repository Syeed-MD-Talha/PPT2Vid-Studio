import fs from "node:fs";
import path from "node:path";
import http from "node:http";
import os from "node:os";
import {
  selectComposition,
  renderMedia,
  openBrowser,
} from "@remotion/renderer";
import { TimelineSchema } from "./contracts.mjs";
const emit = (message) => process.stdout.write(JSON.stringify(message) + "\n");
async function main() {
  const [action, rootArg, timelineArg, output, resources] =
    process.argv.slice(2);
  if (action === "version") {
    emit({ protocol: 1, remotion: "4.0.541" });
    return;
  }
  if (action !== "render" || !rootArg || !timelineArg || !output || !resources)
    throw Error(
      "Expected render <project-root> <timeline.json> <output.mp4> <resources>",
    );
  const root = fs.realpathSync(rootArg);
  const timeline = TimelineSchema.parse(
    JSON.parse(fs.readFileSync(timelineArg, "utf8")),
  );
  const allowed = new Map();
  for (const asset of new Set([
    timeline.audio,
    ...timeline.scenes.flatMap((s) => [
      s.image,
      ...s.stages.map((v) => v.image),
    ]),
  ])) {
    const resolved = fs.realpathSync(path.join(root, asset));
    const relative = path.relative(root, resolved);
    if (relative.startsWith("..") || path.isAbsolute(relative))
      throw Error("Asset escaped project");
    allowed.set("/" + asset, resolved);
  }
  const server = http.createServer((req, res) => {
    let key;
    try {
      key = decodeURIComponent(new URL(req.url, "http://localhost").pathname);
    } catch {
      res.writeHead(400).end();
      return;
    }
    const file = allowed.get(key);
    if (!file) {
      res.writeHead(404).end();
      return;
    }
    const size = fs.statSync(file).size;
    const mime = file.endsWith(".wav") ? "audio/wav" : "image/png";
    res.setHeader("Access-Control-Allow-Origin", "*");
    res.setHeader("Content-Type", mime);
    res.setHeader("Accept-Ranges", "bytes");
    const range = req.headers.range?.match(/^bytes=(\d+)-(\d*)$/);
    if (range) {
      const start = Number(range[1]),
        end = range[2] ? Math.min(Number(range[2]), size - 1) : size - 1;
      if (start > end || start >= size) {
        res.writeHead(416).end();
        return;
      }
      res.writeHead(206, {
        "Content-Range": `bytes ${start}-${end}/${size}`,
        "Content-Length": end - start + 1,
      });
      fs.createReadStream(file, { start, end }).pipe(res);
    } else {
      res.writeHead(200, { "Content-Length": size });
      fs.createReadStream(file).pipe(res);
    }
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  try {
    const assetBase = `http://127.0.0.1:${server.address().port}/`;
    const serveUrl = path.join(resources, "worker/composition");
    const browserExecutable = path.join(
      resources,
      "runtime/chrome/chrome-headless-shell.exe",
    );
    if (!fs.existsSync(browserExecutable))
      throw Error(
        "Bundled Chrome Headless Shell is missing; run prepare:runtime",
      );
    const binariesDirectory = path.join(resources, "runtime/compositor");
    const inputProps = { timeline, assetBase };
    const options = {
      serveUrl,
      inputProps,
      browserExecutable,
      binariesDirectory,
      logLevel: "error",
    };
    const browser = await openBrowser("chrome", {
      browserExecutable,
      logLevel: "error",
    });
    options.puppeteerInstance = browser;
    const requested = Number(process.env.PPT2VID_RENDER_CONCURRENCY);
    const concurrency =
      Number.isInteger(requested) && requested >= 1 && requested <= 4
        ? requested
        : Math.max(
            1,
            Math.min(
              4,
              Math.floor(os.availableParallelism() / 2),
              Math.floor(os.totalmem() / (3 * 1024 ** 3)),
              Math.floor(os.freemem() / (768 * 1024 ** 2)),
            ),
          );
    emit({ type: "stage", stage: "render", concurrency });
    const temporary = output + ".partial.mp4";
    try {
      const composition = await selectComposition({ ...options, id: "Studio" });
      let lastProgress = 0;
      await renderMedia({
        ...options,
        composition,
        codec: "h264",
        audioCodec: "aac",
        audioSampleRate: 48000,
        pixelFormat: "yuv420p",
        colorSpace: "bt709",
        imageFormat: "jpeg",
        jpegQuality: 95,
        x264Preset: "veryfast",
        crf: 20,
        concurrency,
        outputLocation: temporary,
        overwrite: true,
        onProgress: (p) => {
          if (Date.now() - lastProgress >= 250 || p.progress === 1) {
            lastProgress = Date.now();
            emit({ type: "progress", progress: p.progress });
          }
        },
      });
      fs.renameSync(temporary, output);
    } catch (e) {
      try {
        fs.unlinkSync(temporary);
      } catch {}
      throw e;
    } finally {
      await browser.close({ silent: true });
    }
    emit({
      type: "finished",
      output,
      duration_frames: timeline.duration_frames,
    });
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
}
main().catch((e) => {
  process.stderr.write(String(e.message) + "\n");
  process.exitCode = 1;
});
