/**
 * Uses the site the way a visitor would, in Chrome, on a desktop and on a phone.
 *
 *   bun run smoke                                the build in out/
 *   bun run smoke https://franken-alignment.org  the live site
 *   bun run smoke vote routes                    some of the checks
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium, type Browser, type BrowserContextOptions, type Page } from "playwright-core";
import { chrome, launch } from "./art";
import { requests } from "./requests";
import { serve } from "./serve";

const asked = process.argv.slice(2);
const live = asked[0]?.startsWith("http") ? asked.shift() : undefined;
const server = live ? undefined : serve();
const base = (live ?? `http://localhost:${server!.port}`).replace(/\/$/, "");
const browser = await launch();
const problems: string[] = [];

const PHONE: BrowserContextOptions = { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, deviceScaleFactor: 2 };
const DESKTOP: BrowserContextOptions = { viewport: { width: 1440, height: 900 } };
async function visit(path: string, options = DESKTOP, from: Browser = browser) {
  const page = await (await from.newContext(options)).newPage();
  page.setDefaultTimeout(15_000);
  page.on("pageerror", (e) => problems.push(`${path}: ${e.message}`));
  page.on("console", (m) => m.type() === "error" && !/404|WebGL context/.test(m.text()) && problems.push(`${path}: ${m.text()}`));
  await page.goto(base + path);
  return page;
}
/** Scrolls to a figure, waits until it runs, and gives back what it says. */
async function figure(page: Page, name: string) {
  const root = page.locator(`[data-fig="${name}"]`);
  await root.scrollIntoViewIfNeeded();
  await page.waitForSelector(`[data-fig="${name}"][data-ready]`);
  const says = async (word: string, code?: string) => {
    assert.equal(await root.locator("[data-word]").last().innerText(), word);
    if (code) assert.equal(await root.locator("[data-code]").innerText(), code);
  };
  return { root, says, press: (selector: string) => root.locator(selector).first().click() };
}

const checks: Record<string, () => Promise<void>> = {
  async opening() {
    const page = await visit("/");
    await page.waitForSelector(".hero[data-live]");
    const said = new Set<string>();
    for (const r of requests) {
      await page.locator(`[data-request="${r.id}"]`).click();
      const box = page.locator(".console [data-verdict]");
      assert.equal(await box.getAttribute("data-kind"), { clean: "ok", swap: "bad", vote: "held", news: "bad", door: "bad", silence: "unknown" }[r.id]);
      said.add(await box.locator("[data-say]").innerText());
    }
    assert.equal(said.size, requests.length);
    // What came of a request can be seen without scrolling.
    const verdict = (await page.locator(".console [data-verdict]").boundingBox())!;
    assert.ok(verdict.y + verdict.height <= 900, `The answer ends at ${Math.round(verdict.y + verdict.height)} of 900px.`);
    // Browsers take the graphics card away from a page put aside, and give it back.
    const card = await page.locator(".stage canvas").evaluateHandle((c: HTMLCanvasElement) => c.getContext("webgl2")!.getExtension("WEBGL_lose_context")!);
    await card.evaluate((c) => c.loseContext());
    await page.waitForSelector(".hero:not([data-live])");
    await card.evaluate((c) => c.restoreContext());
    await page.waitForSelector(".hero[data-live]");
  },
  async plain() {
    // Without WebGL the picture stays, and the requests are answered all the same.
    const old = await chromium.launch({ ...chrome, args: ["--disable-gpu", "--disable-3d-apis"] });
    try {
      const page = await visit("/", DESKTOP, old);
      const hero = await figure(page, "hero");
      assert.equal(await page.locator(".hero[data-live]").count(), 0);
      assert.ok(await page.locator(".stage img").evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth > 0));
      await hero.press('[data-request="vote"]');
      await hero.says("Held");
    } finally {
      await old.close();
    }
  },
  async calm() {
    // For people who asked for less motion, nothing moves by itself.
    const page = await visit("/", { ...DESKTOP, reducedMotion: "reduce" });
    await page.waitForSelector(".hero[data-live]");
    const look = () => page.locator(".stage").screenshot();
    await page.waitForTimeout(1500);
    const [one, , two] = [await look(), await page.waitForTimeout(1000), await look()];
    assert.ok(one.equals(two), "The opening moves.");
    // And without scripts, everything can still be read.
    const quiet = await visit("/", { ...DESKTOP, javaScriptEnabled: false });
    for (const selector of ["#vote-title", "#essays .essay", ".faq details"]) assert.equal(await quiet.locator(selector).first().evaluate((el) => getComputedStyle(el.closest(".reveal") ?? el).opacity), "1");
  },
  async gate() {
    const page = await visit("/");
    const f = await figure(page, "edit");
    await f.says("Sent");
    await f.press('[data-edit="units"]');
    await f.says("Refused");
    assert.equal(await f.root.locator('[data-edit="units"] code').innerText(), "50 units");
    await f.press('[data-edit="units"]');
    await f.press('[data-edit="revoked"]');
    await f.says("Refused", "Stale");
  },
  async routes() {
    for (const size of [DESKTOP, PHONE]) {
      const page = await visit("/", size);
      const f = await figure(page, "routes");
      await f.says("Covered");
      assert.ok(await f.root.locator("[data-cheapest]").isDisabled());
      await f.press('[data-leak="0"]');
      await f.says("Not covered");
      assert.ok((await f.root.locator(".map:visible .way.loose").count()) > 0);
      await f.press("[data-cheapest]");
      await f.says("Covered");
      assert.equal(await f.root.locator('[data-site="2"]').getAttribute("aria-pressed"), "true");
    }
  },
  async vote() {
    const page = await visit("/");
    const f = await figure(page, "congress");
    await f.says("Goes on");
    await f.press('[data-seat="network"] [data-v="hold"]');
    await f.says("Held", "ExcessHoldWeight");
    await f.press('[data-seat="network"] [data-v="switch"]');
    await f.says("Held", "MissingReveals");
    assert.equal(await f.root.locator('[data-seat="network"] [data-worth]').innerText(), "Refused");
    await f.press('[data-ask="plead"]');
    await f.says("Not heard");
    await f.press('[data-ask="late"]');
    await f.says("Too late");
    await f.press('[data-ask="rule"]');
    await f.says("Stopped");
  },
  async evidence() {
    const page = await visit("/");
    const w = await figure(page, "witness");
    await w.press('[data-change="other"]');
    await w.says("Still good");
    await w.press('[data-change="incident"]');
    await w.says("Expired", "EmptyRange");
    await w.press('[data-change="gap"]');
    await w.says("Can’t tell");
    const f = await figure(page, "frontier");
    await f.says("Clean");
    await f.press('[data-reading="7"]');
    await f.says("Not clean");
    assert.equal(await f.root.locator(".after").count(), 9);
  },
  async reply() {
    const page = await visit("/", PHONE);
    const f = await figure(page, "aftermath");
    const n = async (part: string) => Number(await f.root.locator(`[data-n="${part}"]`).innerText());
    await f.press('[data-move="send"]');
    await f.press('[data-move="lose"]');
    await f.says("Unknown", "Unknown");
    await f.press('[data-move="again"]');
    await f.says("Refused", "Limit");
    assert.deepEqual([await n("spent"), await n("held"), await n("free")], [0, 6, 4]);
    await f.press('[data-move="no"]');
    await f.press('[data-move="again"]');
    await f.says("Set aside");
    // Every rewind counts one more incident, so going on like this has to reach the end of the recording.
    // That is six moves away at the least, and there is a way on from there.
    const over = () => f.root.locator('[data-move="send"]').isDisabled();
    let moves = 5;
    while (!(await over()) && moves < 20) {
      await f.press('[data-move="rewind"]');
      moves++;
    }
    assert.ok((await over()) && moves >= 6, `The recording ended after ${moves} moves.`);
    await f.press("[data-restart]");
    await f.says("Ready");
    assert.ok(await f.root.locator('[data-move="send"]').isEnabled());
  },
  async inside() {
    const page = await visit("/");
    const f = await figure(page, "probe");
    const used = () => f.root.locator('[data-level]:not([data-state="saved"])').count();
    await f.root.locator("input").fill("-40");
    await f.says("No warning");
    assert.equal(await used(), 1);
    await f.root.locator("input").fill("0");
    assert.ok((await used()) > 3);
    await f.root.locator("input").press("End");
    await f.says("Warning");
  },
  async tower() {
    for (const size of [DESKTOP, PHONE]) {
      const page = await visit("/", size);
      const { root } = await figure(page, "tower");
      for (const id of ["L8", "L0"]) {
        const button = root.locator(`[data-layer="${id}"]`);
        // Where the button is just before and just after, with the browser's own scrolling done.
        const moved = await button.evaluate(async (el: HTMLElement) => {
          el.scrollIntoView({ block: "center" });
          const frames = async (n: number) => {
            while (n--) await new Promise(requestAnimationFrame);
          };
          await frames(20);
          const before = el.getBoundingClientRect().top;
          el.click();
          await frames(6);
          return Math.abs(el.getBoundingClientRect().top - before);
        });
        assert.equal(await root.locator(".floor .micro").innerText(), id);
        assert.ok(moved < 3, `${id} moved ${moved}px away from the finger.`);
      }
      if (size === PHONE) assert.equal(await root.locator('li:has([data-layer="L0"]) .floor').count(), 1);
    }
  },
  async pages() {
    const missing = await (await browser.newPage()).goto(`${base}/no-such-page/`);
    assert.equal(missing?.status(), 404);
    // Files are kept for a year. Their absence must not be.
    const hole = await fetch(`${base}/assets/no-such-file.js`);
    assert.equal(hole.status, 404);
    assert.doesNotMatch(hole.headers.get("cache-control") ?? "", /immutable/);
    // Nothing is wider than the screen it is on.
    await Promise.all(
      ["/", "/ideas/"].flatMap((path) =>
        [320, 390, 768, 1024, 1440, 1920].map(async (width) => {
          const page = await visit(path, { viewport: { width, height: 800 } });
          await page.waitForTimeout(400);
          const [wide, room] = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
          assert.ok(wide! <= room!, `${path} is ${wide}px wide in ${room}px`);
          await page.context().close();
        }),
      ),
    );
    const menu = await visit("/", PHONE);
    await menu.locator(".menu summary").click();
    await menu.locator('.menu a[href="#status"]').click();
    await menu.waitForFunction(() => Math.abs(document.querySelector("#status")!.getBoundingClientRect().top) < 200);
    assert.equal(await menu.locator(".menu[open]").count(), 0);
  },
  async access() {
    const axe = readFileSync(join(resolve(import.meta.dir, ".."), "node_modules/axe-core/axe.min.js"), "utf8");
    await Promise.all(
      ["/", "/ideas/", "/no-such-page/"].flatMap((path) =>
        [DESKTOP, PHONE].map(async (size) => {
          const page = await visit(path, { ...size, reducedMotion: "reduce" });
          await page.addStyleTag({ content: ".reveal{opacity:1!important;transform:none!important}" });
          // Every figure has to be running before it is looked at.
          for (const name of await page.locator("[data-fig]").evaluateAll((all) => all.map((el) => (el as HTMLElement).dataset.fig!))) await figure(page, name);
          await page.evaluate(axe);
          const found = await page.evaluate(async () => {
            const { violations } = await (window as unknown as { axe: { run(options: object): Promise<{ violations: { id: string; nodes: { target: string[]; failureSummary?: string }[] }[] }> } }).axe.run({ runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"] });
            return violations.map((v) => `${v.id}: ${v.nodes.slice(0, 3).map((n) => `${n.target.join(" ")} (${n.failureSummary?.split("\n")[1]?.trim()})`).join("; ")}`);
          });
          assert.deepEqual(found, [], `${path} ${size === PHONE ? "on a phone" : ""}`);
        }),
      ),
    );
  },
  async renewal() {
    // A new version goes out while the page is open: a part it has yet to load is gone, and "/" is another page.
    const page = await visit("/");
    await figure(page, "hero");
    await page.route("**/assets/probe-*.js", (r) => r.fulfill({ status: 404 }), { times: 1 });
    await page.route(`${base}/`, (r) => (r.request().resourceType() === "fetch" ? r.fulfill({ body: "another version" }) : r.continue()));
    await Promise.all([page.waitForEvent("load"), page.locator('[data-fig="probe"]').scrollIntoViewIfNeeded()]);
    await figure(page, "probe");
    assert.equal(await page.locator(".failed").count(), 0);
    // With no new version, the figure says that it didn't load, and the page stays.
    const other = await visit("/");
    await other.route("**/assets/probe-*.js", (r) => r.fulfill({ status: 404 }));
    await other.locator('[data-fig="probe"]').scrollIntoViewIfNeeded();
    await other.waitForSelector('[data-fig="probe"] .failed');
    problems.splice(0, problems.length, ...problems.filter((p) => !/Figure probe did not start/.test(p)));
  },
};
if (live)
  checks.domain = async () => {
    const { host } = new URL(base);
    const go = async (url: string) => {
      const r = await fetch(url, { redirect: "manual" });
      return [r.status, r.headers.get("location")];
    };
    assert.deepEqual(await go(`https://www.${host}/ideas/`), [308, `${base}/ideas/`]);
    assert.match(String((await go(`http://${host}/`))[0]), /^30[18]$/);
    const home = await fetch(base);
    assert.equal(home.headers.get("x-content-type-options"), "nosniff");
    const css = /\/site\.css\?v=\w+/.exec(await home.text())![0];
    assert.equal((await fetch(base + css)).status, 200);
  };

let failed = 0;
const chosen = Object.entries(checks).filter(([name]) => !asked.length || asked.includes(name));
const queue = [...chosen];
await Promise.all(
  Array.from({ length: 4 }, async () => {
    for (let next = queue.shift(); next; next = queue.shift()) {
      const [name, check] = next;
      try {
        await check();
        console.log(`pass  ${name}`);
      } catch (error) {
        failed++;
        console.log(`FAIL  ${name}: ${error instanceof Error ? error.message.split("\n").slice(0, 12).join(" ") : error}`);
      }
    }
  }),
);
await browser.close();
server?.stop(true);
for (const p of new Set(problems)) console.log(`page error: ${p}`);
console.log(`${chosen.length - failed} of ${chosen.length} passed at ${base}`);
process.exit(failed || problems.length ? 1 : 0);
