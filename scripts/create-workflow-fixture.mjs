import pptxgen from "pptxgenjs";
import fs from "node:fs/promises";
const p = new pptxgen();
p.layout = "LAYOUT_WIDE";
p.author = "PPT2Vid Studio";
p.title = "Progressive workflow fixture";
const s = p.addSlide();
s.background = { color: "14232D" };
s.addText("A workflow, one step at a time.", {
  x: 0.6,
  y: 0.75,
  w: 12,
  h: 0.9,
  fontSize: 33,
  bold: true,
  color: "F3F5EF",
  fontFace: "Arial",
});
s.addText("GENUINE STAGED RASTER / SIX INDEPENDENT NODES", {
  x: 0.6,
  y: 1.8,
  w: 12,
  h: 0.4,
  fontSize: 11,
  charSpacing: 2,
  color: "A8C28B",
});
const names = [
  "Clinician",
  "Triage",
  "Scheduler",
  "Coder",
  "Sandbox",
  "Verifier",
];
for (let i = 0; i < 6; i++) {
  const x = 0.55 + i * 2.1;
  if (i > 0)
    s.addShape(p.ShapeType.line, {
      x: x - 0.4,
      y: 3.7,
      w: 0.4,
      h: 0,
      line: {
        color: "BBDD93",
        width: 2,
        beginArrowType: "none",
        endArrowType: "triangle",
      },
    });
  s.addText(names[i], {
    x,
    y: 3.05,
    w: 1.7,
    h: 1.3,
    fontSize: 17,
    bold: true,
    color: "14232D",
    align: "center",
    valign: "mid",
    shape: p.ShapeType.roundRect,
    fill: { color: "C4ED95" },
    line: { color: "C4ED95" },
  });
}
s.addNotes(
  "A clinician submits the request. Triage determines its priority. The scheduler chooses the next step. The coder prepares the change. The sandbox isolates the work. The verifier checks the result.",
);
await fs.mkdir("tests/fixtures", { recursive: true });
await p.writeFile({ fileName: "tests/fixtures/workflow-six-nodes.pptx" });
console.log("Created six independent nodes and five connectors.");
