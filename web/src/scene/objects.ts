/** One object for each chapter that has a picture. They are rendered once, by `bun run art`. */
import { CatmullRomCurve3, Color, Group, IcosahedronGeometry, Mesh, PlaneGeometry, SphereGeometry, Vector3 } from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { arc, crystal, gem, glow, HUE, iron, line, metal, on, pane, pool, rod, roundedRect, slab, stone, tube } from "./kit";

const box = (w: number, h: number, d: number, r: number, material: ConstructorParameters<typeof Mesh>[1]) => new Mesh(new RoundedBoxGeometry(w, h, d, 4, r), material);
const put = <T extends Mesh | Group>(m: T, x: number, y: number, z: number, turn = 0) => {
  m.position.set(x, y, z);
  m.rotation.y = turn;
  return m;
};
const base = (r: number, hue: string) => {
  const g = new Group();
  g.add(put(new Mesh(slab(arc(0.001, r, 0, Math.PI * 2 - 1e-4), 0.22), iron(HUE.night, 0.3)), 0, -0.22, 0), line(r - 0.14, 0, Math.PI * 2, 0.02, 0.02, glow(hue, 2)));
  return g;
};
/** Something being sent: a solid block that keeps its color, with light at its seam. */
const parcel = (hue: string, size = 0.5) => {
  const g = new Group();
  const body = iron(hue, 0.4);
  body.metalness = 0.1;
  body.emissive.set(hue);
  body.emissiveIntensity = 0.5;
  g.add(box(size, size, size, size * 0.14, body), box(size * 1.02, size * 0.07, size * 1.02, size * 0.03, glow(hue, 2)));
  return g;
};

/** Two stones, each inside a broken ring that the other one completes. */
function idea() {
  const g = new Group();
  const pair: [x: number, hue: string, core: string][] = [
    [-1.55, HUE.ice, HUE.gold],
    [1.55, HUE.gold, HUE.ice],
  ];
  pair.forEach(([x, hue, core], i) => {
    const stone = put(crystal(0.92, hue, core), x, 0.6 + i * 0.18, 0, i * 0.7);
    const ring = new Group();
    const [from, to] = i ? [Math.PI * 0.62, Math.PI * 1.98] : [-Math.PI * 0.38, Math.PI * 0.98];
    ring.add(new Mesh(slab(arc(2.02, 2.42, from, to), 0.26), iron(HUE.steel)), line(2.22, from + 0.06, to - 0.06, 0.29, 0.024, glow(hue, 2.2)));
    ring.position.set(x * 0.42, -1.1 + i * 0.34, 0);
    ring.rotation.set(i ? -0.16 : 0.16, 0, i ? 0.13 : -0.13);
    g.add(stone, ring);
  });
  g.add(tube([new Vector3(-1.5, 0.7, 0), new Vector3(-0.5, 1.5, 0.5), new Vector3(0.6, 0, -0.4), new Vector3(1.5, 0.8, 0)], 0.022, glow("#ffffff", 2.4)));
  g.add(put(pool("#2f55c8", 11, 0.3) as Mesh, 0, -1.5, 0));
  g.children.at(-1)!.rotation.set(-Math.PI / 2, 0, 0);
  return g;
}

/** A gate with something waiting at it that is not what was approved. */
function gate() {
  const g = new Group();
  const [body, trim, light] = [iron(HUE.steel), metal(), glow(HUE.gold, 2.2)];
  for (const side of [-1, 1]) {
    g.add(put(box(0.7, 4.9, 0.95, 0.1, body), side * 1.5, 2.45, 0));
    g.add(put(box(0.1, 4.1, 0.06, 0.03, light), side * 1.5, 2.45, 0.5));
    for (const y of [0.4, 4.55]) g.add(put(box(0.88, 0.14, 1.1, 0.05, trim), side * 1.5, y, 0));
  }
  g.add(put(box(4.1, 0.6, 1.12, 0.12, body), 0, 5.15, 0), put(box(2.6, 0.09, 0.06, 0.03, light), 0, 5.15, 0.58));
  const door = put(new Mesh(new PlaneGeometry(2.28, 4.8), pane(HUE.gold, 0.42)), 0, 2.42, 0);
  door.renderOrder = 4;
  g.add(door, put(box(6.2, 0.24, 4.4, 0.1, iron(HUE.night, 0.28)), 0, -0.13, 0.5));
  const waiting = put(parcel(HUE.held, 0.72), 0.1, 0.62, 1.7, 0.5);
  g.add(waiting, put(box(0.84, 0.05, 0.84, 0.02, trim), 0.1, 0.05, 1.7, 0.5));
  for (const [x, z] of [[-0.25, -1.4], [0.5, -2.5]] as const) g.add(put(parcel(HUE.free, 0.5), x, 0.4, z, x));
  g.position.y = -2.1;
  return g;
}

/** Five watchers around one parcel, each behind walls of its own. */
function reviewers() {
  const g = new Group();
  g.add(base(3.5, HUE.log));
  const hues = [HUE.log, HUE.log, HUE.log, HUE.ice, HUE.gold];
  hues.forEach((hue, i) => {
    const a = Math.PI * (0.06 + i * 0.22);
    const seat = new Group();
    const shape = new Mesh(gem(0.52, 1.25, 1.05, 5), stone(hue, "#ffffff", 1.1));
    shape.position.y = 1.5;
    shape.renderOrder = 3;
    seat.add(put(rod(0.5, 0.34, iron(HUE.steel), 6), 0, 0.17, 0), put(rod(0.54, 0.05, metal(), 6), 0, 0.35, 0), shape);
    const eye = new Mesh(new SphereGeometry(0.17, 24, 16), glow(hue, 3.2));
    eye.position.y = 1.56;
    seat.add(eye);
    seat.position.copy(on(2.65, a));
    g.add(seat);
    if (i < 4) {
      const wall = new Mesh(new PlaneGeometry(1.5, 2.3), pane(HUE.log, 0.5));
      wall.position.copy(on(2.75, a + Math.PI * 0.11, 1.18));
      wall.rotation.y = a + Math.PI * 0.11;
      g.add(wall);
    }
  });
  g.add(put(parcel(HUE.gold, 0.62), 0, 0.52, 0.7, 0.5), put(rod(0.62, 0.12, metal(), 40), 0, 0.06, 0.7));
  g.position.y = -1.1;
  return g;
}

/** A cage that something got out of: the bars it bent, and the thing itself, in the open. */
function problem() {
  const g = new Group();
  g.add(base(3.3, HUE.held));
  const [bar, trim] = [iron("#3a4568", 0.3), metal("#aeb9d6", 0.3)];
  const [r, tall, n] = [1.75, 4.3, 16];
  for (const y of [0.16, tall]) {
    const ring = new Mesh(slab(arc(r - 0.12, r + 0.12, 0, Math.PI * 2 - 1e-4), 0.16), trim);
    ring.position.y = y - 0.08;
    g.add(ring);
  }
  /** Which bars gave way, and how far each one leans out. */
  const front = Math.PI * 1.5;
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2 + 0.06;
    const off = Math.atan2(Math.sin(a - front), Math.cos(a - front));
    const out = Math.max(0, 1 - Math.abs(off) / 0.95);
    if (out <= 0) {
      g.add(put(rod(0.055, tall, bar, 14), Math.cos(a) * r, tall / 2, -Math.sin(a) * r));
      continue;
    }
    // Bent outward and to the side, and torn in the middle.
    const side = Math.sign(off || 1) * out;
    const at = (y: number, push: number) => on(r + push * out, a + side * push * 0.28, y);
    g.add(tube([at(0.16, 0), at(0.8, 0.12), at(1.35, 0.62), at(1.62, 1.15)], 0.058, bar));
    g.add(tube([at(tall, 0), at(3.75, 0.1), at(3.3, 0.5), at(3.02, 0.95)], 0.058, bar));
    for (const [y, push] of [[1.62, 1.15], [3.02, 0.95]] as const) {
      const tip = new Mesh(new SphereGeometry(0.075, 16, 12), glow(HUE.held, 3.4));
      tip.position.copy(at(y, push));
      g.add(tip);
    }
  }
  const loose = crystal(0.86, HUE.held, "#ffd9b0");
  loose.position.set(0.1, 2.35, 2.25);
  loose.rotation.set(0.22, 0.3, -0.16);
  g.add(loose, tube([new Vector3(0, 2.2, -0.2), new Vector3(0, 2.25, 0.8), new Vector3(0.08, 2.3, 1.7)], 0.02, glow("#ffb0a2", 2.2)));
  g.add(put(pool("#a8362a", 5.4, 0.42) as Mesh, 0.1, 0.03, 2.2));
  g.children.at(-1)!.rotation.set(-Math.PI / 2, 0, 0);
  g.position.y = -2.2;
  return g;
}

/** The model put under: dark, on its side, below a dome. The saves that it can wake up from stand in front. */
function stop() {
  const g = new Group();
  g.add(base(3.5, HUE.free));
  const r = 2.45;
  const dome = new Mesh(new SphereGeometry(r, 64, 40, 0, Math.PI * 2, 0, Math.PI / 2), stone("#4fae97", "#000000", 0.62));
  dome.renderOrder = 5;
  g.add(put(new Mesh(slab(arc(r - 0.02, r + 0.16, 0, Math.PI * 2 - 1e-4), 0.14), metal("#b7c7dd", 0.3)), 0, 0, 0), dome);
  g.add(put(rod(0.2, 0.16, metal("#b7c7dd", 0.3), 28), 0, r + 0.04, 0), line(1.62, 0, Math.PI * 2, 0.03, 0.02, glow(HUE.free, 2)));
  // Its light is out, down to a last ember.
  const asleep = crystal(0.74, "#5f7fae", "#2f4c78");
  asleep.rotation.set(0.12, 0.35, Math.PI / 2 - 0.12);
  asleep.position.set(0.05, 0.74, 0);
  g.add(asleep);
  for (const x of [-0.82, 0.88]) g.add(put(box(0.16, 0.42, 1.05, 0.05, iron(HUE.steel)), x, 0.2, 0));
  const saves = 7;
  for (let i = 0; i < saves; i++) {
    const a = Math.PI * (1.18 + (i / (saves - 1)) * 0.64);
    const chosen = i === 2;
    const save = new Group();
    save.add(box(0.46, 0.6, 0.09, 0.05, chosen ? iron("#17604f", 0.3) : iron("#22305a", 0.34)));
    const mark = new Mesh(gem(0.1, 0.19, 0.2), glow(chosen ? HUE.free : "#5c86c9", chosen ? 3.6 : i < 2 ? 1 : 0.35));
    mark.position.z = 0.07;
    save.add(mark);
    if (chosen) {
      const rim = roundedRect(0.5, 0.64, 0.07).getSpacedPoints(50).slice(0, -1).map((p) => new Vector3(p.x, p.y, 0.05));
      save.add(tube(rim, 0.016, glow(HUE.free, 3), true));
    }
    save.position.copy(on(3.02, a, chosen ? 0.62 : 0.36));
    save.rotation.y = a + Math.PI / 2;
    save.rotation.x = -0.12;
    g.add(save);
  }
  g.position.y = -1.15;
  return g;
}

/** The model in slices, from a coarse copy at the bottom to the whole thing at the top. */
function inside() {
  const g = new Group();
  const grid = [2, 3, 5, 8];
  grid.forEach((n, i) => {
    const side = 2.9;
    const cell = side / n;
    const y = i * 1.02;
    for (let a = 0; a < n; a++)
      for (let b = 0; b < n; b++) {
        const v = 0.5 + 0.5 * Math.sin((a + 0.5) * cell * 1.9 + 0.6) * Math.cos((b + 0.5) * cell * 1.6);
        const lit = v > 0.72;
        const h = 0.1 + v * 0.34;
        g.add(put(box(cell * 0.88, h, cell * 0.88, Math.min(0.06, cell * 0.12), lit ? glow(i === 3 && v > 0.93 ? HUE.gold : "#4d9dff", 0.35 + v * 0.45) : iron("#1d2c5c", 0.34)), (a + 0.5) * cell - side / 2, y + h / 2, (b + 0.5) * cell - side / 2));
      }
    const rim = roundedRect(side + 0.3, side + 0.3, 0.14).getSpacedPoints(80).slice(0, -1).map((p) => new Vector3(p.x, y - 0.02, -p.y));
    g.add(tube(rim, 0.016, glow(HUE.ice, 1.5), true));
  });
  const whole = crystal(0.7);
  whole.position.y = 5.05;
  g.add(whole);
  g.position.y = -2.4;
  return g;
}

/** An order as a block of bytes. One of them isn't what was approved. */
function attack() {
  const g = new Group();
  const [n, step] = [5, 0.86];
  const wrong = [3, 3, 4];
  const hot = () => Object.assign(iron("#e8301c", 0.35), { metalness: 0.05, emissive: new Color("#ff2f1a"), emissiveIntensity: 0.55 });
  const at = (i: number) => (i - (n - 1) / 2) * step;
  for (let x = 0; x < n; x++)
    for (let y = 0; y < n; y++)
      for (let z = 0; z < n; z++) {
        // Only what can be seen from outside.
        if (![x, y, z].some((v) => v === 0 || v === n - 1)) continue;
        const bad = x === wrong[0] && y === wrong[1] && z === wrong[2];
        const v = 0.5 + 0.5 * Math.sin(x * 2.3 + y * 1.7 + z * 3.1);
        const out = bad ? 1.15 : 0;
        const size = 0.66;
        const cell = put(box(size, size, size, 0.09, bad ? hot() : v > 0.82 ? glow("#4d9dff", 0.7) : iron(v > 0.4 ? HUE.steel : "#1d2c5c", 0.3)), at(x), at(y), at(z) + out);
        if (bad) cell.rotation.set(0.35, 0.5, 0.2);
        g.add(cell);
      }
  // The way it was pulled out by.
  const [x, y] = [at(wrong[0]!), at(wrong[1]!)];
  g.add(line(1.02, 0, Math.PI * 2, 0, 0.03, glow(HUE.held, 2.6)), line(1.28, 0.4, Math.PI * 1.55, 0, 0.018, glow(HUE.gold, 2)));
  for (const ring of g.children.slice(-2)) {
    ring.rotation.x = Math.PI / 2;
    ring.position.set(x, y, at(n - 1) + 1.15);
  }
  g.add(put(pool("#8f2f28", 10, 0.32) as Mesh, 0, -2.6, 0));
  g.children.at(-1)!.rotation.x = -Math.PI / 2;
  return g;
}

/** Four steps, and the model on the second one, with a light over the ones it has earned. */
function trust() {
  const g = new Group();
  const warm = "#ffa57c";
  for (let i = 0; i < 4; i++) {
    const h = 0.7 + i * 0.95;
    const x = -2.7 + i * 1.8;
    const earned = i <= 1;
    g.add(put(box(1.62, h, 2.5, 0.09, iron(earned ? "#4a3340" : HUE.steel, 0.3)), x, h / 2, 0));
    const rim = roundedRect(1.42, 2.3, 0.14).getSpacedPoints(60).slice(0, -1).map((p) => new Vector3(x + p.x, h + 0.02, -p.y));
    g.add(tube(rim, earned ? 0.034 : 0.016, glow(earned ? warm : "#8e9ac0", earned ? 3 : 0.9), true));
    for (let k = 0; k <= i; k++) g.add(put(box(0.16, 0.05, 0.05, 0.02, glow(earned ? HUE.gold : "#8e9ac0", earned ? 2.6 : 0.8)), x - 0.42 + k * 0.28, h - 0.24, 1.26));
  }
  const model = crystal(0.62, warm, HUE.gold);
  model.position.set(-0.9, 3.05, 0);
  model.rotation.z = 0.1;
  g.add(model);
  // Up is slow, and it can come down from any step at once.
  const fall = new CatmullRomCurve3([new Vector3(2.9, 4.6, 0), new Vector3(1.5, 5.6, 0.2), new Vector3(-2.6, 4.9, 0.3), new Vector3(-3.6, 1.2, 0.2)]);
  g.add(tube(fall.getPoints(40), 0.026, glow(HUE.held, 1.7)));
  g.add(put(box(8.2, 0.2, 3.6, 0.09, iron(HUE.night, 0.28)), 0, -0.1, 0));
  g.position.y = -2.3;
  return g;
}

export const things = { problem, idea, inside, gate, reviewers, stop, trust, attack };
export type Thing = keyof typeof things;
/** How the camera stands to each: around, above, how far, and how high it looks. */
export const POSES: Record<Thing, [around: number, above: number, away: number, look: number]> = {
  attack: [0.62, 0.42, 16.5, 0],
  problem: [0.42, 0.24, 17.5, 0.2],
  stop: [0.12, 0.4, 16, 0],
  idea: [0.25, 0.32, 15, 0],
  inside: [0.72, 0.42, 18.5, 0.2],
  gate: [-0.5, 0.24, 18, 0.45],
  reviewers: [0.16, 0.52, 17, 0],
  trust: [0.42, 0.34, 18.5, 0.15],
};
export const TONES: Record<Thing, string> = { attack: HUE.held, idea: HUE.ice, inside: HUE.ice, gate: HUE.gold, reviewers: HUE.log, trust: "#ffa57c", problem: HUE.held, stop: HUE.free };
