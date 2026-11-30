// Run Option A in Playwright's Chromium and print the results JSON.
// usage: node measure.mjs [aspect=9x16] [seconds=60] [seeks=100]   (needs `npm run preview` on :4173)
import { createRequire } from "node:module";
const { chromium } = createRequire(import.meta.url)("playwright"); // global install: set NODE_PATH=$(npm root -g)
const [aspect = "9x16", seconds = "60", seeks = "100", codec = "vp9", render = "1"] = process.argv.slice(2);
const headed = process.env.HEADED === "1"; // HEADED=1: real browser window (run under a display, e.g. xvfb-run)
const browser = await chromium.launch({ headless: !headed, args: ["--autoplay-policy=no-user-gesture-required", "--enable-unsafe-webgpu", ...(headed ? ["--window-size=1280,900", "--ignore-gpu-blocklist"] : [])] });
const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
page.on("pageerror", (e) => console.error("pageerror:", e.message));
await page.goto(`http://localhost:4173/?aspect=${aspect}&codec=${codec}&seconds=${seconds}&seeks=${seeks}&render=${render}`);
await page.waitForFunction(() => window.__results, null, { timeout: (Number(seconds) + 240) * 1000, polling: 1000 });
if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
console.log(JSON.stringify(await page.evaluate(() => window.__results)));
await browser.close();
