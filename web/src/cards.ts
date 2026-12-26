/** What is on each share card. src/share.ts draws them, and the build uses the words as alt text. */
export interface Card {
  id: string;
  eyebrow: string;
  /** With the words in the accent color between asterisks. */
  title: string;
  /** What the picture shows, for those who can't see it. */
  shows: string;
}
export const cards: Card[] = [
  {
    id: "home",
    eyebrow: "A control system for superintelligence",
    title: "Keep control of an AI *smarter than you*.",
    shows: "A blue crystal with a golden core stands inside three glowing rings of dark metal that watch it, judge it and limit it.",
  },
  {
    id: "lab",
    eyebrow: "The lab, live in your browser",
    title: "Play the AI. *Try to break out*.",
    shows: "A blue crystal with a golden core stands inside three glowing rings of dark metal, seen from close by.",
  },
  {
    id: "ideas",
    eyebrow: "Two essays by Jeffrey Emanuel",
    title: "38 ideas, and *what they built*.",
    shows: "Glowing threads run from the ideas of both essays to the nine mechanisms they make possible together.",
  },
];
export const alt = (c: Card) => `${c.title.replaceAll("*", "")} ${c.shows}`;
