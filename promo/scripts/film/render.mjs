// Renders the promo film frame by frame from film.html.
//
// Every frame is a pure function of time, so the render is deterministic and
// can be split into chunks. The driver opens film.html in a headless browser,
// calls window.renderFrame(t) and screenshots the 1920x1080 stage.
//
// Usage:
//   node render.mjs                      render all frames (30 fps, 96 s)
//   node render.mjs --from 0 --to 900    render a frame range (end exclusive)
//   node render.mjs --check 3.2,10,88    render single times to <out>/check/
// Env:
//   PROMO_FILM_HTML  path to film.html
//   PROMO_CLIPS      directory with captured clips (default /tmp/promo-tools/capture/clips)
//   PROMO_FRAMES     output directory (default /tmp/promo-tools/film/frames)
//   PROMO_FPS        film frame rate (default 30)

import { chromium } from "playwright";
import { mkdirSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const args = process.argv.slice(2);
const opt = (name, fallback) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : fallback;
};
const HTML = process.env.PROMO_FILM_HTML ?? "/tmp/shoot-pr6/promo/film/film.html";
const CLIPS = process.env.PROMO_CLIPS ?? "/tmp/promo-tools/capture/clips";
const OUT = process.env.PROMO_FRAMES ?? "/tmp/promo-tools/film/frames";
const FPS = Number(process.env.PROMO_FPS ?? 30);
const WIDTH = 1920;
const HEIGHT = 1080;

const browser = await chromium.launch({
  headless: true,
  args: ["--no-sandbox", "--disable-dev-shm-usage", "--force-color-profile=srgb", "--hide-scrollbars", "--allow-file-access-from-files"],
});
const ctx = await browser.newContext({ viewport: { width: WIDTH, height: HEIGHT }, deviceScaleFactor: 1 });
const page = await ctx.newPage();
page.on("console", (m) => {
  if (m.type() === "error") console.error("page error:", m.text().slice(0, 200));
});
page.on("pageerror", (e) => console.error("page exception:", String(e).slice(0, 300)));
const url = `${pathToFileURL(HTML).href}?clips=${encodeURIComponent(CLIPS)}`;
await page.goto(url, { waitUntil: "load" });
await page.evaluate(() => window.__ready);
const duration = await page.evaluate(() => window.__DURATION);

const check = opt("--check", null);
if (check) {
  const dir = path.join(OUT, "check");
  mkdirSync(dir, { recursive: true });
  for (const t of check.split(",").map(Number)) {
    await page.evaluate((tt) => window.renderFrame(tt), t);
    await page.screenshot({ path: path.join(dir, `t${t.toFixed(2).padStart(6, "0")}.jpg`), type: "jpeg", quality: 92 });
    console.log("check", t);
  }
  await browser.close();
  process.exit(0);
}

const total = Math.round(duration * FPS);
const from = Number(opt("--from", 0));
const to = Math.min(total, Number(opt("--to", total)));
mkdirSync(OUT, { recursive: true });
const started = Date.now();
for (let i = from; i < to; i += 1) {
  const t = i / FPS;
  await page.evaluate((tt) => window.renderFrame(tt), t);
  await page.screenshot({ path: path.join(OUT, `f${String(i).padStart(5, "0")}.jpg`), type: "jpeg", quality: 93 });
  if (i % 60 === 0) {
    const el = (Date.now() - started) / 1000;
    console.log(`frame ${i}/${to} t=${t.toFixed(2)}s elapsed=${el.toFixed(0)}s`);
  }
}
console.log(`done frames ${from}..${to - 1} in ${((Date.now() - started) / 1000).toFixed(0)}s`);
await browser.close();
