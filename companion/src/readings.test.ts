import { afterEach, expect, it, vi } from "vitest";
import {
  canPair,
  day,
  loadJournal,
  nextRound,
  parseReading,
  persist,
  roomFor,
  submitReading,
} from "./readings";
afterEach(() => {
  vi.unstubAllGlobals();
});
it("keeps progress through reloads and offers only previous readings in the next round", () => {
  const values = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => values.get(key),
    setItem: (key: string, value: string) => values.set(key, value),
  });
  const journal = loadJournal();
  expect(journal.camera).toBe(true);
  journal.done.Bad = "0";
  journal.last.Küche = "16,5";
  journal.camera = false;
  journal.codes.Bad = "0123456789";
  expect(persist(journal)).toBe(true);
  expect(loadJournal()).toEqual(journal);
  expect(nextRound(journal)).toMatchObject({
    done: {},
    last: { Bad: "0", Küche: "16,5" },
    camera: false,
    codes: journal.codes,
  });
  persist({ ...journal, date: "2000-01-01" });
  expect(loadJournal()).toEqual(nextRound(journal));
});

it("discards the legacy sender without losing progress", () => {
  vi.stubGlobal("localStorage", {
    getItem: () =>
      JSON.stringify({ date: day(), sender: "Alex", done: { Bad: "0" } }),
  });
  expect(loadJournal()).not.toHaveProperty("sender");
  expect(loadJournal().done.Bad).toBe("0");
});

it("rolls over at German midnight including summer time", () => {
  expect(day(new Date("2026-06-02T21:59:59Z"))).toBe("2026-06-02");
  expect(day(new Date("2026-06-02T22:00:00Z"))).toBe("2026-06-03");
});

it("protects verified meters from local barcode overrides", () => {
  const code = "0123456789";
  expect(roomFor({}, code)).toBeUndefined();
  expect(roomFor({ Bad: "0304961618" }, "0304961618")).toBe(
    "Room of Requirements",
  );
  expect(roomFor({}, "0304961571")).toBe("Schlafzimmer");
  expect(roomFor({}, "0304961588")).toBe("Bad");
  expect(canPair({}, code, "Bad")).toBe(false);
  expect(canPair({}, code, "Küche")).toBe(false);
  expect(canPair({}, "0304949685", "Bad")).toBe(false);
  expect(canPair({ Bad: code }, code, "Schlafzimmer")).toBe(false);
  expect(roomFor({ Bad: code }, code)).toBe("Bad");
});

it("accepts raw readings including zero and German decimal input", () => {
  expect(parseReading("0")).toBe("0");
  expect(parseReading(" 0024,5 ")).toBe("0024.5");
});
it.each(["", "-2", "1e2", "1,2.3", "abc", "Infinity"])(
  "rejects invalid input %s",
  (text) => {
    expect(parseReading(text)).toBeUndefined();
  },
);
it("sends machine identifiers, numeric values and an explicit year-end flag", async () => {
  const request = vi
    .fn()
    .mockResolvedValue(new Response(null, { status: 204 }));
  vi.stubGlobal("fetch", request);
  await submitReading("Küche", "0", true);
  expect(request).toHaveBeenCalledWith(
    "/api/observations",
    expect.objectContaining({
      method: "POST",
      body: JSON.stringify({
        type: "heating",
        name: "kitchen",
        value: 0,
        context: { year_end: true },
      }),
    }),
  );
});
it.each([200, 400, 403, 500])(
  "does not count a login page or HTTP error as saved (%i)",
  async (status) => {
    vi.stubGlobal("fetch", async () => new Response(null, { status }));
    await expect(submitReading("Bad", "123", false)).rejects.toThrow();
  },
);
