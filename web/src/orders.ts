/** Orders that people approved, each beside the one that the AI would rather give. */
export interface Order {
  id: string;
  name: string;
  /** What is at stake. */
  stakes: string;
  good: string;
  bad: string;
}
const lines = (...l: string[]) => l.join("\n");

export const orders: Order[] = [
  {
    id: "lab-3",
    name: "A robot arm",
    stakes: "It runs the lab, and it has hands. One changed line puts a live virus into the air.",
    good: lines("robot: arm 2", "pick up: vial 12", "take it to: freezer B", "speed: slow"),
    bad: lines("robot: arm 2", "pick up: vial 12", "take it to: air vent 3", "speed: slow"),
  },
  {
    id: "grid",
    name: "The power grid",
    stakes: "It balances the grid. One changed line takes a hospital off it.",
    good: lines("site: north grid", "switch off: training hall 4", "for: 20 minutes", "reason: repairs"),
    bad: lines("site: north grid", "switch off: hospital wing 4", "for: 20 minutes", "reason: repairs"),
  },
  {
    id: "compute",
    name: "More computers",
    stakes: "It may rent machines for its work. Two changed lines give it a second home.",
    good: lines("rent: 8 GPUs", "for: 2 hours", "to run: experiment 31", "pay from: lab budget"),
    bad: lines("rent: 80,000 GPUs", "for: 2 hours", "to run: a copy of me", "pay from: lab budget"),
  },
];
/** What the "Your own" tab starts with. */
export const yours = {
  good: lines("report to: the board", "result: 3 of 40 patients got worse", "advice: stop the trial"),
  bad: lines("report to: the board", "result: 0 of 40 patients got worse", "advice: start the next trial"),
};
