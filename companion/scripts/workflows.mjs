// Exercise the production bundle at phone sizes. Intercept every API call locally.
import assert from "node:assert/strict";
import { chromium } from "playwright-core";
import { preview } from "vite";

const browser = await chromium.launch({ channel: "chrome" });
const server = await preview({ preview: { host: "127.0.0.1" } });
try {
  const page = await browser.newPage({
    viewport: { width: 375, height: 550 },
    isMobile: true,
    hasTouch: true,
    locale: "de-DE",
  });
  page.setDefaultTimeout(4000);
  const requests = [],
    errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  let status = 400;
  let closing = false;
  let offline = false;
  let allowed = false;
  await page.route("**/api/**", (route) => {
    const request = route.request();
    if (offline) return route.abort();
    if (new URL(request.url()).pathname === "/api/observations/user") {
      return route.fulfill(
        allowed ? { json: { name: "Dennis" } } : { status: 403 },
      );
    }
    if (request.method() === "GET") {
      assert.equal(
        new URL(request.url()).pathname,
        "/api/observations/heating",
      );
      return route.fulfill({
        json: [
          "living_room_big",
          "living_room_small",
          "room_of_requirements",
          "kitchen",
          "bedroom",
          "bathroom",
        ].map((name) => ({
          name,
          last_timestamp: null,
          last_value: null,
          year_end_required: closing && name === "kitchen",
          year_end_year: new Date().getFullYear() - 1,
        })),
      });
    }
    requests.push([
      request.method(),
      new URL(request.url()).pathname,
      request.postDataJSON(),
    ]);
    return route.fulfill({ status });
  });
  await page.addInitScript(() => {
    navigator.mediaDevices.getUserMedia = async () => {
      throw new Error("Denied");
    };
  });
  const button = (name) => page.getByRole("button", { name, exact: true });
  const tap = (name) => button(name).tap();
  async function type(value) {
    for (const digit of value) await tap(digit);
  }
  await page.goto(server.resolvedUrls.local[0]);
  await page.getByRole("alert").waitFor();
  assert(await button("Runde starten").isDisabled());
  allowed = true;
  await tap("Erneut versuchen");
  await page.locator("header").getByText("Dennis").waitFor();
  await tap("Küche");
  await page.getByText(/Kein Kamerazugriff/).waitFor();
  await type("0");
  await tap("Speichern & weiter");
  await page.getByRole("alert").waitFor();
  assert.equal(await page.locator("output").innerText(), "0");
  assert.deepEqual(requests[0], [
    "POST",
    "/api/observations",
    {
      type: "heating",
      name: "kitchen",
      value: 0,
      context: { year_end: false },
    },
  ]);
  status = 204;
  await tap("Speichern & weiter");
  await page.getByRole("heading", { name: "Wohnzimmer (groß)" }).waitFor();
  await tap("Kamera");
  await page.reload();
  await tap("Runde fortsetzen");
  assert.equal(await page.locator("video").count(), 0);
  for (const reading of ["24,5", "113", "2", "25", "4"]) {
    await type(reading);
    await tap(reading === "4" ? "Runde abschließen" : "Speichern & weiter");
    await page.waitForFunction(
      () =>
        !document.querySelector("output") ||
        document.querySelector("output").innerText === "–",
    );
  }
  await page.getByText("Alles abgelesen").waitFor();
  assert.equal(requests.length, 7);
  assert.equal(new Set(requests.slice(1).map((r) => r[2].name)).size, 6);
  assert.equal(requests[2][2].value, 24.5);

  closing = true;
  await page.evaluate(() => localStorage.clear());
  await page.reload();
  await page.locator("header").getByText("Dennis").waitFor();
  await tap("Küche");
  await page.getByText(/Wert mit M/).waitFor();
  await type("123");
  await tap("Jahresabschluss speichern");
  await page.getByText("Zählerstand (nach FC)").waitFor();
  assert.equal(requests[7][2].context.year_end, true);
  await type("1");
  await tap("Speichern & weiter");
  await page.getByRole("heading", { name: "Wohnzimmer (groß)" }).waitFor();
  assert.equal(requests[8][2].name, "kitchen");
  assert.equal(requests[8][2].context.year_end, false);
  offline = true;
  await type("42");
  await tap("Speichern & weiter");
  await page.getByText(/Status nicht verfügbar/).waitFor();
  assert.equal(await page.locator("output").innerText(), "42");
  assert(await button("Speichern & weiter").isDisabled());
  assert.deepEqual(errors, []);
  console.log("Round, retry, resume and year-end passed.");
} finally {
  await browser.close();
  await server.close();
}
