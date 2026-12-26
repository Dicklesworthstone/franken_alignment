/** Every module in src/figures/ that runs a figure, keyed by its file name (src/build.ts writes it). */
declare module "virtual:figures" {
  export const figures: Record<string, () => Promise<{ default: (root: HTMLElement) => void | Promise<void> }>>;
}
declare module "virtual:lab" {
  /** What a link can lead to in the lab: its chapters and their sections. */
  export const places: string[];
}
declare module "virtual:stage" {
  /** Where the build put the worker that draws the opening. */
  export const stage: string;
}
declare module "virtual:engine" {
  /** Where the build put the worker, and the files it loads. */
  export const worker: string;
  export const files: import("./worker").Files;
}
