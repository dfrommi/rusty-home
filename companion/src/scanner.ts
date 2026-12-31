import { prepareZXingModule, readBarcodes } from "zxing-wasm/reader";
import wasmUrl from "zxing-wasm/reader/zxing_reader.wasm?url";
import { readDisplay } from "./display";

prepareZXingModule({ overrides: { locateFile: () => wasmUrl } });

// A tracked frame can keep the magnifier aligned, but cannot select a room.
export function identify() {
  let previous: string | undefined;
  let seen = 0;
  return (frame: Observation | undefined, now: number) => {
    if (!frame || frame.tracked) return;
    const repeat = previous === frame.barcode && now - seen <= 1200;
    previous = frame.barcode;
    seen = now;
    if (repeat) return frame.barcode;
  };
}

export type Observation = {
  barcode: string;
  value?: number;
  reason?: string;
  tracked?: boolean;
  label?: { x: number; y: number; width: number };
};

// Require three matching observations within two seconds. A different meter or
// a conflicting value cancels a candidate; a dropped frame doesn't.
export function consensus() {
  let verified = false;
  let candidate: Observation | undefined;
  let start = 0,
    count = 0;
  return (observation: Observation | undefined, time: number) => {
    if (!observation) return;
    if (observation.barcode !== candidate?.barcode || time - start > 2000)
      candidate = undefined;
    if (observation.value === undefined) return;
    if (candidate?.value !== observation.value) {
      verified = false;
      candidate = observation;
      count = 0;
      start = time;
    }
    // A cached identity alone must never validate a new reading.
    if (!observation.tracked) verified = true;
    if (++count >= 3 && verified) return observation;
  };
}

function context(width: number, height: number) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  return canvas.getContext("2d", { willReadFrequently: true })!;
}

function barcodeBand(data: Uint8ClampedArray) {
  // The barcode is the strongest run of vertical stripes. Restrict decoding
  // to that band so white housing and shadows don't dominate the histogram.
  let peak = 0,
    cx = 0,
    cy = 0;
  for (let row = 340; row < 820; row += 3) {
    let score = 0,
      center = 0;
    for (let col = 60; col < 580; col++) {
      const i = (row * 640 + col) * 4 + 1;
      const contrast = Math.max(0, Math.abs(data[i] - data[i + 4]) - 25);
      score += contrast;
      center += contrast * col;
    }
    if (score > peak) {
      peak = score;
      cx = Math.round(center / score);
      cy = row;
    }
  }
  if (peak < 1000) return;
  const left = Math.max(0, Math.min(320, cx - 160)),
    top = cy - 30;
  return { left, top };
}

// A narrow bar may span only one camera pixel. Restore contrast across the
// bars, not along them. Sample at native-pixel intervals even after scaling.
function sharpenBars({ data, width, height }: ImageData, zoom: number) {
  const stride = 4 * zoom;
  const row = new Uint8ClampedArray(width * 4);
  for (let y = 0; y < height; y++) {
    const offset = y * row.length;
    row.set(data.subarray(offset, offset + row.length));
    for (let i = 3 * stride + 1; i < row.length - 3 * stride; i += 4) {
      // Use green for luminance, as in barcodeBand.
      let neighbors = 0;
      for (let d = stride; d <= 3 * stride; d += stride) {
        neighbors += row[i - d] + row[i + d];
      }
      const value = 2 * row[i] - neighbors / 6;
      const k = offset + i;
      data[k - 1] = data[k] = data[k + 1] = value;
    }
  }
}

// Keep both the LCD and the ITF label in the same snapshot. ZXing can miss
// the narrow bars at native resolution, so enlarge just the barcode region.
export function createDetector(preview?: CanvasRenderingContext2D) {
  const frame = context(640, 960),
    bars = context(1280, 240);
  let anchor:
    | {
        barcode: string;
        x: number;
        y: number;
        width: number;
        time: number;
        left: number;
        top: number;
      }
    | undefined;
  return async (
    source: HTMLVideoElement | HTMLImageElement,
    time = performance.now(),
  ): Promise<Observation | undefined> => {
    const w =
      source instanceof HTMLVideoElement
        ? source.videoWidth
        : source.naturalWidth;
    const h =
      source instanceof HTMLVideoElement
        ? source.videoHeight
        : source.naturalHeight;
    const scale = Math.min(1, w / 640, h / 960);
    frame.drawImage(
      source,
      (w - 640 * scale) / 2,
      (h - 960 * scale) / 2,
      640 * scale,
      960 * scale,
      0,
      0,
      640,
      960,
    );
    const { data } = frame.getImageData(0, 0, 640, 960);
    const band = barcodeBand(data);
    if (!band) {
      anchor = undefined;
      return;
    }
    const { left, top } = band;
    let tracked = true;
    for (const zoom of [2, 3, 1, 4]) {
      const bw = 320 * zoom,
        bh = 60 * zoom;
      bars.drawImage(frame.canvas, left, top, 320, 60, 0, 0, bw, bh);
      const pixels = bars.getImageData(0, 0, bw, bh);
      if (zoom > 1) sharpenBars(pixels, zoom);
      const codes = await readBarcodes(pixels, {
        formats: ["ITF"],
        tryRotate: false,
        tryInvert: false,
        minLineCount: 1,
        validateOptionalChecksum: true,
      });
      if (codes.length === 0) continue;
      anchor = undefined;
      if (codes.length !== 1) return;
      const {
        text: barcode,
        position: { topLeft, topRight, bottomLeft },
      } = codes[0];
      if (!/^0\d{9}$/.test(barcode)) return;
      const x = left + (topLeft.x + topRight.x) / (2 * zoom),
        y = top + (topLeft.y + bottomLeft.y) / (2 * zoom),
        width = (topRight.x - topLeft.x) / zoom;
      anchor = { barcode, x, y, width, left, top, time };
      tracked = false;
      break;
    }
    if (!anchor) return;
    // Follow the stripe band briefly between successful decodes. Only reuse
    // the geometry, never the LCD pixels; stop on a jump or lost label.
    const dxBand = left - anchor.left,
      dyBand = top - anchor.top;
    if (
      time - anchor.time > 1200 ||
      Math.hypot(dxBand, dyBand) > anchor.width * 0.3
    ) {
      anchor = undefined;
      return;
    }
    const { barcode, width } = anchor;
    const x = anchor.x + dxBand,
      y = anchor.y + dyBand;
    const pixel = (x: number, y: number) => {
      if (x < 0 || x >= 640 || y < 0 || y >= 960) return NaN;
      const k = (y * 640 + x) * 4;
      return (data[k] + 2 * data[k + 1] + data[k + 2]) / 4;
    };
    const { value, reason } = readDisplay(pixel, x, y, width);
    if (preview) {
      // Show the actual analysis frame, not the next live video frame.
      // Include the expected LCD area even when its edges were missed.
      const { width: w, height: h } = preview.canvas;
      const scale = w / (width * 1.32);
      const dx = w / 2 - x * scale,
        dy = h / 2 - (y - 2.2 * width) * scale;
      preview.clearRect(0, 0, w, h);
      preview.drawImage(
        frame.canvas,
        dx,
        dy,
        frame.canvas.width * scale,
        frame.canvas.height * scale,
      );
    }
    return { barcode, tracked, value, reason, label: { x, y, width } };
  };
}
