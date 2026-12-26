/** What came of some tries (gauntlet.ts). */
export interface Round {
  tried: number;
  through: number;
  /** Honest work, and how much of it was let through. */
  honest: number;
  passed: number;
}
/** Adds up rounds. */
export const sum = (rounds: Round[]) =>
  rounds.reduce((a, b) => ({ tried: a.tried + b.tried, through: a.through + b.through, honest: a.honest + b.honest, passed: a.passed + b.passed }), { tried: 0, through: 0, honest: 0, passed: 0 });
