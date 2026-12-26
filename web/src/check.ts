/** Checks the built site: one title a page, every internal link and anchor, every figure's script, the engine's files, the share cards. */
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { origin } from "./layout";

const root = resolve(import.meta.dir, "..");
const out = join(root, "out");
const scripts = readdirSync(join(root, "src/figures"))
  .map((f) => f.replace(/\.ts$/, ""))
  .filter((f) => f !== "lib" && f !== "live");
const CARDS = { "og:image": "1200x630", "twitter:image": "1200x600" };
/** The width and height a JPEG states. */
function measure(jpeg: Buffer) {
  for (let at = 2; at < jpeg.length; at += 2 + jpeg.readUInt16BE(at + 2)) if (jpeg[at + 1]! >= 0xc0 && jpeg[at + 1]! <= 0xc2) return `${jpeg.readUInt16BE(at + 7)}x${jpeg.readUInt16BE(at + 5)}`;
  return "no size";
}

const pages = new Map<string, { links: Set<string>; ids: Set<string> }>();
let figures = 0;
for (const path of new Bun.Glob("**/*.html").scanSync({ cwd: out })) {
  const url = "/" + path.replace(/index\.html$/, "");
  const links = new Set<string>();
  const ids = new Set<string>();
  const meta = new Map<string, string>();
  let titles = 0;
  await new HTMLRewriter()
    .on("[id]", {
      element(el) {
        const id = el.getAttribute("id")!;
        assert(!ids.has(id), `${url} repeats #${id}`);
        ids.add(id);
      },
    })
    .on("[href], [src], [srcset]", {
      element(el) {
        for (const at of ["href", "src", "srcset"]) if (el.getAttribute(at)) links.add(el.getAttribute(at)!);
      },
    })
    .on("img", {
      element(el) {
        assert(el.getAttribute("alt") !== null && el.getAttribute("width") && el.getAttribute("height"), `${url} has a picture without alt text or a size.`);
      },
    })
    .on("[data-fig]", {
      element(el) {
        assert(scripts.includes(el.getAttribute("data-fig")!), `${url} has the figure ${el.getAttribute("data-fig")}, and src/figures/ doesn't.`);
        figures++;
      },
    })
    .on("meta[property], meta[name]", {
      element(el) {
        meta.set((el.getAttribute("property") ?? el.getAttribute("name"))!, el.getAttribute("content") ?? "");
      },
    })
    .on("h1", {
      element() {
        titles++;
      },
    })
    .transform(new Response(Bun.file(join(out, path))))
    .text();
  assert.equal(titles, 1, `${url} needs one h1.`);
  const about = meta.get("description")?.length ?? 0;
  assert(about > 50 && about < 220, `${url} has a description of ${about} letters.`);
  for (const [key, size] of Object.entries(CARDS)) {
    const card = meta.get(key) ?? "";
    assert(card.startsWith(`${origin}/media/share/`) && /\?v=\w+$/.test(card), `${url} has no ${key}. Run \`bun run share\`.`);
    assert.equal(measure(readFileSync(join(out, new URL(card).pathname))), size, card);
  }
  pages.set(url, { links, ids });
}

// The fonts hold only what the site shows (src/fonts.py). The arrow in an answer comes from the system's own font.
const said = /inter-latin\.woff2.*?unicode-range:([^;]*);/s.exec(readFileSync(join(root, "static/site.css"), "utf8"))![1]!;
const held = [...said.matchAll(/U\+([0-9A-F]+)(?:-([0-9A-F]+))?/g)].map(([, a, b]) => [parseInt(a!, 16), parseInt(b ?? a!, 16)] as const);
for (const path of new Bun.Glob("**/*.{html,js}").scanSync({ cwd: out })) {
  if (/\/(stage|play)-/.test(path)) continue; // The scene, which shows no letters.
  const missing = [...new Set(readFileSync(join(out, path), "utf8"))].filter((c) => c > " " && c !== "→" && !held.some(([a, b]) => c.codePointAt(0)! >= a && c.codePointAt(0)! <= b));
  assert.equal(missing.join(" "), "", `${path} shows letters that the fonts don't have. Name them in static/site.css and run src/fonts.py.`);
}

let checked = 0;
for (const [from, { links }] of pages)
  for (const link of links) {
    const to = new URL(link, origin + from);
    // The canonical on 404.html names the error route, which returns this same page.
    if (to.origin !== origin || (from === "/404.html" && to.pathname === "/404/")) continue;
    const found = pages.get(to.pathname);
    if (!found) assert(statSync(join(out, decodeURIComponent(to.pathname)), { throwIfNoEntry: false })?.isFile(), `${from} links to missing ${to.href}`);
    else if (to.hash) assert(found.ids.has(decodeURIComponent(to.hash.slice(1))), `${from} links to missing ${to.href}`);
    checked++;
  }
assert.equal(pages.size, 4, "The home page, the lab, the ideas and the error page.");
assert.equal(figures, scripts.length, "A figure in src/figures/ is on no page, or on two.");

// What the figures ask for by themselves: the worker, its two programs, and the agent with its weights.
const assets = readdirSync(join(out, "assets"));
const code = assets
  .filter((a) => a.endsWith(".js"))
  .map((a) => readFileSync(join(out, "assets", a), "utf8"))
  .join("");
for (const [name, kind] of [["worker", "js"], ["rules", "wasm"], ["mind", "wasm"], ["agent", "json"], ["agent", "safetensors"]] as const) {
  const found = assets.filter((a) => a.startsWith(`${name}-`) && a.endsWith(`.${kind}`));
  assert(found.length === 1 && code.includes(found[0]!), `The build has ${found.length} files like ${name}-*.${kind}, or no script asks for it.`);
  if (kind === "wasm") await WebAssembly.compile(readFileSync(join(out, "assets", found[0]!)));
}
console.log(`Checked ${pages.size} pages, ${checked} internal links, ${figures} figures and the engine.`);
