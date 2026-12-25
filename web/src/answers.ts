/**
 * What the reference crate said, in the shape the figures read. engine/record.ts passes the crate's replies
 * through `shorten`, which leaves out what no figure shows and changes nothing else. A reply that breaks a
 * promise the page makes stops the recording.
 */
import { CHOICES, MEMBERS, vote } from "./cases";

/** The name of the crate's refusal, or null when it accepted. */
type Refusal = string | null;

/** By state of the edits: what came of the first send, and of a second one. */
export type Gate = [first: Refusal, second: Refusal][];
export interface Routes {
  covers: boolean;
  /** The registry and the internet, in that order, each with a path to it. */
  sinks: [state: "mediated" | "bypass" | "unreachable", path: number[]][];
  /** The cheapest set of gates that closes every route. */
  cut: { barriers: number[]; cost: number } | null;
  /** What became of the certificate that was issued before any side door opened. */
  old: Refusal;
}
export interface Vote {
  state: "ready" | "hold";
  reason: Refusal;
  /** Who the reason is about. */
  who: string[];
  permit: number;
  hold: number;
  /** What each reviewer's vote was worth after the caps. */
  worth: Record<string, number>;
  /** Reviewers whose opened verdict did not match its seal, and what the crate called that. */
  refused: Record<string, string>;
}
export interface Congress {
  votes: Vote[];
  /** The seals of an allow and of a hold, for each reviewer. */
  seals: Record<"allow" | "hold", string[]>;
  plead: Refusal;
  late: Refusal;
}
export interface Judgment {
  state: "valid" | "expired" | "refused";
  reason: Refusal;
}
export interface Standing {
  free: number;
  held: number;
  spent: number;
  incidents: number;
  conserved: boolean;
  states: Record<string, "Reserved" | "Dispatched" | "Unknown" | "Committed" | "Aborted">;
  /** For each move, the standing it leads to and the refusal. Empty where the exploring stopped. */
  moves: [to: number, refusal: Refusal][];
}
export interface Level {
  step: number;
  sum: number;
  reach: number;
  answer: "above" | "below" | "unsure";
}
export interface Answers {
  gate: Gate;
  routes: Routes[];
  congress: Congress;
  witness: Judgment[];
  frontier: boolean[];
  aftermath: Standing[];
  probe: Level[][];
}

// The replies come from the crate's own process, so their shape is checked where it is used and no further.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Reply = any;
const must = (ok: unknown, why: string) => {
  if (!ok) throw Error(why);
};

export function shorten(replies: Record<string, Reply[]>): Answers {
  const votes = replies.congress!.map((r, n): Vote => {
    must(r.decision.state === "ready" || r.decision.state === "hold", `Vote ${n}: ${JSON.stringify(r.decision)}`);
    // The seals come first, then the opening, then a verdict from everybody who isn't silent.
    const speaking = MEMBERS.filter((_, i) => CHOICES[Math.floor(n / CHOICES.length ** i) % CHOICES.length] !== "silent");
    const opened: Reply[] = r.steps.slice(MEMBERS.length + 1);
    must(opened.length === speaking.length, `Vote ${n} has ${opened.length} verdicts from ${speaking.length} reviewers`);
    return {
      state: r.decision.state,
      reason: r.decision.reason ?? null,
      who: r.decision.members ?? [],
      permit: r.tally?.permit ?? 0,
      hold: r.tally?.hold ?? 0,
      worth: r.tally?.members ?? {},
      refused: Object.fromEntries(speaking.flatMap(([id], i) => (opened[i].error ? [[id, opened[i].error]] : []))),
    };
  });
  must(replies.disqualified!.every((r) => r.decision.state === "disqualified"), "A vote got past a broken hard rule");
  const seals = (choice: "allow" | "hold") => replies.congress![vote(MEMBERS.map(() => choice))]!.steps.slice(0, MEMBERS.length).map((s: Reply) => s.digest);
  const [plead, late]: Reply[] = replies.interrupted![0]!.steps.slice(-2);
  must(replies.witness!.every((r) => r.captured === null), "The approval could not be recorded");
  must(replies.aftermath![0]!.nodes.every((n: Standing) => n.conserved), "The ledger lost or made up a unit");
  return {
    gate: replies.gate!.map((r) => r.steps.slice(-2).map((s: Reply) => s.error) as [Refusal, Refusal]),
    routes: replies.routes!.map((r) => {
      must(r.cut.state === "planned", `The cheapest set of gates is ${r.cut.state}`);
      return { covers: r.covers, sinks: r.sinks.map((s: Reply) => [s.state, s.path]), cut: { barriers: r.cut.barriers, cost: r.cut.cost }, old: r.earlier.now };
    }),
    congress: { votes, seals: { allow: seals("allow"), hold: seals("hold") }, plead: plead.error, late: late.error },
    witness: replies.witness!.map((r) => ({ state: r.reuse.state, reason: r.reuse.reason })),
    frontier: replies.frontier!.map((r) => r.covers),
    aftermath: replies.aftermath![0]!.nodes.map(({ epoch: _, ...node }: Reply) => node),
    probe: replies.probe!.map((r) => r.levels.map(({ rounded: _, ...level }: Reply) => level)),
  };
}
