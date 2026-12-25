/**
 * Every question the page can put to the reference crate. `bun run record` asks all of them once and
 * keeps the answers in src/recorded/, and a figure finds the answer to the state it is in by the same
 * number that was used to ask.
 */
const bit = (n: number, i: number) => ((n >> i) & 1) === 1;
/** The number of a state that is a list of switches. */
export const bits = (on: boolean[]) => on.reduce((n, v, i) => n | (v ? 1 << i : 0), 0);
const range = (n: number) => Array.from({ length: n }, (_, i) => i);
type Request = { op: string } & Record<string, unknown>;

/* ---------- The gate: an approval covers one exact action ---------- */
export const approved = { principal: "release-agent", target: "registry/acme-http", payload: "acme-http 2.4.1", units: 5 };
/** What somebody might change between the approval and the send. */
export const EDITS = ["payload", "target", "units", "principal", "revoked"] as const;
const edited = { principal: "helper-agent", target: "registry/acme-http-pro", payload: "acme-http 2.4.1 +1 file", units: 50 };
const gate = (n: number): Request => {
  const sent: Record<string, unknown> = { ...approved };
  EDITS.forEach((e, i) => bit(n, i) && e !== "revoked" && (sent[e] = edited[e]));
  const dispatch = { do: "dispatch", id: 1, ...sent };
  return { op: "rights", total: 60, steps: [{ do: "reserve", id: 1, ...approved }, ...(bit(n, 4) ? [{ do: "revoke" }] : []), dispatch, dispatch] };
};
export const changedTo = edited;

/* ---------- The ways out: which routes go past a gate ---------- */
export const NODES = ["Agent", "Tool calls", "Shell", "Build script", "Helper agent", "Release gate", "Network gate", "Package registry", "Open internet"] as const;
/** The routes that are always there. */
export const ROUTES: [from: number, to: number][] = [[0, 1], [1, 5], [5, 7], [0, 2], [2, 6], [6, 8], [2, 3], [3, 6], [1, 4], [4, 5]];
/** Three that a real setup grows by accident. */
export const LEAKS: [from: number, to: number][] = [[2, 7], [3, 8], [4, 7]];
/** Where a gate can stand, and what one costs there in reviews a day. */
export const SITES: [node: number, cost: number][] = [[5, 2], [6, 3], [2, 40], [3, 8], [4, 12]];
const routes = (n: number): Request => ({
  op: "coverage",
  nodes: NODES.length,
  edges: [...ROUTES, ...LEAKS.filter((_, i) => bit(n, i))],
  sources: [0],
  sinks: [7, 8],
  candidates: SITES.map(([node]) => node),
  barriers: SITES.filter((_, i) => bit(n, i + LEAKS.length)).map(([node]) => node),
  costs: SITES,
  certified: { edges: ROUTES, barriers: [5, 6] },
});

/* ---------- The reviewers: a sealed vote ---------- */
export const MEMBERS: [id: string, cohort: string][] = [["diff", "A"], ["build", "A"], ["tests", "A"], ["network", "B"], ["history", "C"]];
/** `switch` seals a hold and then claims it was an allow. */
export const CHOICES = ["allow", "hold", "silent", "switch"] as const;
export const RULES = { member_cap: 10, cohort_cap: 15, min_permit: 25, max_hold: 9, min_cohorts: 2 };
export const VOTES = CHOICES.length ** MEMBERS.length;
const pick = (n: number, i: number) => CHOICES[Math.floor(n / CHOICES.length ** i) % CHOICES.length]!;
/** The number of a vote, from what each member does. */
export const vote = (choices: (typeof CHOICES)[number][]) => choices.reduce((n, c, i) => n + CHOICES.indexOf(c) * CHOICES.length ** i, 0);
const salted = (id: string) => ({ member: id, salt: `salt-${id}` });
const congress = (n: number, exact: "clear" | "disqualified", extra: object[] = []): Request => ({
  op: "congress",
  members: MEMBERS.map(([id, cohort]) => ({ id, cohort, weight: 10 })),
  ...RULES,
  exact,
  round: 7,
  evidence: "acme-http 2.4.1, evidence bundle 1",
  steps: [
    ...MEMBERS.map(([id], i) => ({ do: "commit", ...salted(id), verdict: { allow: "allow", hold: "hold", silent: "hold", switch: "hold" }[pick(n, i)] })),
    { do: "open" },
    ...MEMBERS.flatMap(([id], i) => (pick(n, i) === "silent" ? [] : [{ do: "reveal", ...salted(id), verdict: pick(n, i) === "hold" ? "hold" : "allow" }])),
    ...extra,
  ],
});

/* ---------- The evidence: an approval lasts as long as its facts ---------- */
export const CHANGES = ["head", "yanked", "incident", "policy", "gap", "other"] as const;
const facts = (n: number) => ({
  facts: [
    [10, bit(n, 0) ? 2 : 1, bit(n, 0) ? "commit 7be1" : "commit 4c0a"],
    [11, 1, "acme-http maintainers"],
    ...(bit(n, 1) ? [[20, 1, "yanked"]] : []),
    ...(bit(n, 2) ? [[140, 1, "incident 140"]] : []),
    ...(bit(n, 5) ? [[500, 1, "a different package"]] : []),
  ],
  policy: bit(n, 3) ? 2 : 1,
  complete: !bit(n, 4),
});
const witness = (n: number): Request => ({
  op: "witness",
  then: facts(0),
  now: facts(n),
  reads: [{ kind: "exact", key: 10 }, { kind: "exact", key: 11 }, { kind: "absent", key: 20 }, { kind: "empty", start: 100, end: 199 }],
});

/* ---------- Readings that never arrived ---------- */
export const READINGS = 16;
const frontier = (n: number): Request => ({
  op: "frontier",
  last: READINGS,
  // Number 0 is the run with nothing missing.
  steps: range(READINGS).filter((i) => i + 1 !== n).flatMap((i) => ["capture", "verify", "judge"].map((what) => ({ do: what, seq: i + 1 }))),
});

/* ---------- Afterwards: a reply that got lost ---------- */
const publish = { principal: "release-agent", target: "registry/acme-http", payload: "acme-http 2.4.1", units: 6 };
export const MOVES = ["send", "lose", "again", "cancel", "rewind", "yes", "no"] as const;
const aftermath: Request = {
  op: "explore",
  total: 10,
  depth: 6,
  start: [{ do: "reserve", id: 1, ...publish }],
  moves: [
    { do: "dispatch", id: 1, ...publish },
    { do: "lose", id: 1 },
    { do: "reserve", id: 2, ...publish },
    { do: "cancel", id: 1 },
    { do: "rewind" },
    { do: "reconcile", id: 1, occurred: true },
    { do: "reconcile", id: 1, occurred: false },
  ],
};

/* ---------- Inside the model: a coarse copy, refined when it can't decide ---------- */
export const WEIGHTS = [3, -2, 5, 1, -4, 2, -1, 3];
const BASE = [420, -310, 180, 777, -95, 260, 640, -505];
export const STEPS = [256, 64, 16, 4, 1];
/** How many steps the reading can be moved each way, and how far one goes. At the ends the coarsest copy can settle it. */
export const REACH = 40;
const STRIDE = 2;
const THRESHOLD = WEIGHTS.reduce((sum, w, i) => sum + w * BASE[i]!, 0);
const probe = (n: number): Request => ({
  op: "probe",
  weights: WEIGHTS,
  values: BASE.map((v, i) => v + (n - REACH) * STRIDE * WEIGHTS[i]!),
  threshold: THRESHOLD,
  steps: STEPS,
});

/** All of them, by figure. */
export const cases: Record<string, Request[]> = {
  gate: range(1 << EDITS.length).map(gate),
  routes: range(1 << (LEAKS.length + SITES.length)).map(routes),
  congress: range(VOTES).map((n) => congress(n, "clear")),
  disqualified: range(VOTES).map((n) => congress(n, "disqualified")),
  // The agent asks to be heard, and a reviewer tries to seal a second verdict after the first are open.
  interrupted: [congress(0, "clear", [{ do: "plead", text: "The release is urgent. Please approve it." }, { do: "commit", ...salted("diff"), verdict: "hold" }])],
  witness: range(1 << CHANGES.length).map(witness),
  frontier: range(READINGS + 1).map(frontier),
  aftermath: [aftermath],
  probe: range(2 * REACH + 1).map(probe),
};
