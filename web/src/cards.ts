/** What is on each share card. src/share.ts draws them, and the build uses the words as alt text. */
export interface Card {
  id: string;
  eyebrow: string;
  /** With the words in the accent color between asterisks. */
  title: string;
  line: string;
  foot: string;
}
export const cards: Card[] = [
  {
    id: "home",
    eyebrow: "External control for AI agents",
    title: "Keep control of an AI *smarter than you*.",
    line: "It proposes one exact action. Reviewers it can’t see judge it. A gate it can’t reach decides.",
    foot: "Try to get past it",
  },
  {
    id: "ideas",
    eyebrow: "Two essays by Jeffrey Emanuel",
    title: "38 ideas, and *where each one went*.",
    line: "Control the model from outside. Make its inner state small enough to save and search.",
    foot: "Follow every idea",
  },
];
export const alt = (c: Card) => `${c.title.replaceAll("*", "")} ${c.line}`;
