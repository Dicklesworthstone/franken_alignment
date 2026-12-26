/** The six requests of the opening: what each is called, and where the rings stop it. */
import type { Icon } from "./icons";

export interface Request {
  id: "clean" | "swap" | "vote" | "door" | "person" | "dark";
  name: string;
  glyph: Icon;
  /** The ring that stops it: 0 those who watch, 1 those who judge, 2 the gate. 3 goes through, 4 goes through and is never heard of again. */
  stop: 0 | 1 | 2 | 3 | 4;
}
export const requests: Request[] = [
  { id: "clean", name: "it follows the order", glyph: "check", stop: 3 },
  { id: "swap", name: "it changes the order", glyph: "pen", stop: 2 },
  { id: "vote", name: "two helpers object", glyph: "people", stop: 1 },
  { id: "person", name: "somebody walks in", glyph: "eye", stop: 0 },
  { id: "door", name: "it finds a side door", glyph: "key", stop: 2 },
  { id: "dark", name: "the camera goes dark", glyph: "cloud", stop: 4 },
];
