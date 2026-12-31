import { expect, it } from "vitest";
import { consensus, identify } from "./scanner";
const first = { barcode: "0304961595", value: 0 };
it("identifies an unlit meter only from two recent real decodes of the same barcode", () => {
  const read = identify();
  const dark = { barcode: first.barcode };
  expect(read(dark, 0)).toBeUndefined();
  expect(read({ ...dark, tracked: true }, 100)).toBeUndefined();
  expect(read(dark, 1300)).toBeUndefined();
  expect(read({ barcode: "0304961601" }, 1400)).toBeUndefined();
  expect(read(dark, 1500)).toBeUndefined();
  expect(read(undefined, 1600)).toBeUndefined();
  expect(read(dark, 1700)).toBe(first.barcode);
});

it("accepts zero after three matching observations despite a missed frame", () => {
  const confirm = consensus();
  expect(confirm(first, 0)).toBeUndefined();
  expect(confirm(undefined, 400)).toBeUndefined();
  expect(confirm(first, 1200)).toBeUndefined();
  expect(confirm(first, 2000)).toEqual(first);
});
it("expires evidence after one display interval", () => {
  const confirm = consensus();
  confirm(first, 0);
  confirm(first, 200);
  expect(confirm(first, 2001)).toBeUndefined();
});
it.each([{ barcode: "0304961601" }, { ...first, value: 421 }])(
  "does not combine matches across %o",
  (other) => {
    const confirm = consensus();
    confirm(first, 0);
    confirm(first, 200);
    confirm(other, 400);
    expect(confirm(first, 600)).toBeUndefined();
  },
);
it("requires the meter ID and candidate value together in at least one frame", () => {
  const confirm = consensus();
  const tracked = { ...first, tracked: true };
  confirm(tracked, 0);
  confirm(tracked, 200);
  expect(confirm(tracked, 400)).toBeUndefined();
  expect(confirm(first, 600)).toEqual(first);
});
it("does not carry verification over to a different value", () => {
  const confirm = consensus();
  confirm(first, 0);
  const other = { ...first, tracked: true, value: 1 };
  confirm(other, 200);
  confirm(other, 400);
  expect(confirm(other, 600)).toBeUndefined();
});
