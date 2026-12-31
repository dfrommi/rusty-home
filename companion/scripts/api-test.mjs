// Started by the Rust companion_browser test with an isolated observation service.
import assert from "node:assert/strict";
import { chromium } from "playwright-core";
import { preview } from "vite";

const port = Number(process.argv[2]);
assert(Number.isInteger(port) && port > 0 && port <= 65535);
const server = await preview({
  preview: {
    host: "127.0.0.1",
    proxy: { "/api": `http://127.0.0.1:${port}` },
  },
});
const browser = await chromium.launch({ channel: "chrome" });
try {
  async function phone(name) {
    const page = await browser.newPage({
      extraHTTPHeaders: {
        "cf-access-authenticated-user-email": `${name.toLowerCase()}@example.org`,
      },
      viewport: { width: 375, height: 650 },
    });
    page.setDefaultTimeout(5000);
    await page.addInitScript(() => {
      navigator.mediaDevices.getUserMedia = async () => {
        throw new Error("Denied");
      };
    });
    await page.goto(server.resolvedUrls.local[0]);
    const button = (name) => page.getByRole("button", { name, exact: true });
    const tap = (name) => button(name).click();
    await page.locator("header").getByText(name).waitFor();
    const enter = async (value) => {
      for (const digit of value) await tap(digit);
    };
    return { page, button, tap, enter };
  }
  const { page, button, tap, enter } = await phone("Dennis");
  await tap("Küche");
  await enter("24,5");
  await tap("Speichern & weiter");
  await page.getByRole("heading", { name: "Wohnzimmer (groß)" }).waitFor();
  await page.reload();
  await page.locator("header").getByText("Dennis").waitFor();
  await button("Runde fortsetzen").waitFor();
  await tap("Schlafzimmer");
  await page.getByText(/Wert mit M/).waitFor();
  await enter("111");

  const other = await phone("Sabine");
  await other.tap("Küche");
  await other.button("Letzter Wert: 24,5").waitFor();
  await other.tap("Runde");
  await other.tap("Schlafzimmer");
  await other.enter("110");
  await other.tap("Jahresabschluss speichern");
  await other.page.getByText("Zählerstand (nach FC)").waitFor();
  await other.page.close();

  await tap("Jahresabschluss speichern");
  await page.getByText(/Zählerstatus geändert/).waitFor();
  assert.equal(await page.locator("output").innerText(), "111");
  assert(await button("Jahresabschluss speichern").isDisabled());
  await tap("Runde");
  await tap("Schlafzimmer");
  await page.getByText("Zählerstand (nach FC)").waitFor();
  assert.equal(await button("Letzter Wert: 110").count(), 0);
  await enter("0");
  await tap("Speichern & weiter");
  await page.getByRole("heading", { name: "Wohnzimmer (groß)" }).waitFor();
  const status = await page.request.get(
    new URL("/api/observations/heating", page.url()).href,
  );
  const bedroom = (await status.json()).find((row) => row.name === "bedroom");
  assert.equal(bedroom.last_value, 0);
  assert.equal(bedroom.year_end_required, false);
} finally {
  await browser.close();
  await server.close();
}
