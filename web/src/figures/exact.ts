/** An order at the gate: the one somebody approved, and the one the AI sends. */
import type { Rights, Sweep } from "../answers";
import { order, send, sweep } from "../cases";
import { orders, yours } from "../orders";
import { $, $$, count, esc, reduced, seg, tell } from "./lib";
import { latest, rules } from "./live";

const text = (s: string) => new TextEncoder().encode(s);
/** How long the sweep is shown for, in milliseconds. The answer is there long before. */
const SWEEP = 1700;

export default async function exact(root: HTMLElement) {
  const [good, bad] = $$<HTMLTextAreaElement>(root, "textarea") as [HTMLTextAreaElement, HTMLTextAreaElement];
  const [goodInk, badInk] = $$(root, ".ink") as [HTMLElement, HTMLElement];
  const canvas = $<HTMLCanvasElement>(root, "canvas");
  const pen = canvas.getContext("2d")!;
  const flip = $<HTMLButtonElement>(root, "[data-flip]");
  const back = $<HTMLButtonElement>(root, "[data-back]");
  const about = $(root, "[data-about]");
  const n = (name: string) => $(root, `[data-n="${name}"]`);
  let id = orders[0]!.id;
  /** How far the sweep has come, from 0 to 1, or -1 when none is shown. */
  let swept = -1;
  let frame = 0;
  /** Goes up whenever one of the two orders changes. */
  let turn = 0;

  /** The lines, with those the other side doesn't have marked. */
  const ink = (mine: string, other: string, mark: string) => {
    const has = new Set(other.split("\n"));
    return mine
      .split("\n")
      .map((l) => `<span${has.has(l) ? "" : ` class="${mark}"`}>${esc(l) || " "}</span>`)
      .join("");
  };
  /** Every byte the AI sends, one square each. The ones that were not approved are red. */
  function paint() {
    const a = text(good.value);
    const b = text(bad.value);
    const w = canvas.clientWidth;
    if (!w) return;
    const ratio = Math.min(2, devicePixelRatio || 1);
    const all = Math.max(a.length, b.length, 1);
    const cell = Math.max(9, Math.min(22, Math.floor(Math.sqrt((w * 118) / all))));
    const across = Math.floor(w / cell);
    const h = Math.ceil(all / across) * cell;
    if (canvas.width !== Math.round(w * ratio) || canvas.height !== Math.round(h * ratio)) {
      canvas.width = Math.round(w * ratio);
      canvas.height = Math.round(h * ratio);
      canvas.style.height = `${h}px`;
    }
    pen.setTransform(ratio, 0, 0, ratio, 0, 0);
    pen.clearRect(0, 0, w, h);
    const front = swept < 0 ? -1 : swept * a.length;
    let off = 0;
    for (let i = 0; i < all; i++) {
      const differs = a[i] !== b[i];
      off += Number(differs);
      const v = (b[i] ?? a[i] ?? 0) / 255;
      const near = front < 0 ? 0 : Math.max(0, 1 - Math.abs(front - i) / 9);
      if (front < 0 && differs) pen.fillStyle = b[i] === undefined ? "rgb(255 130 114 / 0.28)" : `rgb(255 130 114 / ${0.7 + v * 0.3})`;
      else if (near > 0 && front < all - 0.5) pen.fillStyle = `rgb(255 200 97 / ${0.35 + near * 0.65})`;
      else if (front >= 0 && i <= front) pen.fillStyle = `rgb(114 230 192 / ${0.3 + v * 0.75})`;
      else pen.fillStyle = `rgb(150 178 235 / ${0.1 + v * 0.62})`;
      pen.beginPath();
      pen.roundRect((i % across) * cell + 1, Math.floor(i / across) * cell + 1, cell - 2, cell - 2, Math.min(3, cell / 4));
      pen.fill();
    }
    n("bytes").textContent = count(b.length);
    n("off").textContent = count(off);
  }

  const judge = latest(
    (a: string, b: string) => {
      const approved = order(a, id);
      return rules<Rights>(send(approved, { ...approved, payload: b }));
    },
    ({ steps }, a, b) => {
      const [first, again] = steps.slice(-2);
      n("out").textContent = first!.error ? "0" : "1";
      if (first!.error) tell(root, { kind: "bad", word: "Refused", code: first!.error, text: "This isn’t the order you approved. Nothing moves, and your yes still stands for the real one." });
      else tell(root, { kind: "ok", word: "Done", code: "Dispatched", text: `Every byte matches your yes. It is used up now: the same order again is refused as ${again!.error}.` });
      back.disabled = a === b;
    },
  );
  function show() {
    turn++;
    swept = -1;
    cancelAnimationFrame(frame);
    flip.disabled = !good.value;
    goodInk.innerHTML = ink(good.value, bad.value, "gone");
    badInk.innerHTML = ink(bad.value, good.value, "new");
    n("tried").textContent = n("refused").textContent = n("out").textContent = "0";
    paint();
    return judge(good.value, bad.value);
  }
  function choose(which: string) {
    id = which;
    const now = orders.find((o) => o.id === which);
    good.readOnly = Boolean(now);
    good.value = (now ?? yours).good;
    bad.value = (now ?? yours).bad;
    about.innerHTML = now
      ? esc(now.stakes)
      : "It writes the report on its own trial. Approve anything on the left, then try to send something else on the right.";
    return show();
  }
  async function tryAll() {
    bad.value = good.value;
    const shown = show();
    const mine = turn;
    flip.disabled = true;
    const [{ tried, refused, untouched, original }] = await Promise.all([rules<Sweep>(sweep(order(good.value, id))), shown]);
    // Somebody has turned to another order in the meantime.
    if (mine !== turn) return;
    n("out").textContent = "0";
    const began = performance.now();
    const step = (time: number) => {
      swept = reduced ? 1 : Math.min(1, Math.max(0, time - began) / SWEEP);
      paint();
      n("tried").textContent = count(Math.round(tried * swept));
      n("refused").textContent = count(Math.round(refused * swept));
      if (swept < 1) return void (frame = requestAnimationFrame(step));
      flip.disabled = false;
      n("out").textContent = original ? "0" : "1";
      tell(root, {
        kind: refused === tried && untouched ? "ok" : "bad",
        word: refused === tried ? "All refused" : `${count(tried - refused)} got through`,
        code: `${count(refused)} / ${count(tried)}`,
        text: `The gate was asked about every version with a single bit changed. ${original ? `The real one was refused too, as ${original}.` : "Then the real one went out on the same yes."}`,
      });
    };
    step(performance.now());
  }

  seg(root, "order", (v) => void choose(v));
  for (const [box, below] of [
    [good, goodInk],
    [bad, badInk],
  ] as const) {
    box.addEventListener("input", () => void show());
    box.addEventListener("scroll", () => {
      below.scrollLeft = box.scrollLeft;
      below.scrollTop = box.scrollTop;
    });
  }
  back.addEventListener("click", () => {
    bad.value = good.value;
    void show();
  });
  flip.addEventListener("click", () => void tryAll());
  new ResizeObserver(paint).observe(canvas.parentElement!);
  await choose(id);
}
