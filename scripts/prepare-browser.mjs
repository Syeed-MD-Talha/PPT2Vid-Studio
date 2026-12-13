import { ensureBrowser } from "@remotion/renderer";
import fs from "node:fs/promises";
import path from "node:path";
const browser = await ensureBrowser();
if (!browser.path) throw Error("Chrome Headless Shell setup failed");
await fs.cp(
  path.dirname(browser.path),
  path.resolve("resources/runtime/chrome"),
  { recursive: true },
);
console.log("Pinned Remotion browser copied into runtime resources.");
