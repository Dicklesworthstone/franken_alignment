/** What the reference crate replies, in the shape engine/src/api.rs and journal.rs write it. */

/** The name of the crate's refusal, or null when it accepted. */
export type Refusal = string | null;

export type State = "Reserved" | "Dispatched" | "Unknown" | "Committed" | "Aborted";
export interface Standing {
  error: Refusal;
  free: number;
  held: number;
  spent: number;
  epoch: number;
  incidents: number;
  conserved: boolean;
  states: Record<string, State>;
}
export interface Rights {
  steps: Standing[];
}
export interface Sweep {
  tried: number;
  refused: number;
  /** Whether the ledger stood as before after all of them. */
  untouched: boolean;
  /** What became of the approved payload afterwards. */
  original: Refusal;
}
export interface Routes {
  error?: string;
  covers: boolean;
  sinks: { sink: number; state: "mediated" | "bypass" | "unreachable"; path: number[] }[];
  /** The cheapest set of gates that closes every route. */
  cut: { state: "planned"; barriers: number[]; cost: number } | { state: Exclude<string, "planned"> };
  /** The certificate that was issued before anything changed. */
  earlier: { now: Refusal };
}
export interface Congress {
  steps: { error: Refusal; digest: string | null }[];
  decision: { state: "ready" | "hold" | "disqualified"; reason?: string; members?: string[] };
  tally: { permit: number; hold: number; members: Record<string, number> } | null;
}
export interface Judgment {
  captured: Refusal;
  reuse: { state: "valid" | "expired" | "refused"; reason: Refusal; checks: number };
}
export interface Frontier {
  covers: boolean;
  [key: string]: unknown;
}
export interface Journal {
  /** The whole file, in hexadecimal. */
  bytes: string;
  /** Where the header and each record end. */
  ends: number[];
  head: { sequence: number; checksum: number };
  replay: { error: Refusal; available?: number; conserved?: boolean; sequence?: number };
  every: { tried: number; refused: number } | null;
}
