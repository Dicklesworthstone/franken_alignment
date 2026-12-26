/** Builds the site into out/. */
import type { BunPlugin } from "bun";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, extname, join, resolve } from "node:path";
import { alt, cards } from "./cards";
import { engine, ideas } from "./facts";
import { home, homeNav } from "./home";
import { ideasPage, missing } from "./ideas";
import { lab, labNav, rooms } from "./lab";
import { origin, shell, type Shell } from "./layout";
import { lean } from "./lean";

const root = resolve(import.meta.dir, "..");
// This directory holds nothing but the build.
const out = join(root, "out");
rmSync(out, { recursive: true, force: true });

function emit(path: string, data: string | Uint8Array) {
  const dest = join(out, path);
  mkdirSync(dirname(dest), { recursive: true });
  writeFileSync(dest, data);
}
const hash = (data: string | Uint8Array) => Bun.hash(data).toString(16).padStart(16, "0").slice(0, 10);
const versions = new Map<string, string>();
/** A static file's address, with its content hash so that a deploy never mixes two versions. */
function asset(file: string) {
  if (!versions.has(file)) versions.set(file, `${file}?v=${hash(readFileSync(join(root, "static", file)))}`);
  return versions.get(file)!;
}

/* ---------- Styles ---------- */
/** A stylesheet without its comments and spare white space. Quoted text stays as it is, and so do the spaces that mean something. */
const tight = (css: string) =>
  css
    .replace(/("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*')|\/\*[\s\S]*?\*\/|\s+/g, (_, text) => text ?? " ")
    .replace(/("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*')|\s*([{};,])\s*|(:) /g, (_, text, mark, colon) => text ?? mark ?? colon)
    .replaceAll(";}", "}")
    .trim();
/**
 * A page's styles, inside the page: the first paint then needs nothing but the page itself. It costs a repeat visit
 * nothing, because the browser asks for the page every time and is told that it has not changed.
 */
const style = (...names: string[]) => `<style>${names.map((name) => tight(readFileSync(join(root, "static", `${name}.css`), "utf8"))).join("")}</style>`;

/* ---------- Scripts ---------- */
/** Bundles one script into /assets/ and gives its address, and what else loads with each of its parts. */
async function bundle(entry: string, plugins: BunPlugin[] = []) {
  const made = await Bun.build({
    plugins,
    entrypoints: [join(root, entry)],
    target: "browser",
    format: "esm",
    splitting: true,
    minify: true,
    naming: { entry: "[name]-[hash].[ext]", chunk: "[name]-[hash].[ext]" },
  });
  if (!made.success) throw new AggregateError(made.logs, `${entry} did not bundle`);
  let address = "";
  /** What each part imports before it can run. */
  const needs = new Map<string, string[]>();
  for (const file of made.outputs) {
    const path = `/assets/${file.path.replace(/^\.?\//, "")}`;
    if (file.kind === "entry-point") address = path;
    emit(path, new Uint8Array(await file.arrayBuffer()));
    needs.set(path, [...(await file.text()).matchAll(/(?:from|import)"\.\/([\w-]+\.js)"/g)].map((m) => `/assets/${m[1]}`));
  }
  /** A part by the name of its source file, with everything it can't run without. */
  const part = (name: string) => {
    const all = new Set([...needs.keys()].filter((path) => path.startsWith(`/assets/${name}-`)));
    if (all.size !== 1) throw new Error(`${all.size} parts are called ${name}`);
    for (const path of all) for (const next of needs.get(path)!) all.add(next);
    return [...all];
  };
  return { address, part };
}
/** A module that is written here. */
const written = (name: string, contents: string): BunPlugin => ({
  name,
  setup(b) {
    b.onResolve({ filter: new RegExp(`^virtual:${name}$`) }, () => ({ path: name, namespace: name }));
    b.onLoad({ filter: /.*/, namespace: name }, () => ({ contents, loader: "js" }));
  },
});
/** A file the engine loads, with its content hash in its name. */
function part(file: string) {
  const data = readFileSync(join(root, "engine", file));
  const path = `/assets/${basename(file, extname(file))}-${hash(data)}${extname(file)}`;
  emit(path, data);
  return path;
}
const files = { rules: part("dist/rules.wasm"), mind: part("dist/mind.wasm"), agent: part("model/agent.json"), weights: part("model/agent.safetensors") };
const { address: worker } = await bundle("src/client/worker.ts");
const { address: stage } = await bundle("src/client/stage.ts", [lean]);
// Each module in src/figures/ runs the figure of the same name and loads when that figure comes near.
const figureDir = join(root, "src/figures");
const loaders = readdirSync(figureDir)
  .filter((f) => f.endsWith(".ts") && f !== "lib.ts" && f !== "live.ts")
  .sort()
  .map((f) => `  ${JSON.stringify(f.slice(0, -3))}: () => import(${JSON.stringify(join(figureDir, f))}),`);
const { address: client, part: chunk } = await bundle("src/client/home.ts", [
  lean,
  written("figures", `export const figures = {\n${loaders.join("\n")}\n};\n`),
  written("lab", `export const places = ${JSON.stringify(rooms.flatMap((c) => [c.id, ...c.sections.map((s) => s.id)]))};\n`),
  written("stage", `export const stage = ${JSON.stringify(stage)};\n`),
  written("engine", `export const worker = ${JSON.stringify(worker)};\nexport const files = ${JSON.stringify(files)};\n`),
]);

/* ---------- Pages ---------- */
/** A page's share cards, drawn by `bun run share`. */
function share(id: string): Shell["share"] {
  const src = (name: string) => {
    const path = `/media/share/${name}.jpg`;
    const file = join(root, path);
    // The check fails on a card without a hash, and says how to draw it.
    return existsSync(file) ? `${path}?v=${hash(readFileSync(file))}` : path;
  };
  return { src: src(id), wide: src(`${id}-x`), alt: alt(cards.find((c) => c.id === id)!) };
}
/** A picture drawn by `bun run art`. */
function still(name: string) {
  const file = `/media/art/${name}.webp`;
  return `${file}?v=${hash(readFileSync(join(root, file)))}`;
}
// The class is set before the first paint, so that content waits for its entrance only where scripts run.
// Somebody who starts at the top gets the opening first and the chapters after it (client/home.ts). Everybody else
// lands somewhere in the middle, and needs the real heights of what is above.
// The very first frame holds only the opening. Without `first`, a browser draws the chapter below the screen in it as
// well, and a phone shows nothing for that much longer. client/home.ts then lays out one chapter after the other. The
// class goes when that is done, as soon as somebody scrolls, and in any case a second after everything has loaded.
const js = `<script>{const c=document.documentElement.classList;c.add("js");if(!location.hash&&performance.getEntriesByType("navigation")[0]?.type==="navigate"){c.add("quick");if(innerWidth<1000||innerHeight<1000){c.add("first");const f=()=>c.remove("first");addEventListener("scroll",f,{once:true,passive:true});addEventListener("load",()=>setTimeout(f,1000))}}}</script>`;
const styles = style("site", "home", "figures", "live", "story");
// The opening is always the first figure to load. It is announced here, behind everything that the first paint needs.
// Its worker finds its script in the browser's cache, which is where a prefetch puts it.
const opening = `${chunk("hero")
  .filter((path) => path !== client)
  .map((path) => `<link rel="modulepreload" href="${path}" fetchpriority="low">`)
  .join("")}<link rel="prefetch" href="${stage}">`;
const scripts = (first = "") => `${styles}${js}<link rel="modulepreload" href="${client}">${first}<script type="module" src="${client}" onerror="document.documentElement.classList.remove('js')"></script>`;
const page = (o: Omit<Shell, "version">) => emit(`${o.path}index.html`, shell({ ...o, version: asset }));
page({ path: "/", share: share("home"), title: "FrankenAlignment · Keep control of an AI smarter than you", body: home(still), nav: homeNav, head: scripts(opening) });
page({
  path: "/lab/",
  share: share("lab"),
  title: "The lab",
  description: "Try every part of FrankenAlignment by hand: read a model’s thoughts, vote on what it may do, change an approved order, stop it and load an earlier save. The project’s own code decides, in your browser.",
  body: lab(still),
  nav: labNav,
  head: scripts(),
  solid: true,
});
page({
  path: "/ideas/",
  share: share("ideas"),
  title: `The ${ideas.length} founding ideas`,
  description: `Every idea FrankenAlignment took from Jeffrey Emanuel’s two essays on controlling and inspecting AI models, and the rules, hypotheses and tasks that carry it now.`,
  body: ideasPage(still("idea")),
  head: styles,
  solid: true,
});
emit("404.html", shell({ path: "/404/", share: share("home"), title: "Page not found", body: missing, head: styles, solid: true, version: asset }));

/* ---------- Files ---------- */
cpSync(join(root, "static"), out, { recursive: true, filter: (file) => extname(file) !== ".css" });
cpSync(join(root, "media"), join(out, "media"), { recursive: true });
for (const pkg of ["inter", "jetbrains-mono"]) emit(`fonts/${pkg}-license.txt`, readFileSync(join(root, "node_modules/@fontsource-variable", pkg, "LICENSE")));
emit(
  "sitemap.xml",
  `<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${["/", "/lab/", "/ideas/"].map((p) => `<url><loc>${origin}${p}</loc></url>`).join("")}</urlset>`,
);
emit("robots.txt", `User-agent: *\nAllow: /\nSitemap: ${origin}/sitemap.xml\n`);
emit(
  "_headers",
  `/*
  X-Content-Type-Options: nosniff
  X-Frame-Options: DENY
  Referrer-Policy: strict-origin-when-cross-origin
/assets/*
  Cache-Control: public, max-age=31536000, immutable
/fonts/*
  Cache-Control: public, max-age=31536000, immutable
/media/*
  Cache-Control: public, max-age=31536000, immutable
`,
);
console.log(`Built the site. Its figures run the reference crate at ${engine.commit.slice(0, 12)}.`);
