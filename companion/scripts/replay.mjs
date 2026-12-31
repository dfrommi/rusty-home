// Local regression run: no movies, frames or readings are uploaded.
import { chromium } from "playwright-core";
import { createServer } from "vite";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";
const cases = [
  [6290, "0304961595", 437],
  [6291, "0304961601", 571],
  [6292, "0304949685", undefined], // Unlit LCD: fail closed.
  [6293, "0304949685", 180],
  [6295, "0304961601", 571],
  [6296, "0304961595", 437],
  // Ten frames showing 00571. Obscure the middle of the barcode in eight.
  [
    6295,
    "0304961601",
    571,
    ",trim=start_frame=35:end_frame=45,setpts=PTS-STARTPTS,drawbox=x=341:y=630:w=28:h=56:color=white:t=fill:enable='mod(n,5)'",
  ],
];
const browser = await chromium.launch({ channel: "chrome" });
const server = await createServer({ server: { host: "127.0.0.1" } });
try {
  await server.listen();
  const page = await browser.newPage({
    viewport: { width: 375, height: 550 },
    isMobile: true,
    hasTouch: true,
  });
  const sample = {};
  await page.goto(server.resolvedUrls.local[0]);
  for (const [id, barcode, expected, filter = ""] of cases) {
    const dir = mkdtempSync(join(tmpdir(), "replay-"));
    try {
      execFileSync("ffmpeg", [
        "-loglevel",
        "error",
        "-i",
        join(process.argv[2], `IMG_${id}.MOV`),
        "-vf",
        `fps=5,crop=640:960${filter}`,
        join(dir, "%03d.png"),
      ]);
      await page.evaluate(async () => {
        const { createDetector, consensus } = await import("/src/scanner.ts");
        const preview = document.createElement("canvas");
        window.detect = createDetector(preview.getContext("2d"));
        window.confirmReading = consensus();
      });
      const frames = readdirSync(dir).sort();
      let found = 0;
      const readings = [];
      for (const [i, file] of frames.entries()) {
        const imageURL =
          "data:image/png;base64," +
          readFileSync(join(dir, file)).toString("base64");
        const { observation, confirmed } = await page.evaluate(
          async ([url, time]) => {
            const image = new Image();
            image.src = url;
            await image.decode();
            const observation = await window.detect(image, time);
            return {
              observation,
              confirmed: window.confirmReading(observation, time),
            };
          },
          [imageURL, i * 200],
        );
        if (observation) {
          if (!observation.tracked) {
            found++;
            if (observation.value === expected) sample[id] ??= imageURL;
          }
          assert.equal(observation.barcode, barcode);
          if (observation.value === undefined) assert.ok(observation.reason);
        }
        if (confirmed) readings.push([i, confirmed.value]);
      }
      console.log(id, `${found}/${frames.length} barcodes`, readings);
      assert.ok(found > 0);
      if (filter) assert.equal(found, 2);
      assert.deepEqual(
        [...new Set(readings.map(([, value]) => value))],
        expected === undefined ? [] : [expected],
      );
    } finally {
      rmSync(dir, { recursive: true });
    }
  }
  // Feed real LCDs to the camera UI. Switching meters must not move entered digits.
  await page.evaluate(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 640;
    canvas.height = 960;
    const ctx = canvas.getContext("2d");
    const image = new Image();
    window.aim = async (url) => {
      image.src = url;
      await image.decode();
    };
    navigator.mediaDevices.getUserMedia = async () => {
      setInterval(() => {
        if (image.complete) ctx.drawImage(image, 0, 0);
      }, 100);
      const stream = canvas.captureStream(10);
      stream.getVideoTracks()[0].applyConstraints = async ({ advanced }) => {
        window.lightRequested = advanced.some((c) => c.torch === true);
        // A rejected light request must not disable the camera or detection.
        throw new DOMException("No torch", "NotSupportedError");
      };
      return stream;
    };
  });
  const point = (id) => page.evaluate((url) => window.aim(url), sample[id]);
  const button = (name) => page.getByRole("button", { name, exact: true });
  page.setDefaultTimeout(5000);
  await point(6291);
  await button("Runde starten").tap();
  await page.getByRole("heading", { name: "Wohnzimmer (klein)" }).waitFor();
  assert.equal(await page.evaluate(() => window.lightRequested), true);
  assert.equal(await button("Licht").count(), 0);
  assert.equal(await button("Ziffern-Auto").count(), 0);
  assert.equal(
    await page.evaluate(() => document.documentElement.scrollHeight),
    550,
  );

  await button("Vorschlag: 571").waitFor();
  assert.equal(await page.locator("output").innerText(), "–");
  await button("Standbild").tap();
  await button("Vorschlag: 571").tap();
  await point(6292);
  await button("Live").tap();
  await page.getByText(/Küche erkannt/).waitFor();
  assert.equal(await page.locator("output").innerText(), "571");
  assert.ok(await button("Speichern & weiter").isDisabled());
  await point(6291);
  await button("Speichern & weiter").tap();
  await point(6292);
  await page.getByRole("heading", { name: "Küche" }).waitFor();
  await button("1").tap();
  assert.equal(await page.locator("output").innerText(), "1");
  console.log(
    "Automatic light request, meter selection, suggestion, freeze and change of meter passed.",
  );
} finally {
  await browser.close();
  await server.close();
}
