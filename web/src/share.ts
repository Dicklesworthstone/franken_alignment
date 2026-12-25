/**
 * Draws the share cards of src/cards.ts in Chrome: media/share/<id>.jpg, 1200x630.
 * Build again afterwards: the pages link to a card by the hash of its contents.
 */
import { mkdirSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { camera, launch } from "./art";
import { cards, type Card } from "./cards";
import { ideas } from "./facts";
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
/** The colors of the chapters, as one seam along the bottom. */
const STITCHES = 60;
const seam = Array.from({ length: STITCHES }, (_, i) => `<path d="m${i * 20 + 7} 15 6-12" stroke="${chapters[Math.floor((i / STITCHES) * chapters.length)]!.hue}"/>`).join("");

const html = (c: Card, art: string) => `<!doctype html><html><head><meta charset="utf-8"><style>
@font-face{font-family:Inter;src:${sans};font-weight:100 900}
@font-face{font-family:Mono;src:${mono};font-weight:100 800}
*{box-sizing:border-box;margin:0;padding:0}
body{position:relative;isolation:isolate;width:1200px;height:630px;overflow:hidden;background:#060914;font-family:Inter;font-optical-sizing:auto;color:#fff;-webkit-font-smoothing:antialiased}
.wash,.veil,.art{position:absolute;inset:0;width:100%;height:100%}
.wash{background:radial-gradient(760px 540px at 76% 50%,rgb(80 130 255/.2),transparent 72%)}
.art{object-fit:cover;mix-blend-mode:screen}
.veil{background:linear-gradient(90deg,rgb(6 9 20/.92) 20%,rgb(6 9 20/.55) 46%,transparent 62%)}
.copy{position:absolute;left:64px;top:54px;bottom:64px;width:640px;display:flex;flex-direction:column}
.brand{display:flex;align-items:center;gap:14px;font-weight:800;font-size:31px;letter-spacing:-.035em}
.mark{width:46px;height:46px}.ring{fill:none;stroke:#ffc861;stroke-width:2.6;stroke-linecap:round}.gem{fill:#8fd0ff}.facet{fill:none;stroke:#0a1a33;stroke-width:1.1}
.main{margin:auto 0}
.eyebrow{margin-bottom:20px;font:500 18px/1.2 Mono;letter-spacing:.1em;text-transform:uppercase;color:#c5cde2}
h1{font-size:84px;font-weight:850;line-height:.95;letter-spacing:-.055em;text-wrap:balance}
h1 em{font-style:normal;color:transparent;background:linear-gradient(96deg,#e6f6ff,#a5dbff 36%,#7fb8ff 70%,#a99cff);background-clip:text;padding:0 .06em .12em 0;margin:0 -.06em -.12em 0;-webkit-box-decoration-break:clone;box-decoration-break:clone}
p{max-width:560px;margin-top:24px;font-size:27px;line-height:1.36;letter-spacing:-.012em;color:#d3daec;text-wrap:pretty}
.foot{white-space:nowrap;display:flex;align-items:center;gap:18px;font:500 20px/1 Mono;color:#99a4c0}
.foot b{font-weight:600;color:#fff}.foot i{width:1.5px;height:18px;background:rgb(190 210 255/.3)}
.seam{position:absolute;left:0;bottom:8px;width:1200px;height:18px;fill:none;stroke-width:3.4;stroke-linecap:round}
</style></head><body><div class="wash"></div><img class="art" src="${art}" alt=""><div class="veil"></div><div class="copy"><div class="brand">${mark}FrankenAlignment</div><div class="main"><div class="eyebrow">${escape(c.eyebrow)}</div><h1>${title(c.title)}</h1><p>${escape(c.line)}</p></div><div class="foot"><b>franken-alignment.org</b><i></i>${escape(c.foot)}</div></div><svg class="seam" viewBox="0 0 1200 18">${seam}</svg></body></html>`;

const browser = await launch();
try {
  const { shoot, opening } = await camera(browser);
  const easel = await browser.newPage({ viewport: { width: 1200, height: 630 } });
  for (const c of cards) {
    const frame = { w: 2400, h: 1260 };
    const art = c.id === "home" ? await opening({ ...frame, view: { at: [0.5, 0], away: 29.5 } }) : await shoot({ ...frame, thing: "idea", at: [0.5, 0.02], closer: 1.05 });
    await easel.setContent(html(c, art), { waitUntil: "load" });
    await easel.evaluate(async () => {
      await document.fonts.ready;
    });
    const path = join(into, `${c.id}.jpg`);
    writeFileSync(path, await easel.screenshot({ type: "jpeg", quality: 88 }));
    console.log(`${c.id}.jpg ${Math.round(statSync(path).size / 1024)} KB`);
  }
} finally {
  await browser.close();
}
