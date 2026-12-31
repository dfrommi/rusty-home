import { expect, it } from "vitest";
import { groups, report, temperature } from "./inspections";

it("takes signed decimal temperatures, not incomplete or missing decimal separators", () => {
  expect(temperature("-1,5")).toBe("-1,5");
  expect(temperature("0")).toBe("0");
  for (const bad of ["", "-", "16,", "16,4,0", "164"])
    expect(temperature(bad)).toBeUndefined();
});

it("keeps the original position and time when the corner is skipped", () => {
  const bedroom = groups[0];
  const text = report(
    bedroom.room,
    bedroom.plans[0],
    [undefined, { value: "17,8", time: new Date("2026-12-29T10:21:18Z") }],
    ["Zeitpunkt: Vor dem Lauf"],
  );
  expect(text).toBe(
    "IR · Schlafzimmer · Außenwand\nZeitpunkt: Vor dem Lauf\n2026-12-29T10:21:18.000Z · Vergleichsstelle: 17,8 °C",
  );
});
