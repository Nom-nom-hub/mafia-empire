// Renders static art from the promo HTML pages.
//
//   node cover.mjs cover <itch-cover.html> <out-2x.png>   itch.io cover at 1260x1000 (2x)
//   node cover.mjs poster <film.html> <t> <out.png>       one film frame as PNG (poster)
//
// Env: PROMO_CLIPS (clips dir for film.html)
import { chromium } from "playwright";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [mode, html, ...rest] = process.argv.slice(2);
const CLIPS = process.env.PROMO_CLIPS ?? "/tmp/promo-tools/capture/clips";
const browser = await chromium.launch({
  headless: true,
  args: ["--no-sandbox", "--disable-dev-shm-usage", "--force-color-profile=srgb", "--hide-scrollbars", "--allow-file-access-from-files"],
});
if (mode === "cover") {
  const out = rest[0];
  const ctx = await browser.newContext({ viewport: { width: 1260, height: 1000 }, deviceScaleFactor: 1 });
  const page = await ctx.newPage();
  await page.goto(pathToFileURL(html).href, { waitUntil: "load" });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(400);
  await page.screenshot({ path: out, type: "png" });
  console.log("cover", out);
} else if (mode === "poster") {
  const t = Number(rest[0]);
  const out = rest[1];
  const ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1 });
  const page = await ctx.newPage();
  await page.goto(`${pathToFileURL(html).href}?clips=${encodeURIComponent(CLIPS)}`, { waitUntil: "load" });
  await page.evaluate(() => window.__ready);
  await page.evaluate((tt) => window.renderFrame(tt), t);
  await page.screenshot({ path: out, type: "png" });
  console.log("poster", t, out);
}
await browser.close();
