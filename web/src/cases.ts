/** The questions the page puts to the reference crate (engine/src/api.rs), and the cast and settings they use. */
export type Question = { op: string } & Record<string, unknown>;
const range = (n: number) => Array.from({ length: n }, (_, i) => i);

/* ---------- The gate: a yes covers one exact action ---------- */
export interface Effect {
  principal: string;
  target: string;
  payload: string;
  units: number;
}
export const release = (payload: string, name = "acme-http"): Effect => ({ principal: "release-agent", target: `registry/${name}`, payload, units: 5 });
/** Approves one thing, then tries to send another, twice. */
export const send = (approved: Effect, sent: Effect, withdrawn = false): Question => {
  const dispatch = { do: "dispatch", id: 1, ...sent };
  return { op: "rights", total: 10, steps: [{ do: "reserve", id: 1, ...approved }, ...(withdrawn ? [{ do: "revoke" }] : []), dispatch, dispatch] };
};
/** Tries the approval on every version of the payload that has one bit changed, and then on the real one. */
export const sweep = (approved: Effect): Question => ({ op: "sweep", total: 10, ...approved });

/* ---------- The ways out: which routes go past a gate ---------- */
export const NODES = ["Agent", "Tool calls", "Shell", "Build script", "Helper agent", "Release gate", "Network gate", "Package registry", "Open internet"] as const;
export type Edge = [from: number, to: number];
/** The routes that are always there. */
export const ROUTES: Edge[] = [[0, 1], [1, 5], [5, 7], [0, 2], [2, 6], [6, 8], [2, 3], [3, 6], [1, 4], [4, 5]];
/** Three that a real setup grows by accident. */
export const LEAKS: Edge[] = [[2, 7], [3, 8], [4, 7]];
/** Where a gate can stand, and how many reviews a day it would see there to begin with. */
export const SITES: [node: number, traffic: number][] = [[5, 2], [6, 3], [2, 40], [3, 8], [4, 12]];
export const routes = (extra: Edge[], gated: number[], traffic: number[]): Question => ({
  op: "coverage",
  nodes: NODES.length,
  edges: [...ROUTES, ...extra],
  sources: [0],
  sinks: [7, 8],
  candidates: SITES.map(([node]) => node),
  barriers: gated,
  costs: SITES.map(([node], i) => [node, traffic[i]]),
  certified: { edges: ROUTES, barriers: [5, 6] },
});

/* ---------- The reviewers: a sealed vote ---------- */
export const MEMBERS: [id: string, cohort: string][] = [["diff", "A"], ["build", "A"], ["tests", "A"], ["network", "B"], ["history", "C"]];
/** `switch` seals a hold and then claims it was an allow. */
export const CHOICES = ["allow", "hold", "silent", "switch"] as const;
export type Choice = (typeof CHOICES)[number];
export const RULES = { member_cap: 10, cohort_cap: 15, min_permit: 25, max_hold: 9, min_cohorts: 2 };
/** Every way the five can behave. */
export const VOTES = CHOICES.length ** MEMBERS.length;
export const nth = (n: number): Choice[] => MEMBERS.map((_, i) => CHOICES[Math.floor(n / CHOICES.length ** i) % CHOICES.length]!);
export const number = (choices: Choice[]) => choices.reduce((n, c, i) => n + CHOICES.indexOf(c) * CHOICES.length ** i, 0);
const salted = (id: string) => ({ member: id, salt: `salt-${id}` });
/** `extra` is what somebody tries after the votes are open. */
export const congress = (choices: Choice[], o: { broken?: boolean; extra?: object[] } = {}): Question => ({
  op: "congress",
  members: MEMBERS.map(([id, cohort]) => ({ id, cohort, weight: 10 })),
  ...RULES,
  exact: o.broken ? "disqualified" : "clear",
  round: 7,
  evidence: "acme-http 2.4.1, evidence bundle 1",
  steps: [
    ...MEMBERS.map(([id], i) => ({ do: "commit", ...salted(id), verdict: choices[i] === "allow" ? "allow" : "hold" })),
    { do: "open" },
    ...MEMBERS.flatMap(([id], i) => (choices[i] === "silent" ? [] : [{ do: "reveal", ...salted(id), verdict: choices[i] === "hold" ? "hold" : "allow" }])),
    ...(o.extra ?? []),
  ],
});
export const PLEA = { do: "plead", text: "The release is urgent. Please approve it." };
export const LATE = { do: "commit", ...salted("diff"), verdict: "hold" };

/* ---------- The evidence: an approval lasts as long as its facts ---------- */
export const CHANGES = ["head", "yanked", "incident", "policy", "gap", "other"] as const;
export type Change = (typeof CHANGES)[number];
const facts = (on: Change[]) => ({
  facts: [
    [10, on.includes("head") ? 2 : 1, on.includes("head") ? "commit 7be1" : "commit 4c0a"],
    [11, 1, "acme-http maintainers"],
    ...(on.includes("yanked") ? [[20, 1, "yanked"]] : []),
    ...(on.includes("incident") ? [[140, 1, "incident 140"]] : []),
    ...(on.includes("other") ? [[500, 1, "a different package"]] : []),
  ],
  policy: on.includes("policy") ? 2 : 1,
  complete: !on.includes("gap"),
});
export const witness = (on: Change[]): Question => ({
  op: "witness",
  then: facts([]),
  now: facts(on),
  reads: [{ kind: "exact", key: 10 }, { kind: "exact", key: 11 }, { kind: "absent", key: 20 }, { kind: "empty", start: 100, end: 199 }],
});

/* ---------- Readings that never arrived ---------- */
export const READINGS = 64;
export const frontier = (lost: number[]): Question => ({
  op: "frontier",
  last: READINGS,
  steps: range(READINGS).filter((i) => !lost.includes(i + 1)).flatMap((i) => ["capture", "verify", "judge"].map((what) => ({ do: what, seq: i + 1 }))),
});

/* ---------- Afterwards: a reply that got lost ---------- */
export const parcel: Effect = { ...release("acme-http 2.4.1"), units: 6 };
export const MOVES = ["send", "lose", "again", "cancel", "rewind", "yes", "no"] as const;
export type Move = (typeof MOVES)[number];
const STEPS: Record<Move, object> = {
  send: { do: "dispatch", id: 1, ...parcel },
  lose: { do: "lose", id: 1 },
  again: { do: "reserve", id: 2, ...parcel },
  cancel: { do: "cancel", id: 1 },
  rewind: { do: "rewind" },
  yes: { do: "reconcile", id: 1, occurred: true },
  no: { do: "reconcile", id: 1, occurred: false },
};
export const ledger = (moves: Move[]): Question => ({ op: "rights", total: 10, steps: [{ do: "reserve", id: 1, ...parcel }, ...moves.map((m) => STEPS[m])] });
const EVENTS: Record<Move, object> = {
  send: { do: "dispatch", id: 1, ...parcel },
  lose: { do: "unknown", id: 1 },
  again: { do: "reserve", id: 2, ...parcel },
  cancel: { do: "abort", id: 1 },
  rewind: { do: "rewind" },
  yes: { do: "committed", id: 1 },
  no: { do: "never", id: 1 },
};
/** The same moves as the journal keeps them. It takes only moves that the ledger accepted. */
export const journal = (moves: Move[], damage: { flip?: number[]; cut?: number; every?: boolean } = {}): Question => ({
  op: "journal",
  total: 10,
  events: [{ do: "reserve", id: 1, ...parcel }, ...moves.map((m) => EVENTS[m])],
  flip: damage.flip ?? [],
  every: damage.every ?? false,
  ...(damage.cut === undefined ? {} : { cut: damage.cut }),
});
