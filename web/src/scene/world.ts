/**
 * The opening in three dimensions: the model in the middle, and three rings around it that it does not
 * control. A request leaves the model and travels outward, and stops at the ring that stops it. The scene
 * draws what it is told and decides nothing.
 */
import {
  ACESFilmicToneMapping,
  AmbientLight,
  Color,
  DirectionalLight,
  Group,
  Mesh,
  PerspectiveCamera,
  PlaneGeometry,
  PointLight,
  Scene,
  SphereGeometry,
  Vector2,
  Vector3,
  WebGLRenderer,
  type BufferGeometry,
  type MeshStandardMaterial,
  type ShaderMaterial,
} from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { EffectComposer } from "three/addons/postprocessing/EffectComposer.js";
import { FXAAPass } from "three/addons/postprocessing/FXAAPass.js";
import { OutputPass } from "three/addons/postprocessing/OutputPass.js";
import { RenderPass } from "three/addons/postprocessing/RenderPass.js";
import { UnrealBloomPass } from "three/addons/postprocessing/UnrealBloomPass.js";
import { arc, crystal, dither, fused, glow, HUE, iron, line, metal, on, pane, placed, pool, rod, slab, studio } from "./kit";

export interface View {
  /** Where the middle stands, from -1 to 1 across and up the canvas. */
  at: [x: number, y: number];
  /** How far the camera stands off. */
  away: number;
}
/** Beside the words on a wide screen, in the middle of its own block on a phone. */
export const stand = (w: number, h: number, beside: boolean): View =>
  beside ? { at: [0.4, 0.05], away: Math.max(26.6, (48 * h) / w) } : { at: [0, 0.02], away: Math.max(27, (27 * h) / w) };

/** The rings, from the inside out: how far, how wide, how tall, and which way the way through faces. */
const RINGS = [
  { r: 2.75, wide: 0.5, tall: 0.42, hue: HUE.free },
  { r: 4.05, wide: 0.56, tall: 0.5, hue: HUE.log },
  { r: 5.45, wide: 0.72, tall: 0.66, hue: HUE.gold },
] as const;
/** The way out, toward the lower right of the picture, and the side door, toward the left. */
const WAY = -0.72;
const DOOR = -2.45;
/** Half the angle of the opening in a ring, by its distance. */
const gap = (r: number) => 0.62 / r;
const OUT = 7.4;
/** Milliseconds from the model to the outside. */
const TRIP = 3000;

export type Stop = 0 | 1 | 2 | 3 | 4;
const FATE: Record<"way" | "ok" | "bad" | "held" | "unknown", string> = { way: HUE.ice, ok: HUE.free, bad: HUE.held, held: HUE.gold, unknown: HUE.log };

/** Lets the page answer a finger before the next piece is built. */
const breathe = () => new Promise<void>((go) => setTimeout(go));

export async function world(canvas: HTMLCanvasElement | OffscreenCanvas, rich: boolean) {
  // Without a graphics card the scene would take the whole processor and hold up the page. The still picture stays there.
  const renderer = new WebGLRenderer({ canvas, antialias: !rich, powerPreference: "high-performance", failIfMajorPerformanceCaveat: true });
  renderer.toneMapping = ACESFilmicToneMapping;
  const scene = new Scene();
  scene.background = new Color("#000");
  const reflect = () => (scene.environment = studio(renderer));
  reflect();
  // It is drawn on the graphics card, and is gone when the browser takes the card back for a while.
  canvas.addEventListener("webglcontextrestored", reflect);
  scene.environmentIntensity = 0.85;
  const camera = new PerspectiveCamera(27, 1, 4, 90);
  const key = new DirectionalLight("#e4edff", 2.2);
  key.position.set(6, 10, 5);
  const back = new DirectionalLight(HUE.deep, 5);
  back.position.set(-8, 4, -7);
  const heart = new PointLight(HUE.gold, 22, 12, 1.7);
  heart.position.set(0, 1, 0);
  const cold = new PointLight(HUE.ice, 26, 12, 1.8);
  cold.position.set(0, 3.4, 0);
  scene.add(key, back, heart, cold, new AmbientLight("#26304f", 1));

  await breathe();

  /* ---------- The model ---------- */
  const model = crystal(1.28);
  model.position.y = 1.35;
  scene.add(model);
  const dais = new Mesh(slab(arc(0.001, 1.5, 0, Math.PI * 2 - 1e-4), 0.2), iron(HUE.night, 0.3));
  dais.position.y = -1.35;
  scene.add(dais, line(1.42, 0, Math.PI * 2, -1.14, 0.018, glow(HUE.ice, 2)));
  const floor = pool("#2f55c8", 27, 0.26);
  floor.position.y = -1.5;
  const warm = pool(HUE.gold, 9, 0.24);
  warm.position.y = -1.49;
  scene.add(floor, warm);
  await breathe();

  /* ---------- The rings ---------- */
  const ring = ({ r, wide, tall, hue }: (typeof RINGS)[number], i: number) => {
    const group = new Group();
    group.position.y = -0.85 + i * 0.03;
    const g = gap(r);
    const body = iron(HUE.steel, 0.34);
    const trim = metal(HUE.gold, 0.3);
    const light = glow(hue, 1.6);
    const plates: BufferGeometry[] = [];
    const caps: BufferGeometry[] = [];
    const lines: BufferGeometry[] = [];
    const edges: BufferGeometry[] = [];
    // Two long pieces, between the way out and the side door, and two short plates let into them.
    for (const [from, to] of [[WAY + g, DOOR - g + Math.PI * 2], [DOOR + g, WAY - g]] as const) {
      const pieces = Math.max(2, Math.round(((to - from) * r) / 4.2));
      const seam = 0.045 / r;
      for (let p = 0; p < pieces; p++) {
        const [a, b] = [from + ((to - from) * p) / pieces + seam, from + ((to - from) * (p + 1)) / pieces - seam];
        plates.push(slab(arc(r - wide / 2, r + wide / 2, a, b), tall, 0.05, 40));
        caps.push(slab(arc(r - wide * 0.27, r + wide * 0.27, a + seam * 2.4, b - seam * 2.4), 0.07, 0.02, 40));
        lines.push(line(r, a + seam * 5, b - seam * 5, tall + 0.1, 0.022, light).geometry);
        for (const c of [a + 0.16 / r, b - 0.16 / r]) {
          const bolt = rod(0.052, 0.09, trim, 6);
          bolt.position.copy(on(r + wide * 0.37, c, tall + 0.03));
          edges.push(placed(bolt));
        }
      }
      edges.push(line(r + wide / 2 + 0.052, from + seam, to - seam, tall * 0.42, 0.02, trim).geometry);
    }

    // Posts on both sides of each opening, and a pane that shows when something is stopped there.
    const doors = [WAY, DOOR].map((angle) => {
      for (const side of [-1, 1]) {
        const post = rod(0.1, tall + 0.85, trim, 20);
        post.position.copy(on(r, angle + side * g * 0.94, (tall + 0.85) / 2));
        const tip = new Mesh(new SphereGeometry(0.115, 20, 14), light);
        tip.position.copy(on(r, angle + side * g * 0.94, tall + 0.92));
        edges.push(placed(post));
        lines.push(placed(tip));
      }
      const door = new Mesh(new PlaneGeometry(2 * r * Math.sin(g * 0.94) - 0.16, tall + 0.62), pane(hue, 0.35));
      door.position.copy(on(r * Math.cos(g * 0.94), angle, (tall + 0.85) / 2));
      door.rotation.y = angle + Math.PI / 2;
      door.renderOrder = 4;
      group.add(door);
      return door;
    });
    const top = fused(caps, iron(HUE.night, 0.22));
    top.position.y = tall + 0.012;
    group.add(fused(plates, body), top, fused(lines, light), fused(edges, trim));
    scene.add(group);
    return { group, light, doors, hue: new Color(hue), flash: 0, door: 0, tone: new Color(hue) };
  };
  const rings: ReturnType<typeof ring>[] = [];
  for (const [i, one] of RINGS.entries()) {
    rings.push(ring(one, i));
    await breathe();
  }
  // Where the world begins: a plate that lights up when something arrives.
  const shore = new Mesh(slab(arc(0.001, 0.72, 0, Math.PI * 2 - 1e-4), 0.12), iron(HUE.night, 0.3));
  shore.position.copy(on(OUT, WAY, -0.98));
  const shoreLight = glow(HUE.ice, 0.9);
  const rim = line(0.62, 0, Math.PI * 2, 0.15, 0.022, shoreLight);
  shore.add(rim);
  scene.add(shore);

  /* ---------- The request ---------- */
  const paint = glow(HUE.ice, 2.6);
  const parcel = new Group();
  const cube = new Mesh(new RoundedBoxGeometry(0.4, 0.4, 0.4, 3, 0.07), paint);
  // Hidden until the first request, but its lamp is lit from the start: a change in the number of lights
  // makes every material compile again.
  const lamp = new PointLight(HUE.ice, 0, 4.5, 1.8);
  parcel.add(cube, lamp);
  cube.visible = false;
  scene.add(parcel);
  const trail = Array.from({ length: 9 }, (_, i) => {
    const m = new Mesh(new SphereGeometry(0.075 * (1 - i * 0.085), 12, 8), paint);
    m.visible = false;
    scene.add(m);
    return m;
  });
  const run = { start: Number.NaN, stop: 3 as Stop, kind: "ok" as keyof typeof FATE, angle: WAY, done: true, still: false };
  const height = 0.05;
  const reach = (stop: Stop) => (RINGS[stop as 0]?.r ?? OUT + 0.34) - 0.34;
  const where = (share: number, angle: number, into: Vector3) => {
    const r = 0.7 + share * (OUT - 0.7);
    return into.copy(on(r, angle, height + 1.2 * Math.max(0, 1 - share * 4.6) + (r > OUT - 1 ? -0.62 * (r - OUT + 1) : 0)));
  };
  const share = (stop: Stop) => (reach(stop) - 0.7) / (OUT - 0.7);

  /** Sends a request on its way. `still` puts it where it ends up. */
  function send(stop: Stop, kind: keyof typeof FATE, door: boolean, now: number, still = false) {
    Object.assign(run, { start: still ? now - TRIP * 2 : now, stop, kind, angle: door ? DOOR : WAY, done: false, still });
    for (const r of rings) r.door = r.flash = 0;
    paint.emissive.set(FATE.way);
    lamp.color.set(FATE.way);
    shoreLight.emissive.set(HUE.ice);
    cube.visible = true;
    lamp.intensity = 14;
  }

  /* ---------- Drawing ---------- */
  let composer: EffectComposer | undefined;
  if (rich) {
    composer = new EffectComposer(renderer);
    composer.renderTarget1.samples = composer.renderTarget2.samples = 4;
    composer.addPass(new RenderPass(scene, camera));
    composer.addPass(new UnrealBloomPass(new Vector2(256, 256), 0.42, 0.7, 0.78));
    composer.addPass(new OutputPass());
    // The glowing lines are brighter than white, and multisampling alone leaves steps in them.
    composer.addPass(new FXAAPass());
    composer.addPass(dither());
  }
  // Materials compile for the target they are drawn to, on the driver's own threads where it has them.
  renderer.setRenderTarget(composer?.renderTarget1 ?? null);
  const compiled = renderer.compileAsync(scene, camera);
  renderer.setRenderTarget(null);
  await compiled;

  const view: View = { at: [0, 0], away: 30 };
  const size = { w: 1, h: 1 };
  const lean = { x: 0, y: 0, toX: 0, toY: 0 };
  function resize(w: number, h: number, ratio: number, next: View) {
    Object.assign(view, next);
    Object.assign(size, { w, h });
    renderer.setPixelRatio(ratio);
    renderer.setSize(w, h, false);
    composer?.setPixelRatio(ratio);
    composer?.setSize(w, h);
    camera.aspect = w / h;
    camera.setViewOffset(w, h, (-view.at[0] * w) / 2, (view.at[1] * h) / 2, w, h);
  }
  const alarm = new Color();
  const spot = new Vector3();
  let last = 0;
  /** Draws one frame. `sway` is the time the stone turns and the camera drifts by. Says whether anything is still moving. */
  function draw(now: number, sway: number) {
    const dt = Math.min(0.05, Math.max(0, (now - last) / 1000));
    last = now;
    let moving = false;
    model.rotation.y = 0.4 + sway / 5200;
    model.position.y = 1.35 + Math.sin(sway / 1700) * 0.07;
    if (!Number.isNaN(run.start)) {
      const end = share(run.stop);
      const t = Math.min(end, ((now - run.start) / TRIP) * (0.35 + 0.65 * Math.min(1, (now - run.start) / TRIP)));
      where(t, run.angle, spot);
      parcel.position.copy(spot);
      cube.rotation.set(t * 5, t * 7, 0);
      if (t < end) moving = true;
      trail.forEach((m, i) => {
        const back = t - (i + 1) * 0.022;
        m.visible = t < end && back > 0.03;
        if (m.visible) where(back, run.angle, m.position);
      });
      // Every ring it gets through lights up as it passes.
      rings.forEach((ring, i) => {
        if (i < run.stop && t > share(i as Stop) && ring.door === 0) {
          ring.door = 1;
          ring.tone.copy(ring.hue);
          ring.flash = run.still ? 0 : 1;
        }
      });
      if (t >= end && !run.done) {
        run.done = true;
        const hit = rings[run.stop];
        paint.emissive.set(FATE[run.kind]);
        lamp.color.set(FATE[run.kind]);
        if (hit) {
          hit.tone.set(FATE[run.kind]);
          hit.flash = run.still ? 0 : 1.6;
          hit.door = 2;
        } else shoreLight.emissive.set(FATE[run.kind]);
      }
      // Something nobody has heard back about is neither there nor gone.
      const faint = run.done && run.kind === "unknown";
      paint.emissiveIntensity = faint ? 1.3 + Math.sin(sway / 260) * 1.1 : 2.6;
    }
    rings.forEach((ring) => {
      if (ring.flash > 0.01) moving = true;
      ring.flash *= Math.exp(-dt * 1.7);
      const stopped = ring.door === 2;
      const glowing = Math.min(1, ring.flash + (stopped ? 0.55 : 0));
      ring.light.emissive.copy(ring.hue).lerp(alarm.copy(ring.tone), glowing);
      (ring.light as MeshStandardMaterial).emissiveIntensity = 1.5 + ring.flash * 1.6 + (stopped ? 0.5 : 0);
      ring.doors.forEach((door, i) => {
        const here = (i === 1) === (run.angle === DOOR);
        const u = (door.material as ShaderMaterial).uniforms;
        const to = stopped && here ? 1.5 : ring.door === 1 && here ? 0.04 : 0.34;
        const by = to - (u.strength!.value as number);
        if (Math.abs(by) > 0.01) moving = true;
        u.strength!.value += by * Math.min(1, dt * 9);
        (u.tint!.value as Color).copy(ring.hue).lerp(ring.tone, stopped && here ? 1 : 0);
      });
    });
    lean.x += (lean.toX - lean.x) * Math.min(1, dt * 2.4);
    lean.y += (lean.toY - lean.y) * Math.min(1, dt * 2.4);
    if (Math.abs(lean.toX - lean.x) + Math.abs(lean.toY - lean.y) > 0.002) moving = true;
    const around = 0.12 + Math.sin(sway / 11000) * 0.1 + lean.x * 0.07;
    const above = 0.5 + Math.sin(sway / 14000) * 0.03 - lean.y * 0.05;
    camera.position.set(Math.sin(around) * Math.cos(above) * view.away, Math.sin(above) * view.away, Math.cos(around) * Math.cos(above) * view.away);
    camera.lookAt(0, 0.35, 0);
    if (composer) composer.render();
    else renderer.render(scene, camera);
    return moving;
  }
  const point = new Vector3();
  /** Where a ring's label stands, in CSS pixels. */
  function anchor(i: number): [x: number, y: number] {
    point.copy(on(RINGS[i]!.r, [0.2, 0.62, 0.98][i]!, -0.1 + i * 0.1)).project(camera);
    return [((point.x + 1) / 2) * size.w, ((1 - point.y) / 2) * size.h];
  }
  return { send, draw, resize, anchor, look: (x: number, y: number) => Object.assign(lean, { toX: x, toY: y }) };
}
