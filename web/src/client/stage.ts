/** Draws the opening beside the page, so that building the scene and moving it never hold up a finger or a scroll. */
import { play, type Play } from "../scene/play";

/** The canvas first, and then whatever the scene should know. */
export type Letter = { canvas: OffscreenCanvas; rich: boolean; reduced: boolean } | { [K in keyof Play]: { to: K; say: Parameters<Play[K]> } }[keyof Play];

let scene: Play;
onmessage = ({ data }: MessageEvent<Letter>) => {
  if ("canvas" in data) scene = play(data.canvas, data.rich, data.reduced, (news) => postMessage(news));
  else (scene[data.to] as (...a: unknown[]) => void)(...data.say);
};
