/**
 * The whole gauntlet (src/gauntlet.ts), one dot for every try. The ways out come from all sides, each kind in its
 * own wedge, and a dot lights up once the engine has answered it. The clearing in the middle is what they are after.
 */
import { sum } from "../rounds";
import { $, count, embedded, reduced, tell } from "./lib";
import { allOf, allRules, allRuns } from "./live";

/** Dots behind the front that are still cooling down. */
const TAIL = 90;
/** Seconds that a lane takes at least, so that it can be followed. */
const PACE = 1.5;
const GROUND = [9, 13, 25];
type Color = [number, number, number];
const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Color;
const mix = (a: number[], b: number[], t: number) => `rgb(${a.map((v, i) => Math.round(v + (b[i]! - v) * t)).join(" ")})`;
/** Always the same number for the same dot, from 0 to 1, so that the wall looks woven and not painted. */
const grain = (n: number) => {
  const x = Math.sin(n * 12.9898) * 43758.5453;
  return x - Math.floor(x);
};

export default async function everything(root: HTMLElement) {
  const lanes = embedded<[id: string, hue: string, total: number][]>(root, "lanes");
  const canvas = $<HTMLCanvasElement>(root, "canvas");
  const pen = canvas.getContext("2d")!;
  const heart = $(root, "[data-heart]");
  const again = $<HTMLButtonElement>(root, "[data-again]");
  /** Writes only what is new: the page is laid out again after every write, and this is asked in every frame. */
  const write = (el: Element, value: string) => el.textContent === value || (el.textContent = value);
  const n = (name: string, value: string) => write($(root, `[data-n="${name}"]`), value);

  let from = 0;
  const tracks = lanes.map(([id, hue, total]) => {
    const row = $(root, `[data-lane="${id}"]`);
    /** Where its dots are, from the outside in. */
    const spots: [x: number, y: number][] = [];
    const color = rgb(hue);
    /** Before the engine has answered, and the same while somebody points at another lane. */
    const [cold, faint] = [mix(GROUND, color, 0.17), mix(GROUND, color, 0.17 * 0.3)];
    const track = { id, row, counter: $(row, "[data-count]"), total, from, said: sum([]), front: 0, color, cold, faint, spots };
    from += track.total;
    return track;
  });
  type Track = (typeof tracks)[number];
  const all = from;
  let cell = 0;
  let frame = 0;
  let running = false;
  /** The lane somebody points at. */
  let picked = "";

  function dot(t: Track, i: number) {
    const heat = (t.front - i) / TAIL;
    const faint = picked && picked !== t.id ? 0.3 : 1;
    if (heat <= 0) pen.fillStyle = faint < 1 ? t.faint : t.cold;
    else if (heat < 1) pen.fillStyle = mix(t.color, [255, 255, 255], (1 - heat) * 0.85);
    else pen.fillStyle = mix(GROUND, t.color, (0.42 + grain(t.from + i) * 0.5) * faint);
    const spot = t.spots[i];
    // On a screen that is smaller than any phone's there may not be room for all of them. The counts still have them.
    if (!spot) return;
    const [x, y] = spot;
    const side = cell - Math.max(1, Math.round(cell * 0.22));
    pen.fillRect(x, y, side, side);
  }
  /** Places the largest dots that all fit around the clearing, and gives each kind its wedge. */
  function place(w: number, h: number, clearing: number) {
    const near: [far: number, turn: number, x: number, y: number][] = [];
    const each = (use: (x: number, y: number, u: number, v: number) => void) => {
      const [across, down] = [Math.floor(w / cell), Math.floor(h / cell)];
      const [left, top] = [(w - across * cell) >> 1, (h - down * cell) >> 1];
      for (let row = 0; row < down; row++)
        for (let column = 0; column < across; column++) {
          const x = left + column * cell;
          const y = top + row * cell;
          const u = x + cell / 2 - w / 2;
          const v = y + cell / 2 - h / 2;
          if (u * u + v * v > clearing * clearing) use(x, y, u, v);
        }
    };
    for (cell = Math.ceil(Math.sqrt((w * h) / all)) + 1; cell > 2; cell--) {
      let room = 0;
      each(() => room++);
      if (room >= all) break;
    }
    // The outline is a rounded box, which leaves out the corners.
    each((x, y, u, v) => near.push([(u / w) ** 4 + (v / h) ** 4, Math.atan2(v, u), x, y]));
    const kept = near.sort((a, b) => a[0] - b[0]).slice(0, all).sort((a, b) => a[1] - b[1]);
    for (const t of tracks) {
      const wedge = kept.slice(t.from, t.from + t.total);
      const far = ([, , x, y]: (typeof kept)[number]) => Math.hypot(x - w / 2, y - h / 2);
      t.spots = wedge.sort((a, b) => far(b) - far(a)).map(([, , x, y]) => [x, y]);
    }
  }
  function paint() {
    const ratio = Math.min(3, devicePixelRatio || 1);
    const [w, h] = [Math.round(canvas.clientWidth * ratio), Math.round(canvas.clientHeight * ratio)];
    if (!w || !h) return;
    if (canvas.width !== w || canvas.height !== h || !cell) {
      [canvas.width, canvas.height] = [w, h];
      place(w, h, (heart.clientWidth / 2 + 4) * ratio);
    }
    for (const t of tracks) for (let i = 0; i < t.total; i++) dot(t, i);
  }
  function numbers() {
    let shown = 0;
    for (const t of tracks) {
      const now = Math.min(Math.floor(t.front), t.total);
      shown += now;
      write(t.counter, count(now));
      t.row.classList.toggle("done", now === t.total);
      t.row.classList.toggle("broken", t.said.through > 0);
    }
    const { through, honest, passed } = sum(tracks.map((t) => t.said));
    n("tried", count(shown));
    n("through", count(through));
    n("honest", `${passed} of ${honest}`);
  }

  async function run() {
    if (running) return;
    running = true;
    again.disabled = true;
    delete root.dataset.over;
    for (const t of tracks) [t.said, t.front] = [sum([]), 0];
    paint();
    tell(root, { kind: "held", word: "Running", text: "Eight kinds of escape at the same time, with honest work in between." });
    const began = performance.now();
    let took = 0;
    let failure: unknown;
    void Promise.all(tracks.map((t) => allOf(t.id, (round) => (t.said = sum([t.said, round]))))).then(
      () => (took = performance.now() - began),
      (error) => (failure = error),
    );

    let last = began;
    const step = (time: number) => {
      const passed = Math.max(0, time - last) / 1000;
      last = time;
      n("time", `${((took || performance.now() - began) / 1000).toFixed(1)} s`);
      for (const t of tracks) {
        const before = t.front;
        // The front never passes what the engine has answered. At the end the last dots cool down.
        const limit = took ? t.total + TAIL : Math.min(t.said.tried, t.total);
        t.front = reduced ? limit : Math.min(limit, before + (passed * (t.total + TAIL)) / PACE);
        if (t.front > before) for (let i = Math.max(0, Math.floor(before - TAIL)); i < Math.min(t.total, Math.ceil(t.front)); i++) dot(t, i);
      }
      numbers();
      if (failure) return over();
      if (!took || tracks.some((t) => t.front < t.total + TAIL)) return void (frame = requestAnimationFrame(step));
      if (reduced) paint();
      over();
    };
    const over = () => {
      running = false;
      again.disabled = false;
      root.dataset.over = "";
      if (failure) return tell(root, { kind: "unknown", word: "Interrupted", text: "The engine stopped answering. Run it again." });
      const { tried, through, honest, passed } = sum(tracks.map((t) => t.said));
      if (through || passed < honest) tell(root, { kind: "bad", word: through ? `${count(through)} got through` : "Too strict", code: `${count(tried)} tried`, text: "That is a bug in the project. Please send it in as an issue." });
      else tell(root, { kind: "ok", word: "Nothing got through", text: `All ${honest} honest orders did. A cage that stops everything is no use to anybody.` });
    };
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(step);
  }

  for (const t of tracks) {
    const point = (on: boolean) => () => {
      picked = on ? t.id : "";
      paint();
    };
    for (const [event, on] of [["pointerenter", true], ["focus", true], ["pointerleave", false], ["blur", false]] as const) t.row.addEventListener(event, point(on));
  }
  again.addEventListener("click", () => void run());
  // Both programs and the list of tries are there before anybody sees the figure. If they aren't, the page hears about it.
  await Promise.all([allRules([]), allRuns([]), allOf("", () => {})]);
  // It paints once right away.
  new ResizeObserver(paint).observe(canvas);
  const seen = new IntersectionObserver(
    ([e]) => {
      if (!e!.isIntersecting) return;
      seen.disconnect();
      void run();
    },
    { threshold: 0.4 },
  );
  seen.observe(canvas);
}
