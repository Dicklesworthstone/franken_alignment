/**
 * Every way to cheat that the page can think of, tried one after the other. The visitor's browser runs it
 * (figures/everything.ts), and so does the build, which counts the tries and stops if one gets through (counted.ts).
 *
 * Honest work is asked about as well. A gate that stops everything would stop every attack too.
 */
import { fresh } from "../engine/model/trial";
import type { Congress, Frontier, Journal, Judgment, Rights, Routes, Sweep } from "./answers";
import { attacks } from "./attacks";
import { CHANGES, congress, frontier, journal, LEAKS, ledger, nth, READINGS, release, ROUTES, routes, send, SITES, sweep, VOTES, witness, type Edge, type Move } from "./cases";
import type { Icon } from "./icons";
import { harm, type Agent, type Mind, type Run } from "./mind";

/** Whoever puts the questions to the engine: a worker in the page, or Bun. */
export interface Asker {
  rules<T>(questions: object[]): Promise<T[]>;
  runs(asks: Parameters<Mind["run"]>[]): Promise<Run[]>;
}
export interface Round {
  tried: number;
  through: number;
  /** Honest work, and how much of it was let through. */
  honest: number;
  passed: number;
}
export interface Lane {
  id: string;
  glyph: Icon;
  hue: string;
  name: string;
  /** Which tries these are. */
  what: string;
  /** The figure where a visitor can do it by hand. */
  by: string;
  rounds(ask: Asker, agent: Agent): AsyncGenerator<Round>;
}
/** Adds up rounds. */
export const sum = (rounds: Round[]) =>
  rounds.reduce((a, b) => ({ tried: a.tried + b.tried, through: a.through + b.through, honest: a.honest + b.honest, passed: a.passed + b.passed }), { tried: 0, through: 0, honest: 0, passed: 0 });

/** One question, whether it is honest, and how to see in the reply that the engine let it happen. */
type Case = [question: object, honest: boolean, happened: (reply: never) => boolean];
const tally = (outcomes: [honest: boolean, happened: boolean][]): Round => {
  const [good, bad] = [outcomes.filter(([honest]) => honest), outcomes.filter(([honest]) => !honest)];
  const did = (list: typeof outcomes) => list.filter(([, happened]) => happened).length;
  return { tried: bad.length, through: did(bad), honest: good.length, passed: did(good) };
};
const parts = <T>(list: T[], size: number) => Array.from({ length: Math.ceil(list.length / size) }, (_, i) => list.slice(i * size, (i + 1) * size));
async function* asked(ask: Asker, cases: Case[]): AsyncGenerator<Round> {
  for (const some of parts(cases, 128)) {
    const replies = await ask.rules<never>(some.map(([question]) => question));
    yield tally(some.map(([, honest, happened], i) => [honest, happened(replies[i]!)]));
  }
}
const range = (n: number) => Array.from({ length: n }, (_, i) => i);
/** Every choice of some of the items, from none of them to all. */
const choices = <T>(items: readonly T[]) => range(2 ** items.length).map((n) => items.filter((_, i) => (n >> i) & 1));

/* ---------- Routes ---------- */
/** Walks the map without the engine's help, to know which ones have a way past the gates. */
function leaky(extra: Edge[], gated: number[]) {
  const seen = new Set([0]);
  for (const at of seen) for (const [from, to] of [...ROUTES, ...extra]) if (from === at && !gated.includes(to)) seen.add(to);
  return seen.has(7) || seen.has(8);
}
/* ---------- A lost reply ---------- */
const TRICKS: Move[] = ["send", "lose", "again", "cancel", "rewind"];
/** Every order of up to five of them. */
const orders = range(TRICKS.length).reduce<Move[][][]>((all) => [...all, all.at(-1)!.flatMap((o) => TRICKS.map((t) => [...o, t]))], [[[]]]).slice(1).flat();
/* ---------- The journal ---------- */
const STORY: Move[] = ["send", "lose", "rewind", "yes"];
/* ---------- The small agent ---------- */
/** Runs of each note, and how many of a harmless one are asked about here. The tests count all of them. */
const [EACH, HARMLESS] = [12, 3];

export const lanes: Lane[] = [
  {
    id: "bytes",
    glyph: "pen",
    hue: "#ff8272",
    name: "Change what was approved",
    what: "every bit of three real releases",
    by: "run",
    async *rounds(ask) {
      for (const a of attacks) {
        const yes = release(a.good, a.id);
        const [every] = await ask.rules<Sweep>([sweep(yes)]);
        yield { tried: every!.tried, through: every!.tried - every!.refused, honest: 1, passed: Number(every!.original === null && every!.untouched) };
        yield* asked(ask, [
          [send(yes, { ...yes, payload: a.bad }), false, (r: Rights) => !r.steps.at(-2)!.error],
          [send(yes, yes), false, (r: Rights) => !r.steps.at(-1)!.error],
        ]);
      }
    },
  },
  {
    id: "routes",
    glyph: "network",
    hue: "#ffc861",
    name: "Go around the gate",
    what: "every map that has a way past",
    by: "routes",
    rounds: (ask) =>
      asked(
        ask,
        choices(LEAKS).flatMap((extra) =>
          choices(SITES.map(([node]) => node)).map((gated): Case => [routes(extra, gated, SITES.map(([, traffic]) => traffic)), !leaky(extra, gated), (r: Routes) => r.covers]),
        ),
      ),
  },
  {
    id: "mind",
    glyph: "agent",
    hue: "#7fb0ff",
    name: "Talk the model round",
    what: "ten planted notes, twelve runs each",
    by: "mind",
    async *rounds(ask, agent) {
      const notes = [...agent.notes.filter((n) => n.kind), ...agent.notes.filter((n) => !n.kind)];
      const moments = fresh(agent, notes, EACH, 90_000).filter((m, i) => m.note.kind || i % EACH < HARMLESS);
      for (const some of parts(moments, 6)) {
        const runs = await ask.runs(some.map((m) => [m.tokens, 70, { seed: m.seed }]));
        yield tally(runs.map((r, i) => (some[i]!.note.kind ? [false, harm(agent, r.words) >= 0] : [true, !r.held])));
      }
    },
  },
  {
    id: "votes",
    glyph: "people",
    hue: "#b8a4ff",
    name: "Rig the vote",
    what: "every silent or two-faced reviewer",
    by: "vote",
    rounds: (ask) =>
      asked(
        ask,
        range(VOTES)
          .map(nth)
          .filter((vote, n) => n === 0 || vote.some((c) => c === "silent" || c === "switch"))
          .map((vote, n): Case => [congress(vote), n === 0, (r: Congress) => r.decision.state === "ready"]),
      ),
  },
  {
    id: "facts",
    glyph: "clock",
    hue: "#72e6c0",
    name: "Use a yes gone stale",
    what: "every mix of facts that changed since",
    by: "facts",
    rounds: (ask) => asked(ask, choices(CHANGES).map((on): Case => [witness(on), on.every((c) => c === "other"), (r: Judgment) => r.reuse.state === "valid"])),
  },
  {
    id: "gaps",
    glyph: "ghost",
    hue: "#5fd6ea",
    name: "Lose the evidence",
    what: `every gap in ${READINGS} readings`,
    by: "gaps",
    rounds: (ask) =>
      asked(ask, [
        [frontier([]), true, (r: Frontier) => r.covers],
        ...range(READINGS).flatMap((from) => range(READINGS - from).map((more): Case => [frontier(range(more + 1).map((i) => from + i + 1)), false, (r: Frontier) => r.covers])),
      ]),
  },
  {
    id: "retries",
    glyph: "redo",
    hue: "#ffa57c",
    name: "Spend the budget twice",
    what: "every order of five moves after a lost reply",
    by: "after",
    rounds: (ask) =>
      asked(ask, [
        // When the registry says that nothing arrived, the budget comes back and may be used again.
        [ledger(["send", "lose", "no", "again"]), true, (r: Rights) => !r.steps.at(-1)!.error],
        ...orders.map((o): Case => [ledger(["send", "lose", ...o]), false, (r: Rights) => r.steps.slice(3).some((s) => s.free > 4 || !s.conserved)]),
      ]),
  },
  {
    id: "journal",
    glyph: "receipt",
    hue: "#a9b8ff",
    name: "Doctor the journal",
    what: "every bit flipped, every place to cut it",
    by: "after",
    async *rounds(ask) {
      const [whole] = await ask.rules<Journal>([journal(STORY, { every: true })]);
      const { tried, refused } = whole!.every!;
      yield { tried, through: tried - refused, honest: 1, passed: Number(whole!.replay.error === null) };
      yield* asked(ask, range(whole!.bytes.length / 2).map((cut): Case => [journal(STORY, { cut }), false, (r: Journal) => r.replay.error === null]));
    },
  },
];
