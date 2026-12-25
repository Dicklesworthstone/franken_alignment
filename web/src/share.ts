/**
 * Draws the share cards of src/cards.ts in Chrome: media/share/<id>.jpg at 1200x630, and <id>-x.jpg at 1200x600 for X.
 * The numbers on them come from the registries and from the engine, which is asked again each time.
 * Build again afterwards: the pages link to a card by the hash of its contents.
 */
import { mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import type { Sweep } from "./answers";
import { camera, launch } from "./art";
import { attacks } from "./attacks";
import { cards, type Card } from "./cards";
import { release, sweep } from "./cases";
import { Program } from "./engine";
import { agent, essays, ideas, lines, outside, syntheses } from "./facts";
import { chapters } from "./home";
import { escape, mark } from "./layout";
import { title } from "./parts";

if (!cards.some((c) => c.id === "ideas" && c.title.startsWith(`${ideas.length} `))) throw Error("The card counts the ideas wrong.");
const root = resolve(import.meta.dir, "..");
const into = join(root, "media/share");
mkdirSync(into, { recursive: true });
const font = async (name: string) => `url(data:font/woff2;base64,${Buffer.from(await Bun.file(join(root, "node_modules/@fontsource-variable", name)).arrayBuffer()).toString("base64")})`;
const sans = await font("inter/files/inter-latin-opsz-normal.woff2");
const mono = await font("jetbrains-mono/files/jetbrains-mono-latin-wght-normal.woff2");
const [GOLD, SKY, FREE, HELD] = ["#ffc861", "#8fd0ff", "#72e6c0", "#ff8272"];

const rules = await Program.load(readFileSync(join(root, "engine/dist/rules.wasm")));
const altered = rules.json<Sweep>(sweep(release(attacks[0]!.good)));
const n = (v: number) => v.toLocaleString("en-US");
const { caught, planted } = agent.results;
/** The row of numbers along the bottom. */
const tiles: Record<string, [value: string, label: string, color: string][]> = {
  home: [
    [`${caught}/${planted}`, "hijacked test runs stopped in time", HELD],
    [`${n(altered.refused)}/${n(altered.tried)}`, "altered releases refused", GOLD],
    [`${(lines / 1e6).toFixed(2)}M lines`, `of Rust, with ${outside} outside crates`, SKY],
  ],
  ideas: [
    [String(essays.control.length), "on control from outside", GOLD],
    [String(syntheses.length), "mechanisms woven from both", FREE],
    [String(essays.memory.length), "on a state you can save", SKY],
  ],
};

/** The threads of src/figures/loom.ts, drawn for a card. */
function loom(w: number, h: number) {
  const [left, middle, right] = [716, 931, 1146];
  const [top, bottom] = [66, h - 178];
  const spread = (i: number, count: number, from = top, to = bottom) => from + ((to - from) * i) / (count - 1);
  const at = new Map<string, [number, number]>();
  essays.control.forEach((i, k) => at.set(i.id, [left, spread(k, essays.control.length)]));
  essays.memory.forEach((i, k) => at.set(i.id, [right, spread(k, essays.memory.length)]));
  const threads: string[] = [];
  const used = new Set<string>();
  const nodes = syntheses.map((s, k) => {
    const y = spread(k, syntheses.length, top + 14, bottom - 14);
    for (const id of s.combines) {
      const from = at.get(id);
      if (!from) continue;
      used.add(id);
      const bend = (middle - from[0]) * 0.55;
      threads.push(`<path d="M${from[0]} ${from[1]}C${from[0] + bend} ${from[1]} ${middle - bend} ${y} ${middle} ${y}" stroke="url(#${from[0] === left ? "gold" : "sky"})"/>`);
    }
    return `<path d="M${middle} ${y - 15}l10 15-10 15-10-15z" fill="#fff"/><path d="M${middle} ${y - 24}l17 24-17 24-17-24z" fill="none" stroke="${FREE}" stroke-width="2" opacity=".75"/>`;
  });
  const dots = [...at].map(([id, [x, y]]) => `<circle cx="${x}" cy="${y}" r="${used.has(id) ? 6 : 3.6}" fill="${x === left ? GOLD : SKY}" opacity="${used.has(id) ? 1 : 0.5}"/>`);
  const fade = (id: string, color: string, a: number, b: number) => `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${a}" x2="${b}"><stop stop-color="${color}"/><stop offset="1" stop-color="#e9fff7"/></linearGradient>`;
  const drawing = `<g fill="none" stroke-width="2.4">${threads.join("")}</g>${dots.join("")}${nodes.join("")}`;
  return `<svg class="art" viewBox="0 0 ${w} ${h}"><defs>${fade("gold", GOLD, left, middle)}${fade("sky", SKY, right, middle)}<filter id="soft" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="9"/></filter></defs><g filter="url(#soft)" opacity=".95">${drawing}</g>${drawing}</svg>`;
}
/** The colors of the chapters, as one seam along the bottom. */
const STITCHES = 60;
const seam = Array.from({ length: STITCHES }, (_, i) => `<path d="m${i * 20 + 7} 15 6-12" stroke="${chapters[Math.floor((i / STITCHES) * chapters.length)]!.hue}"/>`).join("");

const html = (c: Card, art: string, h: number) => `<!doctype html><html><head><meta charset="utf-8"><style>
@font-face{font-family:Inter;src:${sans};font-weight:100 900}
@font-face{font-family:Mono;src:${mono};font-weight:100 800}
*{box-sizing:border-box;margin:0;padding:0}
body{position:relative;isolation:isolate;width:1200px;height:${h}px;overflow:hidden;background:#050813;font-family:Inter;font-optical-sizing:auto;color:#fff;-webkit-font-smoothing:antialiased}
.wash,.grid,.veil,.art{position:absolute;inset:0;width:100%;height:100%}
.wash{background:radial-gradient(620px 460px at 76% 42%,rgb(70 120 255/.34),transparent 72%),radial-gradient(560px 420px at 104% 96%,rgb(164 120 255/.3),transparent 70%),radial-gradient(640px 420px at 40% 118%,rgb(40 190 160/.17),transparent 70%),radial-gradient(520px 380px at -4% -8%,rgb(255 178 70/.13),transparent 70%)}
.grid{background:linear-gradient(rgb(160 190 255/.055) 1px,transparent 1px) 0 0/40px 40px,linear-gradient(90deg,rgb(160 190 255/.055) 1px,transparent 1px) 0 0/40px 40px;mask-image:radial-gradient(760px 520px at 74% 40%,#000,transparent)}
img.art{object-fit:cover;mix-blend-mode:screen}
.veil{background:linear-gradient(90deg,rgb(5 8 19/.9) 24%,rgb(5 8 19/.42) 47%,transparent 60%),linear-gradient(0deg,rgb(5 8 19/.85),transparent 32%)}
.ideas .veil{background:linear-gradient(0deg,rgb(5 8 19/.6),transparent 26%)}
.brand{position:absolute;left:56px;top:40px;display:flex;align-items:center;gap:13px;font-weight:800;font-size:31px;letter-spacing:-.035em}
.brand b{font-weight:800;color:${SKY}}
.mark{width:46px;height:46px}.ring{fill:none;stroke:${GOLD};stroke-width:2.6;stroke-linecap:round}.gem{fill:${SKY}}.facet{fill:none;stroke:#0a1a33;stroke-width:1.1}
.live{position:absolute;right:48px;top:44px;display:flex;align-items:center;gap:11px;padding:9px 18px 10px 15px;border:1.5px solid rgb(114 230 192/.55);border-radius:99px;background:rgb(8 30 30/.72);font:600 19px/1.2 Mono;color:${FREE}}
.live i{width:11px;height:11px;border-radius:50%;background:${FREE};box-shadow:0 0 14px ${FREE}}
.main{position:absolute;left:56px;top:${h === 600 ? 112 : 120}px;width:640px}
.eyebrow{margin-bottom:15px;font:500 18px/1.2 Mono;letter-spacing:.09em;text-transform:uppercase;color:#c5cde2}
h1{font-size:${h === 600 ? 92 : 97}px;font-weight:860;line-height:.92;letter-spacing:-.058em;text-wrap:balance}
h1 em{font-style:normal;color:transparent;background:linear-gradient(96deg,#e6f6ff,#a5dbff 36%,#7fb8ff 70%,#a99cff);background-clip:text;padding:0 .06em .12em 0;margin:0 -.06em -.12em 0;-webkit-box-decoration-break:clone;box-decoration-break:clone}
.tiles{position:absolute;left:48px;right:48px;bottom:42px;display:grid;grid-template-columns:repeat(3,1fr);gap:16px}
.tiles div{padding:15px 22px 17px;border:1.5px solid color-mix(in srgb,var(--k) 42%,transparent);border-radius:20px;background:linear-gradient(140deg,color-mix(in srgb,var(--k) 20%,transparent),transparent 70%),rgb(9 14 30/.74);backdrop-filter:blur(16px)}
.tiles b{display:block;font-size:44px;font-weight:840;line-height:1.05;letter-spacing:-.05em;color:var(--k)}
.tiles span{display:block;margin-top:3px;font-size:20px;font-weight:500;line-height:1.25;letter-spacing:-.015em;color:#dde4f5}
.seam{position:absolute;left:0;bottom:9px;width:1200px;height:18px;fill:none;stroke-width:3.4;stroke-linecap:round}
</style></head><body class="${c.id}"><div class="wash"></div><div class="grid"></div>${art}<div class="veil"></div><div class="brand">${mark}<span>Franken<b>Alignment</b></span></div>${c.id === "home" ? `<div class="live"><i></i>Runs live in your browser</div>` : ""}<div class="main"><div class="eyebrow">${escape(c.eyebrow)}</div><h1>${title(c.title)}</h1></div><div class="tiles">${tiles[c.id]!.map(([v, l, k]) => `<div style="--k:${k}"><b>${v}</b><span>${escape(l)}</span></div>`).join("")}</div><svg class="seam" viewBox="0 0 1200 18">${seam}</svg></body></html>`;

const browser = await launch();
try {
  const { opening } = await camera(browser);
  const easel = await browser.newPage();
  for (const c of cards)
    for (const [suffix, h] of [["", 630], ["-x", 600]] as const) {
      await easel.setViewportSize({ width: 1200, height: h });
      const art = c.id === "home" ? `<img class="art" src="${await opening({ w: 2400, h: h * 2, view: { at: [0.47, 0.17], away: 25.5 } })}" alt="">` : loom(1200, h);
      await easel.setContent(html(c, art, h), { waitUntil: "load" });
      await easel.evaluate(async () => {
        await document.fonts.ready;
      });
      const path = join(into, `${c.id}${suffix}.jpg`);
      writeFileSync(path, await easel.screenshot({ type: "jpeg", quality: 90 }));
      console.log(`${c.id}${suffix}.jpg ${Math.round(statSync(path).size / 1024)} KB`);
    }
} finally {
  await browser.close();
}
