/** Shapes, materials and light shared by the opening's scene and the rendered pictures. */
import {
  BoxGeometry,
  BufferGeometry,
  CapsuleGeometry,
  CatmullRomCurve3,
  Color,
  CylinderGeometry,
  DoubleSide,
  EdgesGeometry,
  ExtrudeGeometry,
  Float32BufferAttribute,
  Group,
  IcosahedronGeometry,
  Mesh,
  MeshBasicMaterial,
  MeshPhysicalMaterial,
  MeshStandardMaterial,
  PlaneGeometry,
  PMREMGenerator,
  Scene,
  ShaderMaterial,
  Shape,
  TubeGeometry,
  Vector3,
  type Material,
  type Texture,
  type WebGLRenderer,
} from "three";
import { ShaderPass } from "three/addons/postprocessing/ShaderPass.js";
import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";

export const HUE = {
  ice: "#7cc4ff",
  deep: "#3a63ff",
  gold: "#ffbe4d",
  held: "#ff6a58",
  free: "#5fe6b8",
  log: "#a48bff",
  steel: "#2a3350",
  night: "#12182b",
} as const;

/* ---------- Materials ---------- */
export const iron = (color: string = HUE.steel, rough = 0.36) =>
  new MeshPhysicalMaterial({ color, metalness: 0.82, roughness: rough, clearcoat: 0.55, clearcoatRoughness: 0.3 });
export const metal = (color: string = HUE.gold, rough = 0.24) => new MeshPhysicalMaterial({ color, metalness: 0.95, roughness: rough, clearcoat: 0.4 });
export const glow = (color: string, power = 1.6) => new MeshStandardMaterial({ color: "#000", emissive: new Color(color), emissiveIntensity: power, roughness: 0.6 });

/* ---------- Shapes ---------- */
/** Part of a ring, lying flat: from one angle to another, in radians. */
export function arc(inner: number, outer: number, from: number, to: number) {
  const s = new Shape();
  s.absarc(0, 0, outer, from, to, false);
  s.absarc(0, 0, inner, to, from, true);
  s.closePath();
  return s;
}
export function roundedRect(w: number, h: number, r: number) {
  const s = new Shape();
  const [x, y] = [-w / 2, -h / 2];
  s.moveTo(x + r, y);
  s.lineTo(x + w - r, y).quadraticCurveTo(x + w, y, x + w, y + r);
  s.lineTo(x + w, y + h - r).quadraticCurveTo(x + w, y + h, x + w - r, y + h);
  s.lineTo(x + r, y + h).quadraticCurveTo(x, y + h, x, y + h - r);
  s.lineTo(x, y + r).quadraticCurveTo(x, y, x + r, y);
  return s;
}
/** An outline given some height, standing on y = 0. */
export function slab(shape: Shape, height: number, bevel = 0.05, curve = 48) {
  const g = new ExtrudeGeometry(shape, { depth: height - 2 * bevel, bevelEnabled: bevel > 0, bevelSize: bevel, bevelThickness: bevel, bevelSegments: 3, curveSegments: curve });
  g.rotateX(-Math.PI / 2);
  g.translate(0, bevel, 0);
  return g;
}
export const tube = (points: Vector3[], thick: number, material: Material, closed = false) =>
  new Mesh(new TubeGeometry(new CatmullRomCurve3(points, closed), Math.max(24, points.length * 6), thick, 8, closed), material);
export const capsule = (thick: number, long: number, material: Material) => new Mesh(new CapsuleGeometry(thick, long, 6, 14), material);
export const rod = (r: number, h: number, material: Material, sides = 32) => new Mesh(new CylinderGeometry(r, r, h, sides), material);
/** Shapes that share a place and a material, as one thing to draw. */
export const fused = (shapes: BufferGeometry[], material: Material) => new Mesh(mergeGeometries(shapes), material);
/** The shape of a mesh, moved to where the mesh stands. */
export function placed(m: Mesh) {
  m.updateMatrix();
  return m.geometry.applyMatrix4(m.matrix);
}
/** A point on a circle that lies flat. Angles run as they do for `arc`. */
export const on = (r: number, a: number, y = 0) => new Vector3(Math.cos(a) * r, y, -Math.sin(a) * r);
/** A thin glowing line along part of a circle, or all the way around it. */
export function line(r: number, from: number, to: number, y: number, thick: number, material: Material) {
  const whole = to - from > Math.PI * 2 - 1e-3;
  const n = whole ? 40 : 19;
  return tube(Array.from({ length: whole ? n : n + 1 }, (_, i) => on(r, from + ((to - from) * i) / n, y)), thick, material, whole);
}

/** Eight corners around and two points: a cut stone with a waist above its middle. */
export function gem(r: number, up: number, down: number, sides = 6) {
  const at: number[] = [];
  const ring = Array.from({ length: sides }, (_, i) => {
    const a = (i / sides) * Math.PI * 2 + 0.26;
    // A little uneven, as a grown crystal is.
    const reach = r * (1 + 0.09 * Math.sin(i * 2.4));
    return new Vector3(Math.cos(a) * reach, 0.16 * Math.sin(i * 1.7) * r, Math.sin(a) * reach);
  });
  const shoulder = ring.map((p, i) => new Vector3(p.x * 0.6, up * (0.56 + 0.05 * Math.sin(i * 3.1)), p.z * 0.6));
  const hip = ring.map((p, i) => new Vector3(p.x * 0.66, -down * (0.46 + 0.05 * Math.cos(i * 2.2)), p.z * 0.66));
  const top = new Vector3(0.06 * r, up, -0.05 * r);
  const foot = new Vector3(-0.04 * r, -down, 0.04 * r);
  const face = (...p: Vector3[]) => p.forEach((q) => at.push(q.x, q.y, q.z));
  for (let i = 0; i < sides; i++) {
    const j = (i + 1) % sides;
    face(top, shoulder[j]!, shoulder[i]!);
    face(shoulder[i]!, shoulder[j]!, ring[i]!);
    face(shoulder[j]!, ring[j]!, ring[i]!);
    face(ring[i]!, ring[j]!, hip[i]!);
    face(ring[j]!, hip[j]!, hip[i]!);
    face(hip[i]!, hip[j]!, foot);
  }
  const g = new BufferGeometry();
  g.setAttribute("position", new Float32BufferAttribute(at, 3));
  g.computeVertexNormals();
  return g;
}
/** Clear stone, brighter at its edges, with the light of its core coming through. */
export function stone(color: string, core: string, strength = 1) {
  return new ShaderMaterial({
    transparent: true,
    depthWrite: false,
    side: DoubleSide,
    uniforms: { tint: { value: new Color(color) }, core: { value: new Color(core) }, strength: { value: strength } },
    vertexShader: `varying vec3 n; varying vec3 v; varying vec3 at; varying vec3 own;
void main(){ vec4 p = modelViewMatrix * vec4(position,1.); n = normalMatrix * normal; v = -p.xyz; at = position; own = normal; gl_Position = projectionMatrix * p; }`,
    fragmentShader: `uniform vec3 tint; uniform vec3 core; uniform float strength; varying vec3 n; varying vec3 v; varying vec3 at; varying vec3 own;
void main(){
  vec3 e = normalize(v); vec3 m = normalize(n); if (!gl_FrontFacing) m = -m;
  float f = pow(1. - abs(dot(m, e)), 2.2);
  float key = pow(max(dot(reflect(-e, m), normalize(vec3(.45, .8, .4))), 0.), 18.);
  float side = pow(max(dot(reflect(-e, m), normalize(vec3(-.8, .25, .5))), 0.), 9.);
  float warm = exp(-dot(at, at) * .9);
  float cut = .55 + .9 * fract(sin(dot(floor(own * 9.), vec3(12.9, 78.2, 37.7))) * 437.5);
  vec3 c = tint * tint * (.10 + f * .75 + side * .55) * cut + tint * f * .35 + vec3(1.) * key * .5 + core * warm * .3;
  gl_FragColor = vec4(c * strength, (gl_FrontFacing ? .42 : .62) + f * .3 + key * .3);
#include <colorspace_fragment>
}`,
  });
}
/** The model: a blue stone with a gold core, and bright edges. */
export function crystal(size = 1, color: string = HUE.ice, core: string = HUE.gold) {
  const g = new Group();
  const shape = gem(size, size * 1.75, size * 1.9);
  const body = new Mesh(shape, stone(color, core));
  body.renderOrder = 3;
  const heart = new Mesh(new IcosahedronGeometry(size * 0.3, 1), glow(core, 3));
  const halo = new Mesh(new IcosahedronGeometry(size * 0.46, 0), new MeshBasicMaterial({ color: core, wireframe: true, transparent: true, opacity: 0.3 }));
  const edges = new EdgesGeometry(shape, 12).attributes.position!;
  const wire = glow(color, 1.5);
  const wires: BufferGeometry[] = [];
  for (let i = 0; i < edges.count; i += 2) {
    const a = new Vector3().fromBufferAttribute(edges, i);
    const b = new Vector3().fromBufferAttribute(edges, i + 1);
    const m = rod(size * 0.011, a.distanceTo(b), wire, 6);
    m.position.copy(a).lerp(b, 0.5);
    m.quaternion.setFromUnitVectors(new Vector3(0, 1, 0), b.sub(a).normalize());
    wires.push(placed(m));
  }
  g.add(fused(wires, wire), heart, halo, body);
  return g;
}

/** A pane that is clear in the middle and bright at its rim. It goes on a plane or a box. */
export function pane(color: string, strength = 1) {
  return new ShaderMaterial({
    transparent: true,
    depthWrite: false,
    side: DoubleSide,
    uniforms: { tint: { value: new Color(color) }, strength: { value: strength } },
    vertexShader: "varying vec2 at; void main(){ at = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position,1.); }",
    fragmentShader: `uniform vec3 tint; uniform float strength; varying vec2 at;
void main(){ vec2 d = min(at, 1. - at); float rim = exp(-min(d.x, d.y) * 34.); float scan = .5 + .5 * sin(at.y * 120.);
  gl_FragColor = vec4(tint * (1. + rim), (.10 + rim * .8 + scan * .035) * strength);
#include <colorspace_fragment>
}`,
  });
}
/** A soft round light on a floor. */
export function pool(color: string, size: number, strength = 0.5) {
  const m = new Mesh(
    new PlaneGeometry(size, size),
    new ShaderMaterial({
      transparent: true,
      depthWrite: false,
      blending: 2,
      uniforms: { tint: { value: new Color(color) }, strength: { value: strength } },
      vertexShader: "varying vec2 at; void main(){ at = uv * 2. - 1.; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }",
      fragmentShader: `uniform vec3 tint; uniform float strength; varying vec2 at;
void main(){ float d = clamp(1. - length(at), 0., 1.); gl_FragColor = vec4(tint * strength * (d * d * .55 + pow(d, 5.) * .6), 1.); }`,
    }),
  );
  m.rotation.x = -Math.PI / 2;
  return m;
}

/* ---------- Light ---------- */
/** The last pass of a picture. A speck of noise, too small to see, keeps slow gradients from falling into bands. */
export const dither = () =>
  new ShaderPass({
    uniforms: { tDiffuse: { value: null } },
    vertexShader: "varying vec2 at; void main(){ at = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }",
    fragmentShader: `uniform sampler2D tDiffuse; varying vec2 at;
float speck(vec2 p){ return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
void main(){ gl_FragColor = texture2D(tDiffuse, at); gl_FragColor.rgb += (speck(gl_FragCoord.xy) + speck(gl_FragCoord.yx + 31.) - 1.) * 1.5 / 255.; }`,
  });
/** A dark studio with a few soft boxes, for reflections. */
export function studio(renderer: WebGLRenderer, key = "#dbe8ff", fill: string = HUE.ice, warm: string = HUE.gold): Texture {
  const room = new Scene();
  const box = (color: string, power: number, w: number, h: number, x: number, y: number, z: number) => {
    const m = new Mesh(new PlaneGeometry(w, h), new MeshBasicMaterial({ color: new Color(color).multiplyScalar(power), side: DoubleSide }));
    m.position.set(x, y, z);
    m.lookAt(0, 0, 0);
    room.add(m);
  };
  room.add(new Mesh(new BoxGeometry(30, 30, 30), new MeshBasicMaterial({ color: "#070a14", side: DoubleSide })));
  box(key, 8, 9, 5, 2, 12, 3);
  box(fill, 6, 3, 9, 11, 3, -5);
  box(key, 2.6, 10, 2, -2, 5, 12);
  box(fill, 3.4, 3, 10, -12, 2, -3);
  box(warm, 3.2, 5, 2, 4, -4, 10);
  const pmrem = new PMREMGenerator(renderer);
  const map = pmrem.fromScene(room, 0.03).texture;
  pmrem.dispose();
  return map;
}
