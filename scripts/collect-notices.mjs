import fs from "node:fs/promises";
import path from "node:path";
const output = path.resolve("resources/notices/npm");
await fs.mkdir(output, { recursive: true });
const catalog = [];
async function inspect(folder) {
  let pkg;
  try {
    pkg = JSON.parse(
      await fs.readFile(path.join(folder, "package.json"), "utf8"),
    );
  } catch {
    return;
  }
  const name = (pkg.name || path.basename(folder)).replaceAll("/", "__");
  const dest = path.join(output, name);
  await fs.mkdir(dest, { recursive: true });
  for (const entry of await fs.readdir(folder, { withFileTypes: true })) {
    if (
      entry.isFile() &&
      /^(license|copying|notice|copyright)/i.test(entry.name)
    )
      await fs.copyFile(
        path.join(folder, entry.name),
        path.join(dest, entry.name),
      );
  }
  catalog.push({
    name: pkg.name,
    version: pkg.version,
    license: pkg.license,
    repository: pkg.repository,
  });
}
for (const entry of await fs.readdir("node_modules", { withFileTypes: true })) {
  if (!entry.isDirectory() || entry.name.startsWith(".")) continue;
  const dir = path.resolve("node_modules", entry.name);
  if (entry.name.startsWith("@")) {
    for (const child of await fs.readdir(dir, { withFileTypes: true }))
      if (child.isDirectory()) await inspect(path.join(dir, child.name));
  } else await inspect(dir);
}
await fs.writeFile(
  path.resolve("resources/notices/npm-dependencies.json"),
  JSON.stringify(catalog, null, 2),
);
console.log(
  `Collected npm attribution files for ${catalog.length} packages. This is an inventory, not legal clearance.`,
);
