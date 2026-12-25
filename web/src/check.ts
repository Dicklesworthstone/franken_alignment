/** Checks the built site: one title a page, every internal link and anchor, every figure's script, the share cards. */
import assert from "node:assert/strict";
import { readdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { origin } from "./layout";

const root = resolve(import.meta.dir, "..");
const out = join(root, "out");
const scripts = readdirSync(join(root, "src/figures")).map((f) => f.replace(/\.ts$/, ""));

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
  for (const key of ["og:image", "twitter:image"]) {
    const card = meta.get(key) ?? "";
    assert(card.startsWith(`${origin}/media/share/`) && /\?v=\w+$/.test(card), `${url} has no ${key}. Run \`bun run share\`.`);
    assert(statSync(join(out, new URL(card).pathname)).size > 20_000, `${card} is too small to be a card.`);
  }
  pages.set(url, { links, ids });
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
assert.equal(pages.size, 3, "The home page, the ideas and the error page.");
assert.equal(figures, scripts.length - 1, "A figure in src/figures/ is on no page, or on two.");
console.log(`Checked ${pages.size} pages, ${checked} internal links and ${figures} figures.`);
