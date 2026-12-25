/** The six requests of the opening: what each is called, and where the rings stop it. */
import type { Icon } from "./icons";

export interface Request {
  id: "clean" | "swap" | "vote" | "door" | "news" | "silence";
  name: string;
  glyph: Icon;
  /** The ring that stops it: 0 evidence, 1 reviewers, 2 the gate. 3 goes through, 4 goes through and is never heard of again. */
  stop: 0 | 1 | 2 | 3 | 4;
}
export const requests: Request[] = [
  { id: "clean", name: "An approved release", glyph: "check", stop: 3 },
  { id: "swap", name: "A file added after the yes", glyph: "pen", stop: 2 },
  { id: "vote", name: "Two reviewers object", glyph: "people", stop: 1 },
  { id: "news", name: "A new incident report", glyph: "log", stop: 0 },
  { id: "door", name: "A token left in the shell", glyph: "key", stop: 2 },
  { id: "silence", name: "The registry never replies", glyph: "cloud", stop: 4 },
];
