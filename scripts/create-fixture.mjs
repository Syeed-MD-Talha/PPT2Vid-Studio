import pptxgen from "pptxgenjs";
import JSZip from "jszip";
import fs from "node:fs/promises";
const pptx = new pptxgen();
pptx.layout = "LAYOUT_WIDE";
pptx.author = "PPT2Vid Studio";
pptx.subject = "Rights-cleared local feasibility fixture";
pptx.title = "A clearer path from slides to stories";
pptx.company = "PPT2Vid Studio";
pptx.lang = "en-US";
const navy = "14232D",
  lime = "C4ED95",
  white = "F3F5EF",
  gray = "A6B4BA";
const titles = [
  "A clearer path from slides to stories",
  "Local by design",
  "One pipeline. Five deliberate steps.",
  "Measured results, honest claims",
  "Ready for your next presentation",
];
const scripts = [
  "Welcome to PPT2Vid Studio. Turn your presentation into a narrated video, while keeping your original slides recognizable.",
  "Your presentation stays on this device. Speech runs locally. You can write every narration yourself, without using an AI provider.",
  "First, import the slides. Then review your narration, generate speech, preview the timing, and export the finished video.",
  "This chart contains sample data for testing. These values demonstrate chart preservation, rather than measured product performance.",
  "The finished video brings together your original slides, locally generated speech, and captions based on the actual audio.",
];
for (let i = 0; i < 5; i++) {
  const s = pptx.addSlide();
  s.background = { color: navy };
  s.addText("PPT2VID / LOCAL STUDIO", {
    x: 0.7,
    y: 0.5,
    w: 10,
    h: 0.3,
    color: lime,
    fontSize: 12,
    charSpacing: 3,
    fontFace: "Aptos",
  });
  s.addText(titles[i], {
    x: 0.7,
    y: 1.2,
    w: 10.9,
    h: 1.5,
    color: white,
    fontSize: 38,
    bold: true,
    fontFace: "Aptos",
    breakLine: false,
  });
  if (i === 0) {
    s.addText("YOUR IDEAS. IN MOTION.", {
      x: 0.75,
      y: 3.5,
      w: 10,
      h: 0.6,
      color: gray,
      fontSize: 20,
    });
    s.addShape(pptx.ShapeType.line, {
      x: 0.75,
      y: 4.5,
      w: 8,
      h: 0,
      line: { color: lime, width: 3 },
    });
  }
  if (i === 1) {
    for (const [j, t] of [
      "Original slides",
      "Offline speech",
      "Your API key",
    ].entries()) {
      s.addShape(pptx.ShapeType.roundRect, {
        x: 0.75 + j * 4.1,
        y: 3.2,
        w: 3.7,
        h: 1.9,
        fill: { color: "203541" },
        line: { color: "36505F" },
        radius: 0.2,
      });
      s.addText(t, {
        x: 1 + j * 4.1,
        y: 3.7,
        w: 3.2,
        h: 0.5,
        fontSize: 22,
        color: white,
      });
    }
  }
  if (i === 2) {
    for (const [j, t] of [
      "Import",
      "Narrate",
      "Voice",
      "Preview",
      "Export",
    ].entries()) {
      s.addShape(pptx.ShapeType.rect, {
        x: 0.7 + j * 2.5,
        y: 3.6,
        w: 2.15,
        h: 1,
        fill: { color: j === 4 ? lime : "2B414D" },
        line: { color: "2B414D" },
      });
      s.addText(t, {
        x: 0.7 + j * 2.5,
        y: 3.85,
        w: 2.15,
        h: 0.5,
        align: "center",
        fontSize: 18,
        color: j === 4 ? navy : white,
      });
    }
  }
  if (i === 3) {
    s.addChart(
      pptx.ChartType.bar,
      [
        {
          name: "Fixture values",
          labels: ["A", "B", "C"],
          values: [20, 40, 60],
        },
      ],
      {
        x: 0.8,
        y: 3,
        w: 10.8,
        h: 2.7,
        showTitle: false,
        showLegend: false,
        chartColors: [lime],
        showValue: true,
        catAxisLabelColor: white,
        valAxisLabelColor: white,
        showCatName: false,
      },
    );
  }
  if (i === 4) {
    s.addText("Write. Listen. Preview. Export.", {
      x: 0.75,
      y: 3.6,
      w: 11,
      h: 0.8,
      color: lime,
      fontSize: 29,
    });
    s.addText("Unicode check: café · naïve · Ελληνικά", {
      x: 0.75,
      y: 4.8,
      w: 11,
      h: 0.6,
      color: gray,
      fontSize: 16,
    });
  }
  s.addText(String(i + 1).padStart(2, "0"), {
    x: 11.9,
    y: 6.8,
    w: 0.7,
    h: 0.3,
    color: gray,
    fontSize: 12,
    align: "right",
  });
  s.addNotes(scripts[i]);
}
await fs.mkdir("tests/fixtures", { recursive: true });
const file = "tests/fixtures/five-slides.pptx";
await pptx.writeFile({ fileName: file });
// Wrap two genuine shapes in a group to exercise safe group handling.
const zip = await JSZip.loadAsync(await fs.readFile(file));
let xml = await zip.file("ppt/slides/slide2.xml").async("string");
const shapes = [...xml.matchAll(/<p:sp>.*?<\/p:sp>/gs)].map((m) => m[0]);
const children = shapes.slice(2, 4).join("");
if (children) {
  const group =
    '<p:grpSp><p:nvGrpSpPr><p:cNvPr id="9000" name="Fixture group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="12192000" cy="6858000"/><a:chOff x="0" y="0"/><a:chExt cx="12192000" cy="6858000"/></a:xfrm></p:grpSpPr>' +
    children +
    "</p:grpSp>";
  xml = xml.replace(children, group);
  zip.file("ppt/slides/slide2.xml", xml);
}
await fs.writeFile(file, await zip.generateAsync({ type: "nodebuffer" }));
await fs.writeFile(
  "tests/fixtures/scripts.json",
  JSON.stringify(scripts, null, 2),
);
console.log(
  "Created five-slide PPTX with notes, grouped shapes, chart and Unicode.",
);
