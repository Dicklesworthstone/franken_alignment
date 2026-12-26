/** The opening: an order leaves the model, and the ring that stops it says why. */
import type { Congress, Judgment, Rights, Routes } from "../answers";
import { congress, LEAKS, ledger, MEMBERS, order, routes, send, SITES, small, witness } from "../cases";
import { stage as address } from "virtual:stage";
import type { Letter } from "../client/stage";
import { requests, type Request } from "../requests";
import type { News, Play } from "../scene/play";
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

/** Starts the scene on a thread of its own. Without that, or without WebGL there, it runs on the page's own thread. */
function start(canvas: HTMLCanvasElement, rich: boolean, say: (news: News) => void): Play {
  /** What it was last told of each kind, for the one that takes over. */
  const said = new Map<keyof Play, unknown[]>();
  let post: ((letter: Letter) => void) | undefined;
  let own: Play | undefined;
  const tell = (to: keyof Play, ...what: unknown[]) => {
    said.set(to, what);
    if (own) (own[to] as (...a: unknown[]) => void)(...what);
    else post?.({ to, say: what } as Letter);
  };
  async function here(on: HTMLCanvasElement) {
    post = undefined;
    if (!document.createElement("canvas").getContext("webgl2", { failIfMajorPerformanceCaveat: true })) return;
    const { play } = await import("../scene/play");
    // Without WebGL the still picture stays, and the orders below it work all the same.
    own = play(on, rich, reduced, (news) => "failed" in news || say(news));
    for (const [to, what] of said) (own[to] as (...a: unknown[]) => void)(...what);
  }
  if ("transferControlToOffscreen" in canvas) {
    const worker = new Worker(address, { type: "module" });
    // A canvas that was given away can't be taken back. A new one takes its place.
    const back = () => {
      worker.onmessage = worker.onerror = null;
      worker.terminate();
      // Until the new one draws something, the still picture stands there.
      say({ live: false });
      const next = canvas.cloneNode() as HTMLCanvasElement;
      canvas.replaceWith(next);
      here(next).catch(() => {});
    };
    worker.onmessage = ({ data }: MessageEvent<News>) => ("failed" in data ? back() : say(data));
    worker.onerror = back;
    post = (letter) => worker.postMessage(letter);
    const off = canvas.transferControlToOffscreen();
    worker.postMessage({ canvas: off, rich, reduced } satisfies Letter, [off]);
  } else here(canvas).catch(() => {});
  return { size: (...a) => tell("size", ...a), send: (...a) => tell("send", ...a), show: (...a) => tell("show", ...a), look: (...a) => tell("look", ...a) };
}

export default async function hero(root: HTMLElement) {
  const stage = $(root, ".stage");
  const tags = $$(root, ".ringtags span");
  const buttons = $$<HTMLButtonElement>(root, "[data-request]");
  const wide = matchMedia("(min-width: 1000px)");
  const named = matchMedia("(min-width: 600px)");
  const scene = start($<HTMLCanvasElement>(root, "canvas"), wide.matches, (news) => {
    if ("live" in news) root.toggleAttribute("data-live", news.live);
    else if ("names" in news)
      news.names.forEach(([x, y], i) => {
        tags[i]!.style.transform = `translate(${x}px,${y}px) translate(-50%,-50%)`;
      });
  });
  new ResizeObserver(() => scene.size(stage.clientWidth, stage.clientHeight, Math.min(wide.matches ? 1.6 : 2, devicePixelRatio || 1), wide.matches, named.matches)).observe(stage);
  /** Everything is asked at once, so that an order has its answer when it is picked. */
  const answers = await Promise.all(requests.map((r) => answer(r.id)));
  let shown = false;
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
    scene.send(stop, answers[picked]!.kind, id === "door");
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

  onShow(stage, (on) => {
    shown = on;
    scene.show(on);
    turn();
  });
  shown = true;
  choose(0);
  if (!reduced)
    root.addEventListener("pointermove", (e) => {
      if (e.pointerType === "mouse") scene.look((e.clientX / innerWidth) * 2 - 1, (e.clientY / innerHeight) * 2 - 1);
    });
}
