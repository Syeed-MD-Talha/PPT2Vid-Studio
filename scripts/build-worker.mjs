import path from "node:path";
import fs from "node:fs/promises";
import { bundle } from "@remotion/bundler";
import { build } from "esbuild";
const out = path.resolve("resources/worker");
await fs.mkdir(out, { recursive: true });
await bundle({
  entryPoint: path.resolve("video-worker/src/root.tsx"),
  outDir: path.join(out, "composition"),
  onProgress: () => {},
});
await build({
  entryPoints: ["video-worker/src/worker.mjs"],
  outfile: path.join(out, "worker.cjs"),
  bundle: true,
  platform: "node",
  target: "node24",
  format: "cjs",
  define: { "import.meta.url": "__worker_meta_url" },
  banner: {
    js: "const __worker_meta_url = require('node:url').pathToFileURL(__filename).href;",
  },
  external: ["@remotion/compositor-win32-x64-msvc"],
});
console.log("Prebuilt Remotion composition and self-contained Node worker.");
