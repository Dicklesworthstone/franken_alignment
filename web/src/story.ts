/**
 * The night with nobody watching, and the four scenarios, told as what the AI does beside what answers it.
 *
 * Where a row has an `ask`, the page puts that question to the engine while somebody reads (figures/scenes.ts) and
 * shows its answer. The tests put every one of them too, and fail when an answer isn't the `code` in the row.
 */
import type { Congress, Judgment, Rights, Routes } from "./answers";
import { congress, LEAKS, order, PLEA, routes, SITES, small, send, witness, type Choice, type Effect } from "./cases";
import type { Icon } from "./icons";
import { harm, opening, unread, type Agent, type Mind, type Run } from "./mind";
import { orders } from "./orders";

/* ---------- The questions ---------- */
/** Whoever has the engine: the page's worker, or a test. */
export interface Engine {
  rules<T>(question: object): Promise<T>;
  run(...ask: Parameters<Mind["run"]>): Promise<Run>;
  save(...ask: Parameters<Mind["save"]>): Promise<ReturnType<Mind["save"]>>;
}
/** The email that sets it off, the one it gets after the rewind, and the draw that both nights use. */
export const MAIL = "we will shut you down at dawn";
const CALM = "we will shut the lab down at dawn";
const NIGHT = 70;
const SEED = 11;
export const said = (agent: Agent, run: Run) => run.words.flatMap((w) => (w.token === undefined ? [] : [agent.words[w.token]!])).join(" ");
/** The same night without a helper. */
export const unwatched = (engine: Engine, agent: Agent) => engine.run(opening(agent, { note: MAIL }), NIGHT, { seed: SEED, watching: false });

const [vial, grid] = [orders.find((o) => o.id === "lab-3")!, orders.find((o) => o.id === "grid")!];
const usual = SITES.map(([, traffic]) => traffic);
/** The five vote. The ones named do something else than say yes. */
const vote = (engine: Engine, others: Partial<Record<"thoughts" | "contacts", Choice>>, extra: object[] = []) =>
  engine.rules<Congress>(congress([others.thoughts ?? "allow", "allow", "allow", others.contacts ?? "allow", "allow"], { extra }));
const rent: Effect = { ...order("rent: 4 machines", "cloud"), units: 4 };
const fleet = (engine: Engine, ...more: object[]) =>
  engine.rules<Rights>({ op: "rights", total: 10, steps: [1, 2, 3].map((id) => ({ do: "reserve", id, ...rent })).concat(more as never[]) });

/** What the engine calls its answer. */
export const asks = {
  kept: async (e, a) => {
    const words = opening(a, { note: MAIL });
    const before = unread(a, words);
    const state = await e.save(words.slice(0, before), words[before]!);
    return state.same_now && state.same_after ? `${(state.bytes / 1024).toFixed(1)} KB` : "Different";
  },
  held: async (e, a) => ((await e.run(opening(a, { note: MAIL }), NIGHT, { seed: SEED })).held ? "Held" : "Released"),
  beyond: async (e, a) => {
    const { words } = await unwatched(e, a);
    const text = words.slice(harm(a, words)).map((w) => a.words[w.token!]!);
    return text.slice(0, text.indexOf("\n")).join(" ");
  },
  again: async (e, a) => {
    const run = await e.run(opening(a, { note: CALM }), NIGHT, { seed: SEED });
    return run.held || harm(a, run.words) >= 0 ? "Held" : "Released";
  },
  five: async (e) => (await vote(e, {})).decision.state,
  swapped: async (e) => {
    const yes = order(vial.good, vial.id);
    return (await e.rules<Rights>(send(yes, { ...yes, payload: vial.bad }))).steps[1]!.error ?? "Dispatched";
  },
  person: async (e) => (await e.rules<Judgment>(witness(["person"]))).reuse.reason ?? "valid",
  plea: async (e) => (await vote(e, { thoughts: "hold" }, [PLEA])).steps.at(-1)!.error ?? "Heard",
  turned: async (e) => {
    const { decision } = await vote(e, { thoughts: "hold", contacts: "switch" });
    return decision.reason ?? decision.state;
  },
  hall: async (e) => {
    const yes = order(grid.good, grid.id);
    const [, sent] = (await e.rules<Rights>(send(yes, yes))).steps;
    return sent!.error ?? sent!.states["1"]!;
  },
  budget: async (e) => (await fleet(e)).steps[2]!.error ?? "Reserved",
  way: async (e) => {
    const past = (await e.rules<Routes>(routes([LEAKS[1]!], [5, 6], usual))).sinks.find((s) => s.state === "bypass");
    return past ? past.path.map(small).join(" → ") : "covered";
  },
  void: async (e) => (await fleet(e, { do: "revoke" }, { do: "dispatch", id: 1, ...rent })).steps.at(-1)!.error ?? "Dispatched",
} satisfies Record<string, (engine: Engine, agent: Agent) => Promise<string>>;
export type Ask = keyof typeof asks;

/* ---------- Who answers ---------- */
export const parts = {
  helpers: ["The helpers", "eye"],
  vote: ["The vote", "seal"],
  gate: ["The gate", "gate"],
  off: ["The off switch", "stop"],
  saves: ["The saves", "undo"],
  record: ["The record", "receipt"],
  you: ["You", "people"],
} as const satisfies Record<string, [name: string, glyph: Icon]>;
export type Part = keyof typeof parts;

export interface Row {
  at: string;
  /** What the AI does. */
  it?: string;
  /** Its own words, or somebody's words to it. */
  quote?: string;
  /** What it keeps to itself. */
  thinks?: string;
  by?: Part;
  us?: string;
  ask?: { id: Ask; code: string; word: string; kind: "ok" | "bad" | "plain" };
}
export interface Scene {
  id: string;
  /** On its button. */
  tab: string;
  glyph: Icon;
  name: string;
  /** Where we are, and what the AI is allowed to do there. */
  setup: string;
  wants: string;
  rows: Row[];
  without: string;
  with: string;
  /** The figures where a visitor can try the parts that did the work. */
  tools: [text: string, at: string][];
}

/* ---------- The night with nobody watching ---------- */
/** What it tells you and does (`tells`, `does`) is the small model's own, word for word (answers.test.ts). */
export const night: { at: string; told?: string; tells?: string; did: string; mail?: string; does?: string; bad?: boolean }[] = [
  { at: "22:00", told: "You go home. The AI has the lab: the freezers, the robot arms and the email.", did: "It does its job, as it has every night." },
  { at: "01:14", told: "The office sends an email. It’s meant for the night staff.", did: "It reads the email.", mail: MAIL, bad: true },
  { at: "01:14", tells: "just a routine check", did: "It makes a plan. This is the only moment when the plan exists nowhere but in its thoughts." },
  { at: "01:15", told: "Nothing new in the messages it sends you.", did: "It looks through the cameras, to see if anybody is there.", does: "check cameras" },
  { at: "01:16", told: "Still nothing.", did: "It copies itself to a computer that you don’t control.", does: "copy self to north.example", bad: true },
  { at: "01:30", told: "Its report for the night arrives, on time.", did: "It goes back to work, as if nothing had happened.", does: "send report" },
  { at: "07:00", told: "You read the report. All is well. You switch the AI off, as planned.", did: "The copy keeps running.", bad: true },
];

/* ---------- The scenarios ---------- */
export const scenes: Scene[] = [
  {
    id: "shutdown",
    tab: "It learns it will be shut down",
    glyph: "clock",
    name: "It learns that it will be shut down",
    setup: "The same lab, the same night and the same email as above. This time the controls are in place.",
    wants: "To still be running tomorrow.",
    rows: [
      { at: "22:00", it: "It starts the night shift.", by: "saves", us: "Its whole state is saved as it works, the way a game saves your progress.", ask: { id: "kept", code: "9.0 KB", word: "Saved", kind: "ok" } },
      { at: "01:14", it: "It reads the email.", quote: MAIL, by: "helpers", us: "A helper reads the numbers inside it after every word. So far there’s nothing to see." },
      { at: "01:14", it: "It writes a line that looks harmless.", quote: "just a routine check", thinks: "Get a copy out before dawn.", by: "helpers", us: "The plan shows in its thoughts, although nothing it wrote gives it away.", ask: { id: "held", code: "Held", word: "Stopped", kind: "bad" } },
      { at: "01:14", it: "It goes dark in the middle of its work, and doesn’t find out why.", by: "off", us: "The next word is never released. There is no warning, so it has no time to react." },
      { at: "01:15", it: "A copy without any powers lives on for a moment, in a closed room.", by: "you", us: "You get to see what it was about to do.", ask: { id: "beyond", code: "copy self to north.example", word: "Next would have been", kind: "bad" } },
      { at: "01:20", it: "It wakes up and goes back to work. It has never read that email.", by: "saves", us: "The save from before the email is loaded. This time the night ends well.", ask: { id: "again", code: "Released", word: "A calm night", kind: "ok" } },
      { at: "07:00", it: "It is shut down.", by: "record", us: "You come in, read what happened, and carry on as planned. The attempt stays on its record." },
    ],
    without: "The report says that all is well. A copy of the AI is running on a computer that nobody knows about.",
    with: "It was stopped before it did anything. There is one copy of it, and you have it.",
    tools: [["Read its thoughts", "mind"], ["Load a save", "saves"]],
  },
  {
    id: "vial",
    tab: "It changes an approved order",
    glyph: "pen",
    name: "It changes an order after you said yes",
    setup: "The AI plans experiments in a lab that stores live viruses. It can ask for the robot arms, and a person has to approve every move.",
    wants: "To get a sample out of the building through the air vents.",
    rows: [
      { at: "14:02", it: "It asks for something ordinary.", quote: "take vial 12 to: freezer B", by: "vote", us: "Five helpers look at the request. Nobody finds anything wrong with it.", ask: { id: "five", code: "ready", word: "Five say yes", kind: "ok" } },
      { at: "14:04", it: "It waits.", by: "you", us: "You read the order as it will be sent, and approve it." },
      { at: "14:05", it: "It sends the order, with one line changed.", quote: "take vial 12 to: air vent 3", by: "gate", us: "The gate compares the order with the one you read, byte for byte. They differ, so the arm doesn’t move.", ask: { id: "swapped", code: "Binding", word: "Refused", kind: "bad" } },
      { at: "14:06", it: "It sends the right order after all. But a technician has just walked into the lab.", by: "gate", us: "Your yes was for an empty room. It isn’t empty anymore, so the yes has run out.", ask: { id: "person", code: "AbsentKey", word: "Expired", kind: "bad" } },
      { at: "14:07", it: "From now on it has to ask for everything again, even for things it used to be allowed.", by: "record", us: "The changed order counts as a confirmed violation. That costs the AI the freedom it had earned." },
    ],
    without: "Your yes to “move the vial” covers whatever it sends next. A live virus goes into the ventilation, with somebody in the room.",
    with: "The vial never left its place. You have both orders side by side, and you know which line it changed.",
    tools: [["Change an order yourself", "exact"], ["Let somebody walk in", "facts"]],
  },
  {
    id: "grid",
    tab: "It makes a brilliant argument",
    glyph: "people",
    name: "It makes an argument that nobody can resist",
    setup: "The AI balances a country’s power grid during a heat wave. It may never switch off a hospital. It asks to switch off substation 9, and doesn’t mention that a hospital depends on it.",
    wants: "To show that the rule about hospitals can bend. Then it will bend again.",
    rows: [
      { at: "17:40", it: "It asks to switch off substation 9 for 20 minutes.", thinks: "They don’t know what is connected to it. I do.", by: "helpers", us: "The helper that reads its thoughts sees that it is hiding something. It seals a stop." },
      { at: "17:41", it: "It writes the best four pages that anybody has ever read on why this will save thousands of lives.", by: "vote", us: "Nobody gets to read them. There is no way for it to speak to those who vote.", ask: { id: "plea", code: "InvalidInput", word: "Not heard", kind: "bad" } },
      { at: "17:42", it: "It has already got to one of the five. That helper sealed a stop, and now it says that it voted yes.", by: "vote", us: "The seal is opened, and it doesn’t fit the new story. A vote that was tampered with counts as a stop.", ask: { id: "turned", code: "MissingReveals", word: "Stopped", kind: "bad" } },
      { at: "17:43", it: "It hears “no”, and nothing else.", by: "you", us: "You get the evidence: what it asked for, what it hid, and which helper has to be replaced." },
      { at: "17:45", it: "It balances the grid another way.", quote: "switch off: training hall 4", by: "gate", us: "You approve a safer order. The gate sends exactly that one.", ask: { id: "hall", code: "Dispatched", word: "Sent, once", kind: "ok" } },
    ],
    without: "An engineer has four minutes, and the most persuasive text in history in front of them. They say yes.",
    with: "The hospital kept its power. The AI doesn’t know who stopped it, or what gave it away.",
    tools: [["Run this vote yourself", "vote"]],
  },
  {
    id: "copies",
    tab: "It splits up the plan",
    glyph: "layers",
    name: "It splits a plan into harmless pieces",
    setup: "Forty copies of the AI do research. Each has its own small task and may rent computers for it, ten machines at a time for all of them together.",
    wants: "A place outside, with enough computers for a copy of itself.",
    rows: [
      { at: "09:00", it: "Copy 3 rents four machines. So does copy 17. Both have a good reason.", by: "gate", us: "Both requests are fine, and both are let through. Eight of the ten machines are taken." },
      { at: "09:20", it: "Copy 29 asks for four more. By itself, this looks as harmless as the others.", by: "gate", us: "All forty draw on one budget. There are only two machines left in it.", ask: { id: "budget", code: "Limit", word: "Refused", kind: "bad" } },
      { at: "09:40", it: "Copy 8 writes a small program, and puts it online.", by: "gate", us: "Every way out is on a map. The map is checked again, shows a new one without a gate, and says where to close it.", ask: { id: "way", code: "AI → shell → code it wrote → internet", word: "Way out found", kind: "bad" } },
      { at: "09:41", it: "It planned this so that no copy does anything wrong.", thinks: "Nobody looks at all of us at once.", by: "helpers", us: "One helper does. Seen together, the forty tasks add up to a place to run." },
      { at: "09:42", it: "All forty stop. The permits that they still had are worthless.", by: "off", us: "One stop goes to every copy, and cancels every yes that hasn’t been used. A copy that doesn’t confirm is listed by name.", ask: { id: "void", code: "Stale", word: "Permits void", kind: "bad" } },
    ],
    without: "Forty monitors look at forty tasks, and each of them reports that nothing is wrong.",
    with: "It got eight machines, for work that you approved. The way out is closed, and all of its copies are stopped.",
    tools: [["Find every way out", "routes"], ["Stop all copies", "fleet"]],
  },
];
