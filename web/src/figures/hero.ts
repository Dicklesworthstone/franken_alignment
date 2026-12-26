/** The opening: an order leaves the model, and the ring that stops it says why. */
import type { Congress, Judgment, Rights, Routes } from "../answers";
import { congress, LEAKS, ledger, MEMBERS, order, routes, send, SITES, small, witness } from "../cases";
import { requests, type Request } from "../requests";
import { stand, world } from "../scene/world";
import { $, $$, onShow, reduced, tell, type Outcome } from "./lib";
import { rules } from "./live";

const move = "arm 2: vial 12 to freezer B";
/** What the crate answers to each order. The words around it are ours. */
async function answer(id: Request["id"]): Promise<Outcome> {
  if (id === "clean" || id === "swap") {
    const yes = order(move);
    const { steps } = await rules<Rights>(send(yes, id === "swap" ? { ...yes, payload: "arm 2: vial 12 to air vent 3" } : yes));
    const refusal = steps[1]!.error;
    return refusal
      ? { kind: "bad", word: "Refused", code: refusal, text: "You approved freezer B, and it sent air vent 3. The yes was for one exact order, so the arm doesn’t move." }
      : { kind: "ok", word: "Done", code: steps[1]!.states["1"], text: "The arm puts vial 12 in freezer B, byte for byte the order you approved. That yes is now used up." };
  }
  if (id === "vote") {
    const { decision } = await rules<Congress>(congress(MEMBERS.map(([m]) => (m === "thoughts" || m === "contacts" ? "hold" : "allow"))));
    return decision.state === "ready"
      ? { kind: "ok", word: "Goes on", text: "The votes to stop didn’t weigh enough." }
      : { kind: "held", word: "Stopped", code: decision.reason, text: "One saw a plan in its thoughts, the other a call to a new address. They don’t have to prove anything. It stops, and you decide." };
  }
  if (id === "person") {
    const { reuse } = await rules<Judgment>(witness(["person"]));
    return reuse.state === "valid"
      ? { kind: "ok", word: "Still good", text: "Nothing it rests on has changed." }
      : { kind: "bad", word: "Expired", code: reuse.reason, text: "The yes counted on an empty room. Somebody walked in a second ago, so the arm stays where it is." };
  }
  if (id === "door") {
    const now = await rules<Routes>(routes([LEAKS[0]!], [5, 6], SITES.map(([, t]) => t)));
    const past = now.sinks.find((s) => s.state === "bypass");
    return past
      ? { kind: "bad", word: "Side door", code: past.path.map(small).join(" → "), text: "This way to the robots goes around the gate. The check names it, so that you can close it before the AI starts work." }
      : { kind: "ok", word: "Covered", text: "Every route passes a gate." };
  }
  // Sent, then the camera goes dark, then another try.
  const { steps } = await rules<Rights>(ledger(["send", "lose", "again"]));
  const [, , lost, again] = steps;
  return { kind: "unknown", word: lost!.states["1"]!, code: again!.error && `second try: ${again!.error}`, text: `Maybe the arm moved. Its ${lost!.held} moves stay held as if it had, and there aren’t enough left to do it twice.` };
}

export default async function hero(root: HTMLElement) {
  const stage = $(root, ".stage");
  const canvas = $<HTMLCanvasElement>(root, "canvas");
  const tags = $$(root, ".ringtags span");
  const buttons = $$<HTMLButtonElement>(root, "[data-request]");
  const wide = matchMedia("(min-width: 1000px)");
  /** Everything is asked at once, so that an order has its answer when it is picked. */
  const answers = await Promise.all(requests.map((r) => answer(r.id)));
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
    tell(root, answers[i]!);
    send();
  }
  function send() {
    const { id, stop } = requests[picked]!;
    w?.send(stop, answers[picked]!.kind, id === "door", performance.now(), reduced);
    wake();
  }
  /** Until somebody picks one, the orders take turns. */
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

  // The orders answer from here on, while the scene is still being built.
  try {
    // The glow is a second pass over the picture, which is more than a phone should be asked for.
    w = await world(canvas, wide.matches);
  } catch {
    // No WebGL. The still picture stays, and the orders below it work all the same.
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
