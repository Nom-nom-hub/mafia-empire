// Captures real game frames from the running Mafia Empire front end.
//
// The front end is served by `vite` from a worktree of the chosen build and
// talks to the real me-simctl engine through the dev bridge (out/dev-world).
// For each clip this script copies a prepared save state into out/dev-world,
// opens the route at 1920x1080, performs real clicks/typing/scrolling, and
// saves JPEG frames at CFG.fps while the interaction runs.
//
// Usage: node capture.mjs [clip ...]     (no names = all clips)
// Env:   PROMO_GAME_URL   default http://127.0.0.1:1420
//        PROMO_SHOOT_ROOT directory of the served worktree (for out/dev-world)
//        PROMO_STATES     directory with prepared save states
//        PROMO_CAPTURE    output directory for clips
//        PROMO_FPS        capture frame rate (default 12)

import { chromium } from "playwright";
import { cpSync, rmSync, mkdirSync, existsSync, writeFileSync, readdirSync } from "node:fs";
import { spawnSync } from "node:child_process";
import path from "node:path";

const URL = process.env.PROMO_GAME_URL ?? "http://127.0.0.1:1420";
const SHOOT = process.env.PROMO_SHOOT_ROOT ?? "/tmp/shoot-pr6";
const STATES = process.env.PROMO_STATES ?? "/tmp/promo-tools/states";
const OUT = process.env.PROMO_CAPTURE ?? "/tmp/promo-tools/capture";
const FPS = Number(process.env.PROMO_FPS ?? 12);
const WIDTH = 1920;
const HEIGHT = 1080;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function setState(state) {
  const target = path.join(SHOOT, "out", "dev-world");
  rmSync(target, { recursive: true, force: true });
  mkdirSync(target, { recursive: true });
  const src = path.join(STATES, state);
  if (existsSync(src)) {
    cpSync(src, target, { recursive: true });
  }
}

/** Small helper bound to one page that fires actions on a timeline. */
function timeline() {
  const events = [];
  return {
    at(t, fn) {
      events.push({ t, fn, done: false });
    },
    async run(elapsed) {
      for (const e of events) {
        if (!e.done && elapsed >= e.t) {
          e.done = true;
          try {
            await e.fn();
          } catch (err) {
            console.error("  action error:", String(err).slice(0, 240));
          }
        }
      }
    },
  };
}

async function wheel(page, dy, steps = 6, pause = 60) {
  await page.mouse.move(WIDTH / 2, HEIGHT / 2);
  for (let i = 0; i < steps; i += 1) {
    await page.mouse.wheel(0, dy / steps);
    await sleep(pause);
  }
}

async function scrollColumn(page, selector, dy, steps = 8, pause = 70) {
  const box = await page.locator(selector).first().boundingBox();
  if (!box) return;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  for (let i = 0; i < steps; i += 1) {
    await page.mouse.wheel(0, dy / steps);
    await sleep(pause);
  }
}

const CLIPS = {
  // 1. Create your boss: type names, pick the face, found the empire.
  create: {
    state: "empty",
    hash: "/",
    seconds: 10,
    async script(page, tl) {
      await sleep(900);
      tl.at(0.6, () => page.getByPlaceholder("e.g. Alex").click());
      tl.at(0.9, async () => {
        await page.keyboard.type("Teck", { delay: 110 });
      });
      tl.at(1.8, () => page.getByPlaceholder("e.g. Vito Moretti").click());
      tl.at(2.1, async () => {
        await page.keyboard.type("Vito Moretti", { delay: 85 });
      });
      tl.at(3.6, () => page.locator('[aria-label="Portrait"] button').first().click());
      tl.at(4.4, () => page.locator('[aria-label="Background"] button').nth(2).click());
      tl.at(5.2, () => page.locator('[aria-label="Portrait"] button').first().click());
      tl.at(6.2, async () => {
        await page.getByRole("button", { name: "Found my empire" }).scrollIntoViewIfNeeded();
      });
      tl.at(6.8, () => page.getByRole("button", { name: "Found my empire" }).click());
    },
  },

  // 2. Fresh dashboard: Next moves runs a real job and the notice answers.
  nextmove: {
    state: "fresh",
    hash: "/",
    seconds: 9,
    async script(page, tl) {
      tl.at(1.0, async () => {
        const card = page.locator('section[aria-label="Next moves"] article').first();
        await card.hover();
      });
      tl.at(2.2, async () => {
        await page.locator('section[aria-label="Next moves"] button.btn-primary').first().click();
      });
      tl.at(5.5, () => scrollColumn(page, "main", 300, 10, 80));
    },
  },

  // 3. City dashboard scroll: city control bar, campaign, milestones, map band.
  dashboard: {
    state: "city",
    hash: "/",
    seconds: 9,
    async script(page, tl) {
      await sleep(700);
      tl.at(0.8, () => scrollColumn(page, "main", 620, 16, 90));
      tl.at(5.6, () => scrollColumn(page, "main", -160, 6, 90));
    },
  },

  // 4. Start a Job: the 41-crime board, run a job, see the outcome and log.
  crimes: {
    state: "city",
    hash: "/crimes",
    seconds: 10,
    async script(page, tl) {
      await sleep(700);
      tl.at(0.8, () => scrollColumn(page, 'main[aria-label="Start a Job"]', 330, 10, 90));
      tl.at(3.0, async () => {
        const card = page.locator('section[aria-label^="Job: "]').filter({ hasText: "Wallet Dip" }).first();
        await card.getByRole("button", { name: "Start job" }).click();
      });
      tl.at(4.8, async () => {
        await page.locator('main[aria-label="Start a Job"]').evaluate((el) => el.scrollTo({ top: 0, behavior: "smooth" }));
      });
    },
  },

  // 5. Businesses earning: collect a real day of income through the ledger.
  businesses: {
    state: "collect",
    hash: "/businesses",
    seconds: 10,
    async script(page, tl) {
      await sleep(700);
      tl.at(1.2, async () => {
        const card = page.locator('section[aria-label="Business: Corner Bar"]').first();
        await card.scrollIntoViewIfNeeded();
      });
      tl.at(2.2, async () => {
        const card = page.locator('section[aria-label="Business: Corner Bar"]').first();
        await card.locator("button.btn-gold").first().click();
      });
      tl.at(5.2, () => scrollColumn(page, 'main[aria-label="Manage Business"]', 420, 12, 90));
      tl.at(7.2, () => scrollColumn(page, 'main[aria-label="Manage Business"]', 420, 12, 90));
    },
  },

  // 6. City map: claim a district, confirm, and the tile flips to your crew.
  map: {
    state: "claim",
    hash: "/territory",
    seconds: 11,
    async script(page, tl) {
      await sleep(700);
      tl.at(1.0, () => scrollColumn(page, "main", 330, 10, 90));
      tl.at(2.6, async () => {
        const tile = page.locator('[aria-label="District tile: Maple Heights"]').first();
        await tile.scrollIntoViewIfNeeded();
        await tile.getByRole("button", { name: /^Claim · / }).click();
      });
      tl.at(4.6, async () => {
        await page.getByRole("button", { name: /^Confirm claim/ }).click();
      });
      tl.at(7.2, () => scrollColumn(page, "main", 230, 8, 90));
    },
  },

  // 7. Wars: the war room after a district was taken from Crimson Court.
  wars: {
    state: "war",
    hash: "/wars",
    seconds: 9,
    async script(page, tl) {
      await sleep(700);
      tl.at(1.0, () => scrollColumn(page, "main", 290, 10, 90));
      tl.at(5.0, () => scrollColumn(page, "main", 180, 6, 90));
    },
  },

  // 8. Taken district: Old Town Row now under crew control.
  district: {
    state: "war",
    hash: "/territory/old_town_row",
    seconds: 9,
    async script(page, tl) {
      await sleep(700);
      tl.at(1.0, () => scrollColumn(page, "main", 240, 8, 90));
      tl.at(4.0, () => scrollColumn(page, "main", 420, 12, 90));
    },
  },

  // 9. Police: a live raid squad investigation in Lantern Quarter.
  police_squad: {
    state: "police_squad",
    hash: "/police",
    seconds: 8,
    async script(page, tl) {
      await sleep(700);
      tl.at(2.6, () => scrollColumn(page, "main", 220, 8, 90));
    },
  },

  // 10. Police after the raid: the raid entry in the police log.
  police_raid: {
    state: "police_raid",
    hash: "/police",
    seconds: 9,
    async script(page, tl) {
      await sleep(700);
      tl.at(1.2, () => scrollColumn(page, "main", 330, 12, 90));
    },
  },

  // 11. Respect, Loyalty and Campaign Tracks dialogs from the resource strip.
  dialogs: {
    state: "lategame",
    hash: "/",
    seconds: 14,
    async script(page, tl) {
      await sleep(700);
      tl.at(0.8, () => page.locator('button[aria-label="Respect actions"]').click());
      tl.at(4.0, () => page.locator('button[aria-label="Close How to earn respect"]').click());
      tl.at(4.6, () => page.locator('button[aria-label="Loyalty actions"]').click());
      tl.at(7.6, () => page.locator('button[aria-label="Close Crew loyalty"]').click());
      tl.at(8.2, () => page.locator('button[aria-label="Empire Tokens actions"]').click());
      tl.at(3.0, () => {});
      tl.at(0.0, () => {
        // Extra timeline entries for the scroll inside the tracks dialog.
        tl.at(10.8, async () => {
          const dlg = page.locator('[role="dialog"][aria-label="Campaign Tracks"]');
          const box = await dlg.boundingBox();
          if (box) {
            await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
            for (let i = 0; i < 10; i += 1) {
              await page.mouse.wheel(0, 34);
              await sleep(80);
            }
          }
        });
      });
    },
  },

  // 12. Boss of the City card, then the run goes on.
  boss: {
    state: "boss",
    hash: "/",
    seconds: 11,
    async script(page, tl) {
      await sleep(900);
      tl.at(5.2, () => page.getByRole("button", { name: /Continue building/ }).click());
      tl.at(7.6, () => scrollColumn(page, "main", 330, 12, 90));
    },
  },

  // 13. Late game dashboard: milestones done, federal task force open.
  lategame: {
    state: "lategame",
    hash: "/",
    seconds: 9,
    async script(page, tl) {
      await sleep(700);
      tl.at(1.0, () => scrollColumn(page, "main", 560, 16, 90));
      tl.at(5.4, () => scrollColumn(page, "main", 330, 10, 90));
    },
  },

  // 14. Crew screen with the hired helpers.
  crew: {
    state: "lategame",
    hash: "/crew",
    seconds: 8,
    async script(page, tl) {
      await sleep(700);
      tl.at(1.2, () => scrollColumn(page, "main", 260, 8, 90));
    },
  },
};

// Full-frame stills for the screenshot set (PNG, 1920x1080).
const STILLS = {
  "01-dashboard": { state: "lategame", hash: "/", wait: 2000 },
  "02-crimes": { state: "city", hash: "/crimes", wait: 1800 },
  "03-businesses": { state: "collect", hash: "/businesses", wait: 2200, scrollMain: 250 },
  "04-territory": { state: "empire", hash: "/territory", wait: 1800 },
  "05-boss-of-the-city": { state: "boss", hash: "/", wait: 2000 },
  "extra-wars": { state: "war", hash: "/wars", wait: 1800 },
  "extra-police": { state: "police_squad", hash: "/police", wait: 2000 },
  "extra-crew": { state: "lategame", hash: "/crew", wait: 2000 },
};

async function main() {
  const args = process.argv.slice(2);
  const doStill = args.includes("--stills");
  const names = args.filter((a) => !a.startsWith("--"));
  mkdirSync(OUT, { recursive: true });

  const browser = await chromium.launch({
    headless: true,
    args: ["--no-sandbox", "--disable-dev-shm-usage", "--force-color-profile=srgb", "--hide-scrollbars"],
  });

  if (doStill) {
    const stillDir = path.join(OUT, "stills");
    mkdirSync(stillDir, { recursive: true });
    const ctx = await browser.newContext({ viewport: { width: WIDTH, height: HEIGHT }, deviceScaleFactor: 1 });
    const page = await ctx.newPage();
    const errors = [];
    page.on("console", (m) => {
      if (m.type() === "error") errors.push(m.text().slice(0, 200));
    });
    for (const [name, spec] of Object.entries(STILLS)) {
      if (names.length && !names.includes(name)) continue;
      await setState(spec.state);
      await page.goto(`${URL}/#${spec.hash}`, { waitUntil: "networkidle" });
      await page.waitForTimeout(spec.wait);
      if (spec.scrollMain) {
        await scrollColumn(page, "main", spec.scrollMain, 6, 60);
        await page.waitForTimeout(500);
      }
      await page.screenshot({ path: path.join(stillDir, `${name}.png`) });
      console.log("still", name, errors.length ? `console errors: ${errors.join(" | ")}` : "ok");
      errors.length = 0;
    }
    await browser.close();
    return;
  }

  const clipNames = names.length ? names : Object.keys(CLIPS);
  for (const name of clipNames) {
    const clip = CLIPS[name];
    if (!clip) {
      console.error("unknown clip", name);
      continue;
    }
    const dir = path.join(OUT, "clips", name);
    rmSync(dir, { recursive: true, force: true });
    mkdirSync(dir, { recursive: true });
    await setState(clip.state);
    const videoDir = path.join(OUT, "_video");
    mkdirSync(videoDir, { recursive: true });
    const ctx = await browser.newContext({
      viewport: { width: WIDTH, height: HEIGHT },
      deviceScaleFactor: 1,
      recordVideo: { dir: videoDir, size: { width: WIDTH, height: HEIGHT } },
    });
    const page = await ctx.newPage();
    page.setDefaultTimeout(6000);
    const errors = [];
    page.on("console", (m) => {
      if (m.type() === "error") errors.push(m.text().slice(0, 200));
    });
    const video = page.video();
    await page.goto(`${URL}/#${clip.hash}`, { waitUntil: "networkidle" });
    await page.waitForTimeout(clip.preload ?? 900);
    const tl = timeline();
    await clip.script(page, tl);
    const start = Date.now();
    const total = clip.seconds * 1000;
    while (Date.now() - start < total) {
      await tl.run(Date.now() - start);
      await sleep(40);
    }
    await sleep(250);
    const webm = path.join(dir, "clip.webm");
    await ctx.close();
    await video.saveAs(webm);
    // Extract frames at EXTRACT_FPS so the edit has steady, dense footage.
    const extract = Number(process.env.PROMO_EXTRACT_FPS ?? 15);
    const framesOut = path.join(dir, "f%04d.jpg");
    const ff = spawnSync(
      process.env.PROMO_FFMPEG ?? "ffmpeg",
      ["-y", "-loglevel", "error", "-i", webm, "-vf", `fps=${extract},scale=${WIDTH}:${HEIGHT}`, "-q:v", "2", framesOut],
      { encoding: "utf8" },
    );
    if (ff.status !== 0) console.error("  ffmpeg extract failed:", ff.stderr?.slice(0, 300));
    const frames = readdirSync(dir).filter((f) => f.endsWith(".jpg")).length;
    writeFileSync(
      path.join(dir, "clip.json"),
      JSON.stringify({ name, state: clip.state, hash: clip.hash, fps: extract, frames, seconds: frames / extract }, null, 2),
    );
    console.log("clip", name, "video seconds", clip.seconds, "frames", frames, errors.length ? `console errors: ${errors.join(" | ")}` : "ok");
    await rmSync(webm, { force: true });
  }
  await browser.close();
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
