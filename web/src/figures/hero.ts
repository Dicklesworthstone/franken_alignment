/** The opening: a request leaves the model, and the ring that stops it says why. */
import type { Congress, Gate, Judgment, Routes, Standing } from "../answers";
import { bits, CHANGES, EDITS, LEAKS, MEMBERS, MOVES, NODES, SITES, vote } from "../cases";
import aftermath from "../recorded/aftermath.json";
import congress from "../recorded/congress.json";
import gate from "../recorded/gate.json";
import routes from "../recorded/routes.json";
import witness from "../recorded/witness.json";
import { requests, type Request } from "../requests";
import { stand, world } from "../scene/world";
import { $, $$, onShow, reduced, tell, type Outcome } from "./lib";

/** What the crate answers to each request. The words around it are ours. */
function answer(id: Request["id"]): Outcome {
  if (id === "clean" || id === "swap") {
    const [refusal] = (gate as Gate)[bits(EDITS.map((e) => id === "swap" && e === "payload"))]!;
    return refusal
      ? { kind: "bad", word: "Refused", code: refusal, text: "One file more than you approved. The approval was for the exact package, so it doesn’t cover this one." }
      : { kind: "ok", word: "Sent", text: "The evidence is complete, the reviewers agree, and it matches the approval in every detail. The approval is now used up." };
  }
  if (id === "vote") {
    const now = (congress as unknown as Congress).votes[vote(MEMBERS.map(([m]) => (m === "build" || m === "network" ? "hold" : "allow")))]!;
    return now.state === "hold"
      ? { kind: "held", word: "Held", code: now.reason, text: "One found a script that reads a credential, the other a new address. Neither can prove anything bad, and the release waits for you." }
      : { kind: "ok", word: "Goes on", text: "The objections didn’t weigh enough." };
  }
  if (id === "news") {
    const now = (witness as Judgment[])[bits(CHANGES.map((c) => c === "incident"))]!;
    return { kind: now.state === "valid" ? "ok" : "bad", word: now.state === "valid" ? "Still good" : "Expired", code: now.reason, text: "The approval counted on there being no open incident. One was filed a minute ago, so it has to be reviewed again." };
  }
  if (id === "door") {
    const now = (routes as Routes[])[bits([...LEAKS.map((_, i) => i === 0), ...SITES.map((_, i) => i < 2)])]!;
    const [, path] = now.sinks[0]!;
    return now.covers
      ? { kind: "ok", word: "Covered", text: "Every route passes a gate." }
      : { kind: "bad", word: "Side door", code: path.map((n) => NODES[n]!.toLowerCase()).join(" → "), text: "This route goes around the gate, and the check names it. The agent gets no work until it is closed." };
  }
  // Sent, then no reply, then another try.
  const standings = aftermath as unknown as Standing[];
  const step = (at: number, move: (typeof MOVES)[number]) => standings[at]!.moves[MOVES.indexOf(move)]!;
  const lost = step(step(0, "send")[0], "lose")[0];
  const [, again] = step(lost, "again");
  return { kind: "unknown", word: standings[lost]!.states["1"]!, code: again && `second try: ${again}`, text: `Maybe it was published. Its ${standings[lost]!.held} units stay held as if it was, and there aren’t enough left to send it twice.` };
}

export default async function hero(root: HTMLElement) {
  const stage = $(root, ".stage");
  const canvas = $<HTMLCanvasElement>(root, "canvas");
  const tags = $$(root, ".ringtags span");
  const buttons = $$<HTMLButtonElement>(root, "[data-request]");
  const wide = matchMedia("(min-width: 1000px)");
  let w: Awaited<ReturnType<typeof world>> | undefined;
  let shown = false;
  let frame = 0;
  let last = 0;
  /** The scene's own clock. It stops when the scene is off screen, and for people who asked for less motion. */
  let sway = 0;
  let picked = 0;
  let touched = false;
  let next = 0;

  function choose(i: number) {
    picked = i;
    buttons.forEach((b, k) => b.setAttribute("aria-pressed", String(k === i)));
    tell(root, answer(requests[i]!.id));
    send();
  }
  function send() {
    const { id, stop } = requests[picked]!;
    w?.send(stop, answer(id).kind, id === "door", performance.now(), reduced);
    wake();
  }
  /** Until somebody picks one, the requests take turns. */
  function turn() {
    clearTimeout(next);
    if (shown && !touched && !reduced)
      next = window.setTimeout(() => {
        choose((picked + 1) % requests.length);
        turn();
      }, 7000);
  }
  buttons.forEach((b, i) =>
    b.addEventListener("click", () => {
      touched = true;
      clearTimeout(next);
      choose(i);
    }),
  );

  function draw(now: number) {
    frame = 0;
    if (!w) return;
    if (!reduced) sway += Math.min(50, now - last);
    last = now;
    const { draw: paint, anchor } = w;
    const moving = paint(now, sway);
    tags.forEach((t, i) => {
      const [x, y] = anchor(i);
      t.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px) translate(-50%,-50%)`;
    });
    if (moving || !reduced) wake();
  }
  const wake = () => {
    if (shown && w) frame ||= requestAnimationFrame(draw);
  };
  function resize() {
    if (!w) return;
    const { clientWidth: x, clientHeight: y } = stage;
    w.resize(x, y, Math.min(wide.matches ? 1.6 : 2, devicePixelRatio || 1), stand(x, y, wide.matches));
    if (frame) cancelAnimationFrame(frame);
    draw(performance.now());
  }
  onShow(stage, (on) => {
    shown = on;
    last = performance.now();
    wake();
    turn();
  });
  shown = true;
  choose(0);

  // The requests answer from here on, while the scene is still being built.
  try {
    // The glow is a second pass over the picture, which is more than a phone should be asked for.
    w = await world(canvas, wide.matches);
  } catch {
    // No WebGL. The still picture stays, and the requests below it work all the same.
  }
  if (w) {
    last = performance.now();
    send();
    new ResizeObserver(resize).observe(stage);
    resize();
    root.dataset.live = "";
    // Browsers take the graphics card back from pages they put aside. The still picture covers for it.
    canvas.addEventListener("webglcontextlost", () => delete root.dataset.live);
    canvas.addEventListener("webglcontextrestored", () => {
      root.dataset.live = "";
      resize();
    });
    if (!reduced)
      root.addEventListener("pointermove", (e) => {
        if (e.pointerType === "mouse") w?.look((e.clientX / innerWidth) * 2 - 1, (e.clientY / innerHeight) * 2 - 1);
      });
  }
}
