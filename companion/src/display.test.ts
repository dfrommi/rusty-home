import { expect, it } from "vitest";
import { readDisplay } from "./display";

// Draw an LCD independently of the detector. The bezel casts a narrow shadow
// across the top of every cell, including the unlit top segment of the 4.
const strokes: Record<string, string> = {
  " ": "",
  "0": "abcdef",
  "1": "bc",
  "2": "abdeg",
  "3": "abcdg",
  "4": "bcfg",
  "5": "acdfg",
  "6": "acdefg",
  "7": "abcf",
  "8": "abcdefg",
  "9": "abcdfg",
};
function panel(
  text: string,
  {
    shift = 0,
    marker = false,
    background = 135,
    openTop = false,
    stroke = 1.25,
  } = {},
) {
  return readDisplay(
    (x, y) => {
      const u = (x - 100) / 2,
        v = (y - 100) / 2;
      if (openTop && v >= 0 && v <= 2) return 25;
      if (u < 0 || u >= 100 || v < 0 || v > 32) return 230;
      if (v <= 2) return 25;
      if (marker && u >= 6 && u <= 13 && v >= 5 && v <= 12) return 10;
      const row = v - 3.5 - shift;
      const col = u - 26 + row / 10;
      const index = Math.round(col / 13.3);
      const bars = strokes[text[index]] ?? "";
      const dx = col - index * 13.3;
      if (Math.abs(dx) < 3.5) {
        if (Math.abs(row) <= 1.25 && bars.includes("a")) return 10;
        if (Math.abs(row - 10) <= 1.25 && bars.includes("g")) return 10;
        if (Math.abs(row - 20) <= 1.25 && bars.includes("d")) return 10;
      }
      if (Math.abs(Math.abs(dx) - 3.5) <= stroke) {
        if (row > 0 && row < 9 && bars.includes(dx < 0 ? "f" : "b")) return 10;
        if (row > 11 && row < 20 && bars.includes(dx < 0 ? "e" : "c"))
          return 10;
      }
      return background;
    },
    200,
    675,
    250,
  );
}
it.each([0, 1, 2])(
  "reads 00437 with a bezel shadow and vertical shift %i",
  (shift) => {
    expect(panel("00437", { shift }).value).toBe(437);
  },
);
it.each(["00000", "01234", "05678", "09999", "00888"])("reads %s", (text) => {
  expect(panel(text).value).toBe(Number(text));
});
it.each([" 0437", "80437", "60437", "90437", "10437"])(
  "rejects an invalid reference in %s",
  (text) => {
    expect(panel(text).value).toBeUndefined();
  },
);
it("rejects the marked previous reading even with a valid zero", () => {
  expect(panel("00421", { marker: true }).value).toBeUndefined();
});
it.each([0.75, 1.25])(
  "finds a bright LCD with faint sides (stroke %i)",
  (stroke) => {
    expect(panel("00437", { background: 220, stroke }).value).toBe(437);
  },
);
it("does not infer a display from an unbounded line", () => {
  expect(
    panel("00437", { background: 220, openTop: true }).value,
  ).toBeUndefined();
});
it.each([25, 48])(
  "rejects an underexposed or low-contrast zero (background %i)",
  (background) => {
    expect(panel("00437", { background }).value).toBeUndefined();
  },
);
