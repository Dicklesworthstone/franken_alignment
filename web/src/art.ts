/**
 * Renders the pictures in media/art/ in Chrome: one object of src/scene/objects.ts for each chapter that has
 * one, and the opening, whose picture stands in until its scene has loaded.
 *
 *   bun run art              # every picture
 *   bun run art gate hero    # some of them
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium, type Browser } from "playwright-core";
import { POSES, type Thing } from "./scene/objects";
import type { Moment, Shot } from "./scene/studio";
import { stand } from "./scene/world";

const root = resolve(import.meta.dir, "..");
/** Makes Chrome use the graphics card without a window. */
export const gpu = ["--enable-gpu", "--ignore-gpu-blocklist", ...(process.platform === "darwin" ? ["--use-gl=angle", "--use-angle=metal"] : [])];
/** Chrome, or whatever CHROME names. */
export const chrome = process.env.CHROME ? { executablePath: process.env.CHROME } : { channel: "chrome" };
export const launch = () => chromium.launch({ ...chrome, args: gpu });

export async function camera(browser: Browser) {
  const bundle = await Bun.build({ entrypoints: [join(root, "src/scene/studio.ts")], target: "browser", format: "esm", minify: true });
  if (!bundle.success) throw new AggregateError(bundle.logs, "The studio did not bundle");
  const page = await browser.newPage();
  page.on("pageerror", (e) => console.error(e.message));
  page.on("console", (m) => m.type() === "error" && console.error(m.text()));
  await page.setContent("<!doctype html><title>Studio</title>");
  await page.addScriptTag({ content: await bundle.outputs[0]!.text(), type: "module" });
  await page.waitForSelector("html[data-ready]", { state: "attached" });
  return {
    /** A PNG on black, as a data address. */
    shoot: (shot: Shot) => page.evaluate((s) => window.shoot(s), shot),
    opening: (moment: Moment) => page.evaluate((m) => window.opening(m), moment),
    /** The same picture made smaller, as WebP. */
    webp: async (png: string, w: number, h: number, quality: number) => {
      const data = await page.evaluate(
        async ([src, w, h, q]) => {
          const img = new Image();
          img.src = src;
          await img.decode();
          const c = Object.assign(document.createElement("canvas"), { width: w, height: h });
          const pen = c.getContext("2d")!;
          pen.imageSmoothingQuality = "high";
          pen.drawImage(img, 0, 0, w, h);
          return c.toDataURL("image/webp", q).split(",")[1]!;
        },
        [png, w, h, quality] as const,
      );
      return Buffer.from(data, "base64");
    },
  };
}

/** The opening's stills: beside the words on a wide screen, and by itself on a phone. */
const STILLS = { hero: [1600, 780, true, 0.84], "hero-tall": [1100, 1000, false, 0.82] } as const;

if (import.meta.main) {
  const into = join(root, "media/art");
  mkdirSync(into, { recursive: true });
  const asked = process.argv.slice(2);
  const wanted = <T extends string>(names: T[]) => names.filter((n) => !asked.length || asked.includes(n));
  const browser = await launch();
  try {
    const { shoot, opening, webp } = await camera(browser);
    const save = async (name: string, png: string, w: number, h: number, quality: number) => {
      const data = await webp(png, w, h, quality);
      writeFileSync(join(into, `${name}.webp`), data);
      console.log(name, `${Math.round(data.length / 1024)} KB`);
    };
    for (const name of wanted(Object.keys(POSES) as Thing[])) await save(name, await shoot({ thing: name, w: 2200, h: 1800 }), 1100, 900, 0.82);
    for (const name of wanted(Object.keys(STILLS) as (keyof typeof STILLS)[])) {
      const [w, h, beside, quality] = STILLS[name];
      await save(name, await opening({ w: w * 2, h: h * 2, view: stand(w, h, beside) }), w, h, quality);
    }
  } finally {
    await browser.close();
  }
}
