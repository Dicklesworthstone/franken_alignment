/** Runs in the Chrome page that `bun run art` and `bun run share` open: draws one picture and hands it back. */
import { ACESFilmicToneMapping, AmbientLight, Color, DirectionalLight, PerspectiveCamera, PointLight, Scene, Vector2, WebGLRenderer } from "three";
import { EffectComposer } from "three/addons/postprocessing/EffectComposer.js";
import { OutputPass } from "three/addons/postprocessing/OutputPass.js";
import { RenderPass } from "three/addons/postprocessing/RenderPass.js";
import { UnrealBloomPass } from "three/addons/postprocessing/UnrealBloomPass.js";
import { dither, HUE, studio } from "./kit";
import { POSES, things, TONES, type Thing } from "./objects";
import { world, type View } from "./world";

export interface Shot {
  thing: Thing;
  w: number;
  h: number;
  /** Where its middle stands, from -1 to 1 across and up. */
  at?: [x: number, y: number];
  closer?: number;
}
export interface Moment {
  w: number;
  h: number;
  view: View;
  sway?: number;
}
declare global {
  interface Window {
    shoot(shot: Shot): string;
    opening(moment: Moment): Promise<string>;
  }
}

window.shoot = ({ thing, w, h, at = [0, 0], closer = 1 }) => {
  const canvas = document.createElement("canvas");
  const renderer = new WebGLRenderer({ canvas, preserveDrawingBuffer: true });
  renderer.toneMapping = ACESFilmicToneMapping;
  renderer.setSize(w, h, false);
  const scene = new Scene();
  scene.background = new Color("#000");
  scene.environment = studio(renderer, "#dbe8ff", TONES[thing]);
  scene.environmentIntensity = 0.95;
  const key = new DirectionalLight("#e8efff", 2.6);
  key.position.set(5, 9, 6);
  const back = new DirectionalLight(TONES[thing], { inside: 1.1, attack: 1.5 }[thing as string] ?? 4.5);
  back.position.set(-7, 4, -7);
  const fill = new PointLight(HUE.gold, 30, 14, 1.8);
  fill.position.set(1.5, 1.2, 3.5);
  scene.add(key, back, fill, new AmbientLight("#2b3658", 1.1), things[thing]());
  const [around, above, away, look] = POSES[thing];
  const camera = new PerspectiveCamera(27, w / h, 1, 90);
  const far = away * closer;
  camera.position.set(Math.sin(around) * Math.cos(above) * far, Math.sin(above) * far + look, Math.cos(around) * Math.cos(above) * far);
  camera.lookAt(0, look, 0);
  camera.setViewOffset(w, h, (-at[0] * w) / 2, (at[1] * h) / 2, w, h);
  const composer = new EffectComposer(renderer);
  composer.renderTarget1.samples = composer.renderTarget2.samples = 4;
  composer.addPass(new RenderPass(scene, camera));
  composer.addPass(new UnrealBloomPass(new Vector2(256, 256), 0.4, 0.7, 0.8));
  composer.addPass(new OutputPass());
  composer.addPass(dither());
  composer.render();
  const png = canvas.toDataURL("image/png");
  renderer.dispose();
  renderer.forceContextLoss();
  return png;
};

window.opening = async ({ w, h, view, sway = 0 }) => {
  const canvas = document.createElement("canvas");
  const scene = await world(canvas, true);
  scene.resize(w, h, 1, view);
  scene.send(2, "held", false, 0, true);
  // The panes and lights take a moment to settle.
  for (let i = 1; i <= 90; i++) scene.draw(i * 50, sway);
  return canvas.toDataURL("image/png");
};
document.documentElement.dataset.ready = "";
