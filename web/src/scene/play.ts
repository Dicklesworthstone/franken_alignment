/** Keeps the opening's scene going. It runs on a thread of its own (client/stage.ts), or on the page's where a browser can't do that. */
import { stand, world, type Stop } from "./world";

export type World = Awaited<ReturnType<typeof world>>;
export type Kind = Parameters<World["send"]>[1];
/** What the scene has to say for itself. */
export type News =
  /** It is being drawn, or the browser has taken the graphics card back for a while. */
  | { live: boolean }
  /** There is no WebGL here. */
  | { failed: true }
  /** Where the rings' names stand, from the inside out, in CSS pixels. */
  | { names: [x: number, y: number][] };
/** What it can be told, at any time, also before it is built. */
export interface Play {
  /** The size of its box in CSS pixels, how many real ones to draw for each, whether it stands beside the words, and whether the rings show their names. */
  size(w: number, h: number, ratio: number, beside: boolean, names: boolean): void;
  send(stop: Stop, kind: Kind, door: boolean): void;
  show(on: boolean): void;
  look(x: number, y: number): void;
}

export function play(canvas: HTMLCanvasElement | OffscreenCanvas, rich: boolean, reduced: boolean, say: (news: News) => void): Play {
  let w: World | undefined;
  let size: Parameters<Play["size"]> | undefined;
  let order: Parameters<Play["send"]> | undefined;
  let shown = true;
  let frame = 0;
  let last = 0;
  /** The scene's own clock. It stops when the scene is off screen, and for people who asked for less motion. */
  let sway = 0;
  let told = "";

  function draw(now: number) {
    frame = 0;
    if (!w || !size) return;
    if (!reduced) sway += Math.min(50, now - last);
    last = now;
    const moving = w.draw(now, sway);
    if (size[4]) {
      const names = [0, 1, 2].map((i) => w!.anchor(i).map((n) => Math.round(n * 10) / 10) as [number, number]);
      // The camera drifts slowly. In most frames they are where they were.
      if (told !== (told = names.join())) say({ names });
    }
    if (moving || !reduced) wake();
  }
  const wake = () => {
    if (shown && w && size) frame ||= requestAnimationFrame(draw);
  };
  function fit() {
    if (!w || !size) return;
    const [x, y, ratio, beside] = size;
    w.resize(x, y, ratio, stand(x, y, beside));
    if (frame) cancelAnimationFrame(frame);
    draw(performance.now());
  }
  const go = () => {
    if (order) w?.send(...order, performance.now(), reduced);
    wake();
  };

  // The glow is a second pass over the picture, which is more than a phone should be asked for.
  world(canvas, rich).then(
    (built) => {
      w = built;
      last = performance.now();
      go();
      fit();
      say({ live: true });
      // Browsers take the graphics card back from pages they put aside. The still picture covers for it.
      canvas.addEventListener("webglcontextlost", () => say({ live: false }));
      canvas.addEventListener("webglcontextrestored", () => {
        say({ live: true });
        fit();
      });
    },
    () => say({ failed: true }),
  );
  return {
    size(...a) {
      size = a;
      fit();
    },
    send(...a) {
      order = a;
      go();
    },
    show(on) {
      shown = on;
      last = performance.now();
      wake();
    },
    look: (x, y) => w?.look(x, y),
  };
}
