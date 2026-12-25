/** Builds the site into out/. */
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { alt, cards } from "./cards";
import { ideas, recorded } from "./facts";
import { home, homeNav } from "./home";
import { ideasPage, missing } from "./ideas";
import { origin, shell, type Shell } from "./layout";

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

/* ---------- Scripts ---------- */
// Each module in src/figures/ runs the figure of the same name and loads when that figure comes near.
const figureDir = join(root, "src/figures");
const names = readdirSync(figureDir)
  .filter((f) => f.endsWith(".ts") && f !== "lib.ts")
  .map((f) => f.slice(0, -3))
  .sort();
const figures = `export const figures = {\n${names.map((n) => `  ${JSON.stringify(n)}: () => import(${JSON.stringify(join(figureDir, `${n}.ts`))}),`).join("\n")}\n};\n`;
const bundle = await Bun.build({
  plugins: [
    {
      name: "figures",
      setup(b) {
        b.onResolve({ filter: /^virtual:figures$/ }, () => ({ path: "virtual:figures", namespace: "figures" }));
        b.onLoad({ filter: /.*/, namespace: "figures" }, () => ({ contents: figures, loader: "js" }));
      },
    },
  ],
  entrypoints: [join(root, "src/client/home.ts")],
  target: "browser",
  format: "esm",
  splitting: true,
  minify: true,
  naming: { entry: "[name]-[hash].[ext]", chunk: "[name]-[hash].[ext]" },
});
if (!bundle.success) throw new AggregateError(bundle.logs, "The figures did not bundle");
let client = "";
for (const file of bundle.outputs) {
  const path = `/assets/${file.path.replace(/^\.?\//, "")}`;
  if (file.kind === "entry-point") client = path;
  emit(path, new Uint8Array(await file.arrayBuffer()));
}

/* ---------- Pages ---------- */
/** A page's share card, drawn by `bun run share`. */
function share(id: string): Shell["share"] {
  const path = `/media/share/${id}.jpg`;
  const file = join(root, path);
  // The check fails on a card without a hash, and says how to draw it.
  return { src: existsSync(file) ? `${path}?v=${hash(readFileSync(file))}` : path, alt: alt(cards.find((c) => c.id === id)!) };
}
/** A picture drawn by `bun run art`. */
function still(name: string) {
  const file = `/media/art/${name}.webp`;
  return `${file}?v=${hash(readFileSync(join(root, file)))}`;
}
// The class is set before the first paint, so that content waits for its entrance only where scripts run.
const js = `<script>document.documentElement.classList.add("js")</script>`;
const styles = `<link rel="stylesheet" href="${asset("/home.css")}"><link rel="stylesheet" href="${asset("/figures.css")}">`;
const scripts = `${js}${styles}<link rel="modulepreload" href="${client}"><script type="module" src="${client}" onerror="document.documentElement.classList.remove('js')"></script>`;
const page = (o: Omit<Shell, "version">) => emit(`${o.path}index.html`, shell({ ...o, version: asset }));
page({ path: "/", share: share("home"), title: "FrankenAlignment · Keep control of an AI smarter than you", body: home(still), nav: homeNav, head: scripts });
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
cpSync(join(root, "static"), out, { recursive: true });
cpSync(join(root, "media"), join(out, "media"), { recursive: true });
for (const [font, pkg, file] of [
  ["inter-latin", "inter", "inter-latin-opsz-normal"],
  ["mono-latin", "jetbrains-mono", "jetbrains-mono-latin-wght-normal"],
] as const) {
  const dir = join(root, "node_modules/@fontsource-variable", pkg);
  emit(`fonts/${font}.woff2`, readFileSync(join(dir, "files", `${file}.woff2`)));
  emit(`fonts/${pkg}-license.txt`, readFileSync(join(dir, "LICENSE")));
}
emit(
  "sitemap.xml",
  `<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${["/", "/ideas/"].map((p) => `<url><loc>${origin}${p}</loc></url>`).join("")}</urlset>`,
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
console.log(`Built the site. Its figures answer from ${recorded.questions} replies of the reference crate at ${recorded.commit.slice(0, 12)}.`);
