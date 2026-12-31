// HCA5xxx: the LCD is about 0.8 barcode widths across, 2.2 widths above it.
// Find the upper bezel and both sides again in every frame (handheld movement).
type Pixel = (x: number, y: number) => number;
type Reading =
  { value: number; reason?: never } | { reason: string; value?: never };
export type Display = Reading & {
  bounds?: { left: number; top: number; width: number };
};
export function readDisplay(
  pixel: Pixel,
  x: number,
  y: number,
  width: number,
): Display {
  const px = (a: number, b: number) => pixel(Math.round(a), Math.round(b));
  const edge = (cx: number, from: number, to: number) => {
    let best = 0,
      top = 0;
    for (let j = Math.round(from); j <= to; j++) {
      let drop = 0;
      for (let k = -4; k <= 4; k++) {
        const col = cx + k * width * 0.012;
        drop += px(col, j - 2) - px(col, j);
      }
      if (drop > best) {
        top = j;
        best = drop;
      }
    }
    return best > 9 * 38 ? top : undefined;
  };
  const top = edge(x, y - 2.85 * width, y - 2.04 * width);
  if (top === undefined) return { reason: "LCD-Oberkante nicht gefunden" };
  const side = (direction: number) => {
    let best = 0,
      result = 0;
    for (let i = Math.floor(width * 0.19); i <= width * 0.62; i++) {
      const col = x + i * direction;
      let rise = 0;
      for (let k = 0; k < 8; k++) {
        const row = top + width * (0.06 + k * 0.014);
        rise +=
          Math.min(
            px(col + 2 * direction, row),
            px(col + 6 * direction, row),
            px(col + 10 * direction, row),
          ) - Math.max(px(col, row), px(col - 4 * direction, row));
      }
      if (rise > best) {
        result = col;
        best = rise;
      }
    }
    return best > 8 * 32 ? Math.round(result) : undefined;
  };
  // Reflections can make the LCD as bright as the housing. In that case
  // follow the dark top bezel to its ends instead of looking for side contrast.
  const bezelEnd = (direction: number) => {
    const tolerance = Math.ceil(width * 0.05);
    let last: number | undefined;
    let gaps = 0;
    for (let i = Math.floor(width * 0.19); i <= width * 0.62; i++) {
      const col = Math.round(x + i * direction);
      let drop = 0;
      for (let j = top - tolerance; j <= top + tolerance; j++) {
        drop = Math.max(drop, px(col, j - 2) - px(col, j));
      }
      if (drop > 38) {
        last = col;
        gaps = 0;
      } else if (++gaps >= 3) return last;
    }
    return undefined;
  };
  const plausible = (span: number) =>
    span >= width * 0.64 && span <= width * 0.98;
  let left = side(-1),
    right = side(1);
  // Without a distinct side, the outer stroke of a digit can win instead.
  if (
    left === undefined ||
    right === undefined ||
    !plausible(right - left + 1)
  ) {
    left = bezelEnd(-1);
    right = bezelEnd(1);
  }
  if (left === undefined || right === undefined)
    return { reason: "LCD-Seiten nicht gefunden" };
  const w = right - left + 1;
  const bounds = { left, top, width: w };
  if (w < 75)
    return { bounds, reason: `LCD zu klein (${w} px) · Näher kommen` };
  if (!plausible(w))
    return { bounds, reason: `LCD-Breite unplausibel (${w} px)` };
  const leftTop = edge(left + 0.16 * w, top - 0.065 * w, top + 0.065 * w);
  const rightTop = edge(left + 0.84 * w, top - 0.065 * w, top + 0.065 * w);
  if (
    leftTop === undefined ||
    rightTop === undefined ||
    Math.abs(leftTop - rightTop) > w * 0.08
  )
    return { bounds, reason: "Oberkante unsicher · Gerade halten" };
  // Coordinates in hundredths of the LCD width. Correct for a tilted top edge.
  const sample = (u: number, v: number) =>
    px(
      left + (u * w) / 100,
      leftTop + ((rightTop - leftTop) * (u - 16)) / 68 + (v * w) / 100,
    );
  return { bounds, ...decodeDigits(sample) };
}

// Seven segments, top to bottom and left to right. This LCD lights the
// upper-left segment of 7 as well: the bezel above a 1 can mimic a top bar.
const segments = [
  "1110111",
  "0010010",
  "1011101",
  "1011011",
  "0111010",
  "1101011",
  "1101111",
  "1110010",
  "1111111",
  "1111011",
];

// The current reading always fits four digits. Fit the leading zero instead
// of using the plastic bezel as the top stroke of every digit.
function calibrateZero(sample: Pixel) {
  // Estimate the background inside the two halves, clear of the middle bar.
  const background =
    (sample(25.5, 7) + sample(25.5, 9) + sample(24.5, 16) + sample(24.5, 18)) /
    4;
  if (background < 45) return { reason: "LCD zu dunkel" };

  // Locate the center of each vertical stroke by weighting darker columns
  // more heavily. Ignore the first 20 brightness levels of LCD texture.
  function side(x: number, y: number) {
    let mass = 0,
      sum = 0,
      ink = 255;
    for (let u = x - 3; u <= x + 3; u += 0.5) {
      let level = 0;
      for (let j = -2; j <= 2; j++) level += sample(u, y + j) / 5;
      const weight = Math.max(0, background - level - 20);
      mass += weight;
      sum += u * weight;
      ink = Math.min(ink, level);
    }
    return { x: sum / mass, ink };
  }
  const tl = side(22, 7),
    tr = side(29, 7),
    bl = side(21, 17),
    br = side(28, 17);
  const ink = (tl.ink + tr.ink + bl.ink + br.ink) / 4;
  const threshold = (ink + background) / 2;
  if (background - ink < 40) return { reason: "Zu wenig Kontrast" };
  if ([tl, tr, bl, br].some((s) => s.ink >= threshold || !Number.isFinite(s.x)))
    return { reason: "Führende Null nicht erkennbar" };

  // Measure the slant between the upper and lower pairs, ten units apart.
  const upper = (tl.x + tr.x) / 2,
    lower = (bl.x + br.x) / 2;
  const halfWidth = (tr.x - tl.x + br.x - bl.x) / 4;
  if (halfWidth < 2.6 || halfWidth > 4.6 || Math.abs(upper - lower) > 2.4)
    return { reason: "Führende Null nicht erkennbar" };
  const center = (v: number) => upper + ((lower - upper) * (v - 7)) / 10;

  // The strokes are about 20 units apart. Locate the isolated bottom one
  // first to constrain the search near the shadow of the bezel.
  function bar(start: number, end: number) {
    let mass = 0,
      sum = 0;
    for (let v = start; v <= end; v += 0.5) {
      const u = center(v);
      const weight = Math.max(0, threshold - barLevel(sample, u, v));
      mass += weight;
      sum += v * weight;
    }
    return sum / mass;
  }
  const bottom = bar(19, 26);
  if (!Number.isFinite(bottom))
    return { reason: "Führende Null nicht erkennbar" };
  const top = bar(Math.max(1, bottom - 22), bottom - 18);
  if (!Number.isFinite(top)) return { reason: "Führende Null nicht erkennbar" };
  return {
    center,
    halfWidth,
    top,
    bottom,
    threshold,
    contrast: background - ink,
  };
}

function barLevel(sample: Pixel, u: number, v: number) {
  return (sample(u - 1, v) + sample(u, v) + sample(u + 1, v)) / 3;
}

function decodeDigits(sample: Pixel): Reading {
  const zero = calibrateZero(sample);
  if (zero.reason !== undefined) return { reason: zero.reason };
  const { top, bottom, center, halfWidth, threshold, contrast } = zero;
  // Reject the M, MD, k, P and S markers, even when the digits look plausible.
  let marks = 0;
  for (let u = 4; u <= 16; u++)
    for (let v = 5; v <= 23; v++)
      if (sample(u, v) < threshold || sample(102 - u, v) < threshold) marks++;
  if (marks > 12) return { reason: `Seitensymbole erkannt (${marks})` };

  const mid = (top + bottom) / 2;
  const upperY = (top + mid) / 2,
    lowerY = (bottom + mid) / 2;
  const vertical = (x: number, y: number) => {
    let hits = 0;
    for (let j = -2; j <= 2; j++)
      if (
        Math.min(
          sample(x - 1.6, y + j),
          sample(x, y + j),
          sample(x + 1.6, y + j),
        ) < threshold
      )
        hits++;
    return hits >= 3;
  };
  // A real top segment is darker than the gaps beside it. The bezel shadow
  // crosses both gaps, so it must not turn a 4 into an invalid pattern.
  function topBar(offset: number) {
    for (let v = top; v <= top + 1.5; v += 0.5) {
      const u = center(v) + offset;
      const level = barLevel(sample, u, v);
      const gap = (sample(u - 6.5, v) + sample(u + 6.5, v)) / 2;
      if (level < threshold && gap - level > contrast * 0.18) return true;
    }
    return false;
  }
  let value = 0;
  for (let i = 0; i < 5; i++) {
    // Pitch is fixed relative to LCD width, independent of stroke thickness.
    const offset = 13.35 * i;
    const x = (v: number) => center(v) + offset;
    const horizontal = (v: number) => {
      let hits = 0;
      for (let j = -1; j <= 1; j++) if (sample(x(v) + j, v) < threshold) hits++;
      return hits >= 2;
    };
    const pattern = [
      topBar(offset),
      vertical(x(upperY) - halfWidth, upperY),
      vertical(x(upperY) + halfWidth, upperY),
      horizontal(mid),
      vertical(x(lowerY) - halfWidth, lowerY),
      vertical(x(lowerY) + halfWidth, lowerY),
      horizontal(bottom),
    ]
      .map(Number)
      .join("");
    const digit = segments.indexOf(pattern);
    if (i === 0 && digit !== 0)
      return { reason: "Führende Null nicht bestätigt" };
    if (digit < 0) return { reason: `Ziffer ${i + 1} unklar · ${pattern}` };
    value = value * 10 + digit;
  }
  return { value };
}
