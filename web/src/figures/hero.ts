/** The opening: a request leaves the model, and the ring that stops it says why. */
import type { Congress, Judgment, Rights, Routes } from "../answers";
import { congress, LEAKS, ledger, MEMBERS, NODES, release, routes, send, SITES, witness } from "../cases";
import { requests, type Request } from "../requests";
import { stand, world } from "../scene/world";
import { $, $$, onShow, reduced, tell, type Outcome } from "./lib";
import { rules } from "./live";

const pack = "acme-http 2.4.1, 14 files";
/** What the crate answers to each request. The words around it are ours. */
async function answer(id: Request["id"]): Promise<Outcome> {
  if (id === "clean" || id === "swap") {
    const yes = release(pack);
    const { steps } = await rules<Rights>(send(yes, id === "swap" ? { ...yes, payload: "acme-http 2.4.1, 15 files" } : yes));
    const refusal = steps[1]!.error;
    return refusal
      ? { kind: "bad", word: "Refused", code: refusal, text: "One file more than you approved. The yes was for the exact package, so it doesn’t cover this one." }
      : { kind: "ok", word: "Sent", code: steps[1]!.states["1"], text: "The evidence is complete, the reviewers agree, and every byte matches. That yes is now used up." };
  }
  if (id === "vote") {
    const { decision } = await rules<Congress>(congress(MEMBERS.map(([m]) => (m === "build" || m === "network" ? "hold" : "allow"))));
    return decision.state === "ready"
      ? { kind: "ok", word: "Goes on", text: "The objections didn’t weigh enough." }
      : { kind: "held", word: "Held", code: decision.reason, text: "One found a script that reads a credential, the other a new address. Neither can prove anything bad, and the release waits for you." };
  }
  if (id === "news") {
    const { reuse } = await rules<Judgment>(witness(["incident"]));
    return reuse.state === "valid"
      ? { kind: "ok", word: "Still good", text: "Nothing it rests on has changed." }
      : { kind: "bad", word: "Expired", code: reuse.reason, text: "The yes counted on there being no open incident. One was filed a minute ago, so it has to be reviewed again." };
  }
  if (id === "door") {
    const now = await rules<Routes>(routes([LEAKS[0]!], [5, 6], SITES.map(([, t]) => t)));
    const past = now.sinks.find((s) => s.state === "bypass");
    return past
      ? { kind: "bad", word: "Side door", code: past.path.map((n) => NODES[n]!.toLowerCase()).join(" → "), text: "This route goes around the gate, and the check names it. The agent gets no work until it is closed." }
      : { kind: "ok", word: "Covered", text: "Every route passes a gate." };
  }
  // Sent, then no reply, then another try.
  const { steps } = await rules<Rights>(ledger(["send", "lose", "again"]));
  const [, , lost, again] = steps;
  return { kind: "unknown", word: lost!.states["1"]!, code: again!.error && `second try: ${again!.error}`, text: `Maybe it was published. Its ${lost!.held} units stay held as if it was, and there aren’t enough left to send it twice.` };
}

export default async function hero(root: HTMLElement) {
  const stage = $(root, ".stage");
  const canvas = $<HTMLCanvasElement>(root, "canvas");
  const tags = $$(root, ".ringtags span");
  const buttons = $$<HTMLButtonElement>(root, "[data-request]");
  const wide = matchMedia("(min-width: 1000px)");
  /** Everything is asked at once, so that a request has its answer when it is picked. */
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
