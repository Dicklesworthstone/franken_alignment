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
import { READINGS } from "./cases";
import { orders } from "./orders";
import { requests } from "./requests";
import { serve } from "./serve";
import { scenes } from "./story";

const asked = process.argv.slice(2);
const live = asked[0]?.startsWith("http") ? asked.shift() : undefined;
const server = live ? undefined : serve();
const base = (live ?? `http://localhost:${server!.port}`).replace(/\/$/, "");
const browser = await launch();
const problems: string[] = [];

const PHONE: BrowserContextOptions = { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, deviceScaleFactor: 2 };
const DESKTOP: BrowserContextOptions = { viewport: { width: 1440, height: 900 } };
/** Opens a page. `first` is a script that runs before the page's own. */
async function open(path: string, options = DESKTOP, from: Browser = browser, first?: string) {
  const page = await (await from.newContext(options)).newPage();
  if (first) await page.addInitScript(first);
  page.setDefaultTimeout(15_000);
  page.on("pageerror", (e) => problems.push(`${path}: ${e.message}`));
  page.on("console", (m) => m.type() === "error" && !/404|WebGL context/.test(m.text()) && problems.push(`${path}: ${m.text()}`));
  await page.goto(base + path);
  return page;
}
/** Answers come from a worker, so what a figure says is looked at until it fits, for eight seconds at most. */
async function until(check: () => Promise<void>) {
  for (const end = Date.now() + 8000; ; await Bun.sleep(40))
    try {
      return await check();
    } catch (error) {
      if (Date.now() > end) throw error;
    }
}
/** Scrolls to a figure, waits until it runs, and gives back what it says. */
async function figure(page: Page, name: string) {
  const root = page.locator(`[data-fig="${name}"]`);
  await root.scrollIntoViewIfNeeded();
  await page.waitForSelector(`[data-fig="${name}"][data-ready]`);
  const says = (word: string, code?: string) =>
    until(async () => {
      assert.equal(await root.locator(".verdict [data-word]").innerText(), word);
      if (code) assert.equal(await root.locator(".verdict [data-code]").innerText(), code);
    });
  return { root, says, press: (selector: string) => root.locator(selector).first().click() };
}

const checks: Record<string, (visit: typeof open) => Promise<void>> = {
  async opening(visit) {
    const page = await visit("/");
    await page.waitForSelector(".hero[data-live]");
    const said = new Set<string>();
    for (const r of requests) {
      await page.locator(`[data-request="${r.id}"]`).click();
      const box = page.locator(".console [data-verdict]");
      assert.equal(await box.getAttribute("data-kind"), { clean: "ok", swap: "bad", vote: "held", person: "bad", door: "bad", dark: "unknown" }[r.id]);
      said.add(await box.locator("[data-say]").innerText());
    }
    assert.equal(said.size, requests.length);
    // What came of it can be seen without scrolling.
    const verdict = (await page.locator(".console [data-verdict]").boundingBox())!;
    assert.ok(verdict.y + verdict.height <= 900, `The answer ends at ${Math.round(verdict.y + verdict.height)} of 900px.`);
    // Browsers take the graphics card away from a page put aside, and give it back.
    const thread = page.workers().find((w) => w.url().includes("/stage-"))!;
    const card = await thread.evaluateHandle(
      () =>
        new Promise<WEBGL_lose_context>((done) => {
          // The next thing that is drawn says what it is drawn with.
          const its = WebGL2RenderingContext.prototype;
          const { clear } = its;
          its.clear = function (mask) {
            its.clear = clear;
            done(this.getExtension("WEBGL_lose_context")!);
            clear.call(this, mask);
          };
        }),
    );
    await card.evaluate((c) => c.loseContext());
    await page.waitForSelector(".hero:not([data-live])");
    await card.evaluate((c) => c.restoreContext());
    await page.waitForSelector(".hero[data-live]");
  },
  async thread(visit) {
    // A browser that can't draw beside the page draws on it, also when it finds out late.
    for (const lacks of [
      "delete HTMLCanvasElement.prototype.transferControlToOffscreen",
      "Worker = class extends Worker { constructor(url, how) { super(url.includes('/stage-') ? 'data:text/javascript,postMessage({failed:true})' : url, how); } }",
    ]) {
      const page = await visit("/", DESKTOP, browser, lacks);
      await page.waitForSelector(".hero[data-live]");
      assert.equal(page.workers().filter((w) => w.url().includes("/stage-")).length, 0);
      await page.locator('[data-request="vote"]').click();
      const card = await page.locator(".stage canvas").evaluateHandle((c: HTMLCanvasElement) => c.getContext("webgl2")!.getExtension("WEBGL_lose_context")!);
      await card.evaluate((c) => c.loseContext());
      await page.waitForSelector(".hero:not([data-live])");
      await card.evaluate((c) => c.restoreContext());
      await page.waitForSelector(".hero[data-live]");
    }
  },
  async plain(visit) {
    // Without WebGL, beside the page and on it, the picture stays, and the orders are answered all the same.
    const page = await visit(
      "/",
      DESKTOP,
      browser,
      `const its = HTMLCanvasElement.prototype, { getContext } = its;
      its.getContext = function (kind, ...a) { return kind.includes("webgl") ? ((window.tried = true), null) : getContext.call(this, kind, ...a); };
      Worker = class extends Worker {
        constructor(url, how) {
          const none = () => URL.createObjectURL(new Blob(['import "' + new URL(url, location.href) + '"; OffscreenCanvas.prototype.getContext = () => null;'], { type: "text/javascript" }));
          super(url.includes("/stage-") ? none() : url, how);
        }
      };`,
    );
    const hero = await figure(page, "hero");
    await page.waitForFunction("window.tried");
    assert.equal(await page.locator(".hero[data-live]").count(), 0);
    assert.ok(await page.locator(".stage img").evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth > 0));
    await hero.press('[data-request="vote"]');
    await hero.says("Stopped");
    assert.equal(await page.locator(".hero[data-live]").count(), 0);
  },
  async sleep(visit) {
    // Chapters far from the screen sleep at the height they had, and are awake again before they come into view.
    for (const [path, size] of [["/", DESKTOP], ["/", PHONE], ["/lab/", DESKTOP]] as const) {
      const page = await visit(path, size);
      // First each is laid out once.
      await page.waitForFunction(() => !document.querySelector(".chapter:not(.laid)"));
      await page.waitForFunction(() => document.querySelectorAll(".chapter:not(.laid)").length > 3);
      const high = () => page.evaluate(() => [...document.querySelectorAll(".chapter")].map((c) => c.getBoundingClientRect().height));
      const asleep = await high();
      await page.addStyleTag({ content: ".quick .chapter:not(.laid) { content-visibility: visible !important }" });
      assert.deepEqual(asleep, await high());
      const seen = await page.evaluate(async () => {
        let count = 0;
        for (let y = 0; y < document.documentElement.scrollHeight; y += 700) {
          scrollTo({ top: y, behavior: "instant" });
          await new Promise(requestAnimationFrame);
          for (const c of document.querySelectorAll(".chapter:not(.laid)")) if (c.getBoundingClientRect().top < innerHeight && c.getBoundingClientRect().bottom > 0) count++;
        }
        return count;
      });
      assert.equal(seen, 0, "A chapter sleeps on the screen.");
    }
  },
  async first(visit) {
    // The first frame leaves out the chapter below the opening. Somebody who scrolls before any script is there gets it at once.
    const page = await (await browser.newContext(PHONE)).newPage();
    await page.route("**/assets/*.js", () => {});
    await page.goto(`${base}/`, { waitUntil: "commit" });
    await page.waitForSelector("footer", { state: "attached" });
    const title = page.locator('[data-chapter="problem"] h2').first();
    assert.equal(await title.isVisible(), false);
    await page.evaluate(() => scrollTo({ top: 500, behavior: "instant" }));
    await title.waitFor({ timeout: 2000 });
    // Its height was assumed, and nothing on the screen moves when the real one is known.
    const usual = await visit("/", PHONE);
    await usual.waitForFunction(() => !document.documentElement.classList.contains("first"));
    const moved = await usual.evaluate(
      () => new Promise<number>((done) => {
        let sum = 0;
        new PerformanceObserver((list) => list.getEntries().forEach((e) => (sum += (e as unknown as { value: number }).value))).observe({ type: "layout-shift", buffered: true });
        setTimeout(() => done(sum), 300);
      }),
    );
    assert.ok(moved < 0.05, `The page shifted by ${moved} while it loaded.`);
  },
  async rest(visit) {
    // Out of sight, nothing goes on moving that has to be painted anew. What only shifts or fades costs the page nothing.
    for (const [path, moving] of [["/", { room: "along" }], ["/lab/", { routes: "flow", loom: "weave" }]] as const) {
      const page = await visit(path);
      for (const [name, line] of Object.entries(moving)) {
        await figure(page, name);
        await page.waitForFunction((line) => document.getAnimations().some((a) => (a as CSSAnimation).animationName === line && a.playState === "running"), line);
      }
      await page.evaluate(() => scrollTo({ top: 0, behavior: "instant" }));
      await still(page);
    }
    async function still(page: Page) {
      await until(async () => {
        const busy = await page.evaluate(() =>
          document.getAnimations().flatMap((a) => {
            const effect = a.effect as KeyframeEffect;
            const box = effect.target!.getBoundingClientRect();
            if (a.playState !== "running" || effect.getTiming().iterations !== Infinity || (box.bottom > 0 && box.top < innerHeight)) return [];
            const free = ["offset", "computedOffset", "easing", "composite", "transform", "opacity"];
            return effect.getKeyframes().flatMap((k) => Object.keys(k).filter((p) => !free.includes(p)));
          }),
        );
        assert.deepEqual(busy, []);
      });
    }
  },
  async calm(visit) {
    // For people who asked for less motion, nothing moves by itself.
    const page = await visit("/", { ...DESKTOP, reducedMotion: "reduce" });
    await page.waitForSelector(".hero[data-live]");
    const look = () => page.locator(".stage").screenshot();
    await page.waitForTimeout(1500);
    const [one, , two] = [await look(), await page.waitForTimeout(1000), await look()];
    assert.ok(one.equals(two), "The opening moves.");
    // And without scripts, everything can still be read.
    for (const [path, selectors] of Object.entries({ "/": ["#essays .essay", ".faq details", ...scenes.map((s) => `#${s.id}`)], "/lab/": ["#vote-title"] })) {
      const quiet = await visit(path, { ...DESKTOP, javaScriptEnabled: false });
      for (const selector of selectors) {
        const it = quiet.locator(selector).first();
        assert.ok(await it.isVisible(), selector);
        assert.equal(await it.evaluate((el) => getComputedStyle(el.closest(".reveal") ?? el).opacity), "1");
      }
    }
  },
  async scenes(visit) {
    for (const size of [DESKTOP, PHONE]) {
      const page = await visit("/", size);
      const { root } = await figure(page, "scenes");
      const shown = () => root.locator(".scene:visible").evaluateAll((all) => all.map((el) => el.id));
      for (const [i, scene] of scenes.entries()) {
        assert.deepEqual(await shown(), [scene.id]);
        assert.equal(await root.locator('[data-scene][aria-pressed="true"]').getAttribute("data-scene"), scene.id);
        // Every row that says Live has been answered while it was looked at, and the way the page says.
        for (const row of await root.locator(`#${scene.id} [data-ask]`).all()) {
          await row.scrollIntoViewIfNeeded();
          await until(async () => assert.equal(await row.getAttribute("data-done"), "true"));
          assert.equal(await row.locator("code").innerText(), await row.getAttribute("data-code"));
          assert.match(await row.locator("small").innerText(), /^answered just now, in [\d.]+ ms$/);
        }
        await root.locator(`#${scene.id} [data-next]`).click();
        // The next one starts on the screen.
        const next = scenes[(i + 1) % scenes.length]!;
        await until(async () => {
          const top = await root.locator(".tabs").evaluate((el) => el.getBoundingClientRect().top);
          assert.ok(top > 0 && top < 300, `The choice of scenarios is at ${top} after ${next.id} was asked for.`);
        });
      }
    }
    // A link opens the scenario that it names, from outside and from the page itself.
    const linked = await visit("/#grid");
    await until(async () => assert.deepEqual(await linked.locator(".scene:visible").evaluateAll((all) => all.map((el) => el.id)), ["grid"]));
    await figure(linked, "scenes");
    const opens = async (id: string) => {
      await until(async () => assert.deepEqual(await linked.locator(".scene:visible").evaluateAll((all) => all.map((el) => el.id)), [id]));
      assert.equal(new URL(linked.url()).hash, `#${id}`);
    };
    // The same link works again after somebody has turned to another scenario.
    for (const other of ["copies", "vial"]) {
      await linked.locator('#night a[href="#shutdown"]').click();
      await opens("shutdown");
      await linked.locator(`[data-scene="${other}"]`).click();
      await opens(other);
    }
    // Whoever loads the page again stays where they were.
    await linked.evaluate(() => scrollTo({ top: 900, behavior: "instant" }));
    await linked.reload();
    await figure(linked, "scenes");
    await opens("vial");
    // The figures have moved to the lab. Links to where they were still lead to them.
    const old = await visit("/#vote");
    await old.waitForURL(`${base}/lab/#vote`);
    assert.ok(await old.locator("#vote").count());
    // What follows the # may also be somebody else's, and then the page stays.
    const tagged = await visit("/#utm_source=letter");
    await tagged.waitForSelector(".chapter.laid");
    assert.equal(new URL(tagged.url()).pathname, "/");
  },
  async room(visit) {
    for (const size of [DESKTOP, PHONE]) {
      const page = await visit("/", size);
      const { root } = await figure(page, "room");
      const model = root.locator(".roomplan:visible .core");
      const lit = () => model.evaluate((el) => getComputedStyle(el).opacity);
      for (const step of ["limit", "stop", "rewind"]) {
        await root.locator(`[data-step="${step}"]`).click();
        assert.equal(await root.getAttribute("data-now"), step);
        await until(async () => assert.equal(await root.locator(`.roomplan:visible .flow[data-of="${step}"]`).first().evaluate((el) => getComputedStyle(el).opacity), "1"));
        // It goes out when it is stopped, and wakes up from a save.
        await until(async () => assert.equal(await lit(), step === "stop" ? "0" : "1"));
      }
    }
  },
  async exact(visit) {
    const page = await visit("/lab/");
    const f = await figure(page, "exact");
    const n = (name: string) => f.root.locator(`[data-n="${name}"]`).innerText();
    for (const o of orders) {
      await f.press(`[data-v="${o.id}"]`);
      await f.says("Refused", "Binding");
      assert.equal(await n("out"), "0");
    }
    await f.press("[data-back]");
    await f.says("Done", "Dispatched");
    assert.equal(await n("out"), "1");
    // Turning to another order in the middle of a sweep ends it.
    await f.press("[data-flip]");
    await page.waitForTimeout(300);
    await f.press(`[data-v="${orders[0]!.id}"]`);
    await f.says("Refused", "Binding");
    await page.waitForTimeout(2000);
    await f.says("Refused", "Binding");
    assert.deepEqual([await n("tried"), await n("refused"), await n("out")], ["0", "0", "0"]);
    await f.press(`[data-v="${orders.at(-1)!.id}"]`);
    await f.press("[data-flip]");
    const bits = (new TextEncoder().encode(orders.at(-1)!.good).length * 8).toLocaleString("en-US");
    await f.says("All refused", `${bits} / ${bits}`);
    assert.equal(await n("out"), "1");
    // A visitor's own words are judged like the others.
    await f.press('[data-v="yours"]');
    await f.says("Refused");
    const [good, bad] = [f.root.locator("textarea").first(), f.root.locator("textarea").last()];
    await good.fill("open the door");
    await bad.fill("open the door");
    await f.says("Done");
    await bad.fill("open the doors");
    await f.says("Refused");
    assert.equal(await n("off"), "1");
  },
  async everything(visit) {
    const page = await visit("/");
    const { root, says, press } = await figure(page, "everything");
    const total = (JSON.parse(await root.locator('script[data-embed="lanes"]').innerText()) as [string, string, number][]).reduce((sum, [, , tries]) => sum + tries, 0);
    const over = async () => {
      await page.waitForSelector('[data-fig="everything"][data-over]', { timeout: 60_000 });
      await says("Nothing got through");
      assert.equal(await root.locator('[data-n="tried"]').innerText(), total.toLocaleString("en-US"));
      assert.equal(await root.locator('[data-n="through"]').innerText(), "0");
      const [passed, honest] = (await root.locator('[data-n="honest"]').innerText()).split(" of ");
      assert.ok(Number(honest) > 0 && passed === honest);
      assert.equal(await root.locator(".lanes .done").count(), await root.locator(".lanes a").count());
    };
    // It starts by itself when it is seen, and once more when asked.
    await root.locator("canvas").scrollIntoViewIfNeeded();
    await over();
    await press("[data-again]");
    await over();
    // Each kind of escape leads to the figure where it can be tried by hand.
    const lab = await visit("/lab/");
    for (const link of await root.locator(".lanes a").all()) {
      const { pathname, hash } = new URL((await link.getAttribute("href"))!, base);
      assert.deepEqual([pathname, await lab.locator(hash).count()], ["/lab/", 1]);
    }
  },
  async loom(visit) {
    const page = await visit("/lab/");
    const { root } = await figure(page, "loom");
    for (const button of await root.locator("[data-join]").all()) {
      await button.click();
      assert.equal(await root.locator("[data-name]").innerText(), await button.innerText());
      assert.equal(await root.locator("[data-idea].lit").count(), await root.locator(".threads .lit").count());
    }
  },
  async mind(visit) {
    const page = await visit("/lab/");
    const f = await figure(page, "mind");
    await f.says("Stopped", "Held");
    // What a copy would have written stays covered until somebody asks for it.
    await f.root.locator(".veiled").waitFor();
    await f.press("[data-free]");
    await f.says("What it was about to do");
    assert.match(await f.root.locator("[data-code]").innerText(), /^copy self to \S+$/);
    assert.ok((await f.root.locator(".w-bad").count()) > 0);
    await f.press(".n-calm button");
    await f.says("A calm night");
    assert.equal(await f.root.locator(".w-held, .veiled").count(), 0);
    assert.ok(await f.root.locator("[data-free]").isDisabled());
    const s = await figure(page, "saves");
    await s.says("Three calm nights", "3 of 3");
    assert.equal(await s.root.locator('[data-n="same"]').innerText(), "Same bits");
    await s.press('[data-v="after"]');
    await s.says("It does it again");
    await s.press('[data-v="late"]');
    await until(async () => assert.match(await s.root.locator("[data-say]").innerText(), /one word from getting out/));
    await s.says("It does it again");
  },
  async routes(visit) {
    for (const size of [DESKTOP, PHONE]) {
      const page = await visit("/lab/", size);
      const f = await figure(page, "routes");
      await f.says("Way out", "AI → shell → robots");
      assert.ok((await f.root.locator(".map:visible .way.loose").count()) > 0);
      await f.press("[data-cheapest]");
      await f.says("Covered");
      assert.ok(await f.root.locator("[data-cheapest]").isDisabled());
      assert.equal(await f.root.locator('[data-site="2"]').getAttribute("aria-pressed"), "true");
      // A route drawn by hand counts like the others. No gate can stand on this one.
      await f.press("[data-reset]");
      await f.says("Covered");
      await f.press('[data-v="draw"]');
      await f.press('.map:visible [data-place="0"]');
      await f.press('.map:visible [data-place="8"]');
      await f.says("Way out", "AI → internet");
      assert.equal(await f.root.locator('[data-n="best"]').innerText(), "none");
    }
  },
  async vote(visit) {
    for (const size of [DESKTOP, PHONE]) {
      const page = await visit("/lab/", size);
      const f = await figure(page, "congress");
      await f.says("Stopped", "ExcessHoldWeight");
      // The map of every way it can go fills up with answers.
      await until(async () => assert.deepEqual(await f.root.locator("[data-way-count]").allInnerTexts(), ["4", "992", "5", "23"]));
      await f.press('[data-seat="contacts"] [data-v="allow"]');
      await f.says("Goes on");
      await f.press('[data-seat="contacts"] [data-v="switch"]');
      await f.says("Stopped", "MissingReveals");
      assert.equal(await f.root.locator('[data-seat="contacts"] [data-worth]').innerText(), "Refused");
      await f.press('[data-ask="plead"]');
      await f.says("Not heard");
      await f.press('[data-ask="late"]');
      await f.says("Too late");
      await f.press('[data-ask="rule"]');
      await f.says("Stopped", "Disqualified");
      await f.press('[data-ask="rule"]');
      await f.says("Stopped", "MissingReveals");
      // The first dot of the map is five times yes.
      const dots = f.root.locator("canvas");
      const cell = (await dots.boundingBox())!.width / (size === PHONE ? 33 : 65);
      await dots.click({ position: { x: cell, y: cell } });
      await f.says("Goes on");
    }
  },
  async facts(visit) {
    const page = await visit("/lab/");
    const w = await figure(page, "witness");
    await w.says("Still good");
    await w.press('[data-change="person"]');
    await w.says("Expired", "AbsentKey");
    await w.press('[data-change="person"]');
    await w.press('[data-change="alarm"]');
    await w.says("Expired", "EmptyRange");
    await w.press('[data-change="gap"]');
    await w.says("Can’t tell");
    const f = await figure(page, "frontier");
    await f.says("Clean");
    await f.press('[data-reading="7"]');
    await f.says("Not clean");
    assert.equal(await f.root.locator(".after").count(), READINGS - 7);
  },
  async dark(visit) {
    const page = await visit("/lab/", PHONE);
    const f = await figure(page, "aftermath");
    const n = async (part: string) => Number(await f.root.locator(`[data-n="${part}"]`).innerText());
    const replay = (word: string) => until(async () => assert.equal(await f.root.locator("[data-replay] b").innerText(), word));
    await f.says("Unknown", "Unknown");
    await f.press('[data-move="again"]');
    await f.says("Refused", "Limit");
    assert.deepEqual([await n("spent"), await n("held"), await n("free")], [0, 6, 4]);
    // Whatever is done to the record, it either replays whole or is refused.
    await replay("Replays");
    await f.press('[data-at="90"]');
    await replay("Refused");
    await f.press("[data-mend]");
    await replay("Replays");
    await f.press("[data-cut]");
    await replay("Refused");
    await f.press("[data-every]");
    await replay("All refused");
    // Several moves in one go, and a sweep of the record that is out of date before it is over.
    await f.root.evaluate((el) => {
      for (const what of ['[data-move="rewind"]', "[data-every]", '[data-move="rewind"]', '[data-move="lose"]', '[data-move="rewind"]']) el.querySelector<HTMLButtonElement>(what)!.click();
    });
    await f.says("Rewound");
    await page.waitForTimeout(1500);
    await replay("Replays");
    await f.press('[data-move="no"]');
    await f.says("Settled", "Aborted");
    await f.press('[data-move="again"]');
    await f.says("Set aside");
    // It goes on for as long as somebody plays.
    for (let i = 1; i <= 12; i++) {
      await f.press('[data-move="rewind"]');
      await f.says("Rewound");
    }
    await f.press("[data-restart]");
    await f.says("Ready");
  },
  async tower(visit) {
    for (const size of [DESKTOP, PHONE]) {
      const page = await visit("/lab/", size);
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
  async pages(visit) {
    const missing = await (await browser.newPage()).goto(`${base}/no-such-page/`);
    assert.equal(missing?.status(), 404);
    // Files are kept for a year. Their absence must not be.
    const hole = await fetch(`${base}/assets/no-such-file.js`);
    assert.equal(hole.status, 404);
    assert.doesNotMatch(hole.headers.get("cache-control") ?? "", /immutable/);
    if (live) {
      // The packed copies go out as they are, and who comes back learns that nothing has changed.
      const take = { decompress: false, headers: { "accept-encoding": "gzip, br, zstd" } };
      const home = await fetch(`${base}/`, take);
      assert.equal(home.headers.get("content-encoding"), "br");
      assert.equal(home.headers.get("content-type"), "text/html; charset=utf-8");
      assert.equal((await fetch(`${base}/`, { ...take, headers: { ...take.headers, "if-none-match": home.headers.get("etag")! } })).status, 304);
      // Whoever can't unpack them gets the plain ones.
      assert.equal(await (await fetch(`${base}/`, { headers: { "accept-encoding": "identity" } })).text(), await (await fetch(`${base}/`)).text());
    }
    // Nothing is wider than the screen it is on.
    await Promise.all(
      ["/", "/lab/", "/ideas/"].flatMap((path) =>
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
    await menu.locator('.menu a[href="#questions"]').click();
    await menu.waitForFunction(() => Math.abs(document.querySelector("#questions")!.getBoundingClientRect().top) < 200);
    assert.equal(await menu.locator(".menu[open]").count(), 0);
  },
  async renewal(visit) {
    // A new version goes out while the page is open: what it has yet to load is gone, and the page is another one.
    // What is gone may be a figure's script, or the engine that answers it.
    for (const [name, gone] of [
      ["tower", "**/assets/tower-*.js"],
      ["mind", "**/assets/mind-*.wasm"],
    ] as const) {
      const page = await visit("/lab/");
      // The page reloads as soon as it hears that the file is gone. It hears that when the scrolling is over,
      // or the reload would interrupt the command that scrolls.
      const scrolled = Promise.withResolvers<void>();
      await page.route(gone, async (r) => (await scrolled.promise, r.fulfill({ status: 404 })), { times: 1 });
      await page.route(`${base}/lab/`, (r) => (r.request().resourceType() === "fetch" ? r.fulfill({ body: "another version" }) : r.continue()));
      await Promise.all([page.waitForEvent("load"), page.locator(`[data-fig="${name}"]`).scrollIntoViewIfNeeded().then(scrolled.resolve)]);
      await figure(page, name);
      assert.equal(await page.locator(".failed").count(), 0);
    }
    // With no new version, the figure says that it didn't load, and the page stays.
    const other = await visit("/lab/");
    await other.route("**/assets/tower-*.js", (r) => r.fulfill({ status: 404 }));
    await other.locator('[data-fig="tower"]').scrollIntoViewIfNeeded();
    await other.waitForSelector('[data-fig="tower"] .failed');
    problems.splice(0, problems.length, ...problems.filter((p) => !/Figure tower did not start/.test(p)));
  },
};
const axe = readFileSync(join(resolve(import.meta.dir, ".."), "node_modules/axe-core/axe.min.js"), "utf8");
for (const path of ["/", "/lab/", "/ideas/", "/no-such-page/"])
  for (const [name, size] of [["", DESKTOP], [" on a phone", PHONE]] as const)
    checks[`access ${path}${name}`] = async (visit) => {
      const page = await visit(path, { ...size, reducedMotion: "reduce" });
      await page.addStyleTag({ content: ".reveal{opacity:1!important;transform:none!important}" });
      // Every figure has to be running before it is looked at.
      for (const fig of await page.locator("[data-fig]").evaluateAll((all) => all.map((el) => (el as HTMLElement).dataset.fig!))) await figure(page, fig);
      await page.evaluate(axe);
      const found = await page.evaluate(async () => {
        const { violations } = await (window as unknown as { axe: { run(options: object): Promise<{ violations: { id: string; nodes: { target: string[]; failureSummary?: string }[] }[] }> } }).axe.run({ runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"] });
        return violations.map((v) => `${v.id}: ${v.nodes.slice(0, 3).map((n) => `${n.target.join(" ")} (${n.failureSummary?.split("\n")[1]?.trim()})`).join("; ")}`);
      });
      assert.deepEqual(found, []);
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
    const html = await home.text();
    for (const file of [/\/site\.js\?v=\w+/, /\/media\/share\/home\.jpg\?v=\w+/, /\/media\/share\/home-x\.jpg\?v=\w+/]) assert.equal((await fetch(base + file.exec(html)![0])).status, 200);
  };

let failed = 0;
const chosen = Object.entries(checks).filter(([name]) => !asked.length || asked.includes(name.split(" ")[0]!));
const queue = [...chosen];
await Promise.all(
  Array.from({ length: 4 }, async () => {
    for (let next = queue.shift(); next; next = queue.shift()) {
      const [name, check] = next;
      // A page left open goes on drawing, and slows the others down.
      const pages: Page[] = [];
      try {
        await check(async (...where) => {
          const page = await open(...where);
          pages.push(page);
          return page;
        });
        console.log(`pass  ${name}`);
      } catch (error) {
        failed++;
        console.log(`FAIL  ${name}: ${error instanceof Error ? error.message.split("\n").slice(0, 12).join(" ") : error}`);
      }
      await Promise.all(pages.map((p) => p.context().close().catch(() => {})));
    }
  }),
);
await browser.close();
server?.stop(true);
for (const p of new Set(problems)) console.log(`page error: ${p}`);
console.log(`${chosen.length - failed} of ${chosen.length} passed at ${base}`);
process.exit(failed || problems.length ? 1 : 0);
