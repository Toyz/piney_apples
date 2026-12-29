import { LoomElement, component, styles, css, prop, mount, unmount } from "@toyz/loom";
import { isReducedMotion, reducedMotion } from "../data";
import type { AppId } from "../desktop/apps";

/**
 * Real-time 3D faceted + wireframe geometric icons for the ALTIMIT apps.
 * One shared requestAnimationFrame loop drives all mounted icons cleanly at 60fps
 * with painter's-algorithm depth sorting, directional facet lighting, and smooth
 * roll (idle) <-> sele (selected/active) interpolation.
 */

type Vec3 = [number, number, number];

interface Face {
  pts: Vec3[];
  fill: string;
  stroke: string;
  alpha: number;
  lineWidth?: number;
  unlit?: boolean;
}

interface Line {
  a: Vec3;
  b: Vec3;
  color: string;
  alpha: number;
  width?: number;
}

interface Scene {
  faces: Face[];
  lines: Line[];
}

const activeIcons = new Set<Icon3D>();
let rafId = 0;
let lastTs = 0;

function stepAll(ts: number) {
  const dt = lastTs ? Math.min((ts - lastTs) / 1000, 0.05) : 0.016;
  lastTs = ts;
  const still = isReducedMotion();
  for (const icon of activeIcons) {
    icon.frame(dt, still);
  }
  if (activeIcons.size > 0) {
    rafId = requestAnimationFrame(stepAll);
  } else {
    rafId = 0;
    lastTs = 0;
  }
}

function register(icon: Icon3D) {
  activeIcons.add(icon);
  if (!rafId) rafId = requestAnimationFrame(stepAll);
}

function unregister(icon: Icon3D) {
  activeIcons.delete(icon);
  if (activeIcons.size === 0 && rafId) {
    cancelAnimationFrame(rafId);
    rafId = 0;
    lastTs = 0;
  }
}

// ── 3D Math Helpers ──

function rotX([x, y, z]: Vec3, a: number): Vec3 {
  const c = Math.cos(a), s = Math.sin(a);
  return [x, y * c - z * s, y * s + z * c];
}

function rotY([x, y, z]: Vec3, a: number): Vec3 {
  const c = Math.cos(a), s = Math.sin(a);
  return [x * c + z * s, y, -x * s + z * c];
}

function rotZ([x, y, z]: Vec3, a: number): Vec3 {
  const c = Math.cos(a), s = Math.sin(a);
  return [x * c - y * s, x * s + y * c, z];
}

function add(a: Vec3, b: Vec3): Vec3 {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

function scale(p: Vec3, s: number): Vec3 {
  return [p[0] * s, p[1] * s, p[2] * s];
}

function normal(pts: Vec3[]): Vec3 {
  const [a, b, c] = pts;
  const ux = b[0] - a[0], uy = b[1] - a[1], uz = b[2] - a[2];
  const vx = c[0] - a[0], vy = c[1] - a[1], vz = c[2] - a[2];
  const nx = uy * vz - uz * vy;
  const ny = uz * vx - ux * vz;
  const nz = ux * vy - uy * vx;
  const len = Math.hypot(nx, ny, nz) || 1;
  return [nx / len, ny / len, nz / len];
}

function boxFaces(
  cx: number, cy: number, cz: number,
  wx: number, wy: number, wz: number,
  fill: string, stroke: string, alpha = 0.72,
): Face[] {
  const x0 = cx - wx / 2, x1 = cx + wx / 2;
  const y0 = cy - wy / 2, y1 = cy + wy / 2;
  const z0 = cz - wz / 2, z1 = cz + wz / 2;
  const v: Vec3[] = [
    [x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0],
    [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1],
  ];
  return [
    { pts: [v[4], v[5], v[6], v[7]], fill, stroke, alpha }, // front
    { pts: [v[1], v[0], v[3], v[2]], fill, stroke, alpha }, // back
    { pts: [v[0], v[4], v[7], v[3]], fill, stroke, alpha }, // left
    { pts: [v[5], v[1], v[2], v[6]], fill, stroke, alpha }, // right
    { pts: [v[3], v[7], v[6], v[2]], fill, stroke, alpha }, // top
    { pts: [v[0], v[1], v[5], v[4]], fill, stroke, alpha }, // bottom
  ];
}

function octaFaces(r: number, fill: string, stroke: string, alpha = 0.82, offset: Vec3 = [0, 0, 0]): Face[] {
  const top: Vec3 = add([0, -r, 0], offset);
  const bot: Vec3 = add([0, r, 0], offset);
  const e: Vec3[] = [
    add([r, 0, 0], offset),
    add([0, 0, r], offset),
    add([-r, 0, 0], offset),
    add([0, 0, -r], offset),
  ];
  const out: Face[] = [];
  for (let i = 0; i < 4; i++) {
    const a = e[i], b = e[(i + 1) % 4];
    out.push({ pts: [top, a, b], fill, stroke, alpha });
    out.push({ pts: [bot, b, a], fill, stroke, alpha });
  }
  return out;
}

function ringLines(
  r: number,
  segs: number,
  colors: string[],
  tiltX: number,
  tiltZ: number,
  spinY: number,
  alpha = 0.92,
  width = 2,
): Line[] {
  const out: Line[] = [];
  for (let i = 0; i < segs; i++) {
    const a0 = (i / segs) * Math.PI * 2;
    const a1 = ((i + 1) / segs) * Math.PI * 2;
    let p0: Vec3 = [Math.cos(a0) * r, 0, Math.sin(a0) * r];
    let p1: Vec3 = [Math.cos(a1) * r, 0, Math.sin(a1) * r];
    p0 = rotZ(rotX(rotY(p0, spinY), tiltX), tiltZ);
    p1 = rotZ(rotX(rotY(p1, spinY), tiltX), tiltZ);
    const col = colors[Math.floor((i / segs) * colors.length) % colors.length];
    out.push({ a: p0, b: p1, color: col, alpha, width });
  }
  return out;
}

function transformScene(scene: Scene, fn: (p: Vec3) => Vec3): Scene {
  return {
    faces: scene.faces.map((f) => ({ ...f, pts: f.pts.map(fn) })),
    lines: scene.lines.map((l) => ({ ...l, a: fn(l.a), b: fn(l.b) })),
  };
}

// ── The 6 Iconic 3D Sculptures (use integrated `angle` and `pulse`, never `t * variableSpeed`) ──

function buildWorld(angle: number): Scene {
  const core = transformScene(
    { faces: octaFaces(0.62, "#59d5ff", "#dff6ff", 0.85), lines: [] },
    (p) => rotX(rotY(p, -angle * 1.1), 0.35),
  );
  const volColors = ["#3cc8dc", "#a88af5", "#e8a848", "#e06478"];
  const ring1 = ringLines(1.08, 24, volColors, 0.55, 0.3, angle, 0.95, 2.2);
  const ring2 = ringLines(0.92, 20, ["#7fd4ff", "#eaf6ff"], -0.72, -0.4, -angle * 0.7, 0.65, 1.3);
  return { faces: core.faces, lines: [...ring1, ...ring2] };
}

function buildMailer(angle: number, bobPhase: number): Scene {
  const body = boxFaces(0, 0, 0, 1.56, 1.02, 0.22, "#194370", "#9fe0ff", 0.82);
  const seal = octaFaces(0.24, "#3cc8dc", "#e8fbff", 0.96, [0, 0.04, 0.24]);
  const lines: Line[] = [
    { a: [-0.76, -0.49, 0.13], b: [0, 0.08, 0.15], color: "#b8ecff", alpha: 0.95, width: 1.7 },
    { a: [0.76, -0.49, 0.13], b: [0, 0.08, 0.15], color: "#b8ecff", alpha: 0.95, width: 1.7 },
    { a: [-0.74, 0.48, 0.13], b: [-0.22, -0.02, 0.13], color: "#7fd4ff", alpha: 0.5, width: 1.1 },
    { a: [0.74, 0.48, 0.13], b: [0.22, -0.02, 0.13], color: "#7fd4ff", alpha: 0.5, width: 1.1 },
    { a: [-0.72, -0.46, -0.13], b: [0.72, 0.46, -0.13], color: "#7fd4ff", alpha: 0.3, width: 1 },
  ];
  return transformScene({ faces: [...body, ...seal], lines }, (p) => rotX(rotY(p, angle), 0.28 + Math.sin(bobPhase) * 0.06));
}

function buildNews(angle: number): Scene {
  const slab = boxFaces(0, 0, -0.06, 1.18, 1.5, 0.14, "#113742", "#7cf0be", 0.78);
  const header = boxFaces(-0.22, -0.38, 0.16, 0.48, 0.36, 0.1, "#3fb97a", "#d6ffea", 0.92);
  const bar1 = boxFaces(0.24, -0.44, 0.16, 0.36, 0.1, 0.08, "#9ef7cf", "#eafff5", 0.9);
  const bar2 = boxFaces(0.24, -0.26, 0.16, 0.36, 0.1, 0.08, "#9ef7cf", "#eafff5", 0.9);
  const bar3 = boxFaces(0, 0.08, 0.16, 0.86, 0.11, 0.08, "#7fd4ff", "#e0f7ff", 0.88);
  const bar4 = boxFaces(-0.1, 0.32, 0.16, 0.66, 0.11, 0.08, "#7fd4ff", "#e0f7ff", 0.78);
  return transformScene(
    { faces: [...slab, ...header, ...bar1, ...bar2, ...bar3, ...bar4], lines: [] },
    (p) => rotX(rotY(p, angle), 0.22),
  );
}

function buildAccessory(angle: number): Scene {
  const outer = transformScene(
    { faces: boxFaces(0, 0, 0, 1.18, 1.18, 1.18, "#3e2a14", "#f4c06c", 0.36), lines: [] },
    (p) => rotZ(rotX(rotY(p, angle), 0.55), 0.32),
  );
  const inner = transformScene(
    { faces: octaFaces(0.56, "#e8a848", "#fff0cf", 0.92), lines: [] },
    (p) => rotX(rotY(p, -angle * 1.35), -0.45),
  );
  return { faces: [...outer.faces, ...inner.faces], lines: [] };
}

/**
 * 5. Verification: Dual interlocked 3D parity prisms (PS2 EE reference vs native Rust)
 *    inside a tilted geometric calibration ring with an emerald-cyan check core.
 */
function buildVerification(angle: number, pulsePhase: number): Scene {
  const pulse = isReducedMotion() ? 0 : Math.sin(pulsePhase) * 0.06;
  // Two mirrored side-by-side 3D parity bars representing EE interpreter <-> native Rust check
  const leftPrism = boxFaces(-0.34, 0, 0, 0.34, 0.96 + pulse, 0.34, "#2d7cc8", "#c8ecff", 0.86);
  const rightPrism = boxFaces(0.34, 0, 0, 0.34, 0.96 - pulse, 0.34, "#2ca86c", "#c8ffe4", 0.88);
  // Central emerald verification diamond linking both halves
  const core = octaFaces(0.32, "#3fb97a", "#e6fff2", 0.95, [0, 0, 0]);
  // Crisp geometric calibration ring + cross-link line
  const ring = ringLines(1.12, 6, ["#3fb97a", "#7fd4ff", "#3fb97a"], 0.42, 0.2, -angle * 0.55, 0.88, 1.8);
  const links: Line[] = [
    { a: [-0.55, 0, 0], b: [0.55, 0, 0], color: "#d6fff0", alpha: 0.85, width: 1.4 },
    ...ring,
  ];
  return transformScene({ faces: [...leftPrism, ...rightPrism, ...core], lines: links }, (p) =>
    rotX(rotY(p, angle), 0.3),
  );
}

function buildData(angle: number, boost: number): Scene {
  const volColors = ["#3cc8dc", "#a88af5", "#e8a848", "#e06478"];
  const spread = 0.34 + boost * 0.05;
  const faces: Face[] = [];
  for (let i = 0; i < 4; i++) {
    const y = (i - 1.5) * spread;
    faces.push(...boxFaces(0, y, 0, 1.18, 0.16, 0.86, volColors[i], "#eef7ff", 0.88));
  }
  return transformScene({ faces, lines: [] }, (p) => rotX(rotY(p, angle), 0.44));
}

/** 7. Modding: seven cubes of a block, and the eighth, another's, on its way into its corner. */
function buildModding(angle: number, bobPhase: number, boost: number): Scene {
  const away = 0.17 - boost * 0.12 + (isReducedMotion() ? 0 : Math.sin(bobPhase) * 0.05);
  const faces: Face[] = [];
  for (let i = 0; i < 8; i++) {
    const at = [i & 1, i & 2, i & 4].map((b) => (b ? 0.33 : -0.33));
    const own = i === 7;
    const [x, y, z] = at.map((c) => (own ? c + away : c));
    faces.push(...boxFaces(x, y, z, 0.6, 0.6, 0.6, own ? "#e8a848" : "#5b45a0", own ? "#fff0cf" : "#d3c4ff", own ? 0.96 : 0.86));
  }
  return transformScene({ faces, lines: [] }, (p) => rotX(rotY(p, angle), 0.5));
}

function buildScene(kind: AppId, angle: number, pulsePhase: number, bobPhase: number, boost: number): Scene {
  switch (kind) {
    case "world": return buildWorld(angle);
    case "mailer": return buildMailer(angle, bobPhase);
    case "news": return buildNews(angle);
    case "accessory": return buildAccessory(angle);
    case "verification": return buildVerification(angle, pulsePhase);
    case "data": return buildData(angle, boost);
    case "modding": return buildModding(angle, bobPhase, boost);
  }
}

function shadeHex(hex: string, factor: number): string {
  const n = parseInt(hex.slice(1), 16);
  const r = Math.min(255, Math.max(0, Math.round(((n >> 16) & 255) * factor)));
  const g = Math.min(255, Math.max(0, Math.round(((n >> 8) & 255) * factor)));
  const b = Math.min(255, Math.max(0, Math.round((n & 255) * factor)));
  return `rgb(${r},${g},${b})`;
}

const iconStyles = css`
  :host {
    display: inline-block;
    width: var(--icon-size, 52px);
    height: var(--icon-size, 52px);
    flex-shrink: 0;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }
`;

const SEED_OFFSET: Record<AppId, number> = {
  world: 0.4,
  mailer: 1.2,
  news: 2.1,
  accessory: 3.0,
  verification: 4.1,
  data: 5.2,
  modding: 0.8,
};

@component("pa-icon3d")
@styles(iconStyles)
export class Icon3D extends LoomElement {
  @prop accessor kind: AppId = "world";
  @prop accessor active = false;
  @prop accessor focused = false;

  private canvas?: HTMLCanvasElement;
  private angle = 0;
  private pulsePhase = 0;
  private bobPhase = 0;
  private boost = 0;
  private offMotion?: () => void;

  update() {
    if (!this.canvas) {
      const c = document.createElement("canvas");
      c.setAttribute("aria-hidden", "true");
      this.canvas = c;
    }
    return this.canvas;
  }

  @mount
  onMount() {
    const seed = SEED_OFFSET[this.kind] ?? 0;
    this.angle = seed;
    this.pulsePhase = seed;
    this.bobPhase = seed;
    this.offMotion = reducedMotion.subscribe(() => this.draw());
    register(this);
    this.draw();
  }

  @unmount
  onUnmount() {
    this.offMotion?.();
    unregister(this);
  }

  frame(dt: number, still: boolean) {
    const target = this.active || this.focused ? 1 : 0;
    this.boost += (target - this.boost) * Math.min(1, dt * 5);
    if (!still) {
      // Smoothly integrate angular velocity so hover never causes a sudden spin jump
      this.angle += dt * (0.36 + this.boost * 0.24);
      this.pulsePhase += dt * (1.8 + this.boost * 0.7);
      this.bobPhase += dt * 1.35;
    }
    this.draw();
  }

  private draw() {
    const c = this.canvas;
    if (!c) return;
    const rect = this.getBoundingClientRect();
    const size = Math.max(32, Math.round(rect.width || 52));
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const px = Math.round(size * dpr);
    if (c.width !== px || c.height !== px) {
      c.width = px;
      c.height = px;
    }
    const g = c.getContext("2d");
    if (!g) return;

    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, size, size);

    const cx = size / 2;
    const bob = isReducedMotion() ? 0 : Math.sin(this.bobPhase) * (1.4 + this.boost * 0.6);
    const cy = size / 2 + bob;
    const zoom = size * (1.08 + this.boost * 0.08);
    const camZ = 3.7;

    const project = (p: Vec3): [number, number, number] => {
      const s = zoom / (camZ - p[2]);
      return [cx + p[0] * s, cy + p[1] * s, p[2]];
    };

    const scene = buildScene(this.kind, this.angle, this.pulsePhase, this.bobPhase, this.boost);

    // Light vector from top-left-front
    const light: Vec3 = [-0.45, -0.65, 0.72];
    const lightLen = Math.hypot(...light);

    type DrawCmd =
      | { kind: "face"; z: number; face: Face; proj: [number, number, number][] }
      | { kind: "line"; z: number; line: Line; pa: [number, number, number]; pb: [number, number, number] };

    const cmds: DrawCmd[] = [];
    for (const face of scene.faces) {
      const proj = face.pts.map(project);
      const z = face.pts.reduce((acc, p) => acc + p[2], 0) / face.pts.length;
      cmds.push({ kind: "face", z, face, proj });
    }
    for (const line of scene.lines) {
      const pa = project(line.a);
      const pb = project(line.b);
      cmds.push({ kind: "line", z: (line.a[2] + line.b[2]) / 2, line, pa, pb });
    }

    // Painter's sort back-to-front
    cmds.sort((a, b) => a.z - b.z);

    // Soft radial aura behind selected/active 3D sculpture
    if (this.boost > 0.04) {
      const aura = g.createRadialGradient(cx, cy, 2, cx, cy, size * 0.48);
      aura.addColorStop(0, `rgba(127, 212, 255, ${(0.28 * this.boost).toFixed(3)})`);
      aura.addColorStop(1, "rgba(127, 212, 255, 0)");
      g.fillStyle = aura;
      g.fillRect(0, 0, size, size);
    }

    for (const cmd of cmds) {
      if (cmd.kind === "face") {
        const { face, proj } = cmd;
        const n = normal(face.pts);
        const dot = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]) / lightLen;
        const shade = face.unlit ? 1 : 0.62 + Math.abs(dot) * 0.48 + this.boost * 0.14;
        g.beginPath();
        g.moveTo(proj[0][0], proj[0][1]);
        for (let i = 1; i < proj.length; i++) g.lineTo(proj[i][0], proj[i][1]);
        g.closePath();
        g.globalAlpha = Math.min(1, face.alpha + this.boost * 0.12);
        g.fillStyle = shadeHex(face.fill, shade);
        g.fill();
        g.globalAlpha = Math.min(1, 0.72 + this.boost * 0.25);
        g.strokeStyle = face.stroke;
        g.lineWidth = face.lineWidth ?? 1;
        g.lineJoin = "round";
        g.stroke();
      } else {
        const { line, pa, pb } = cmd;
        g.beginPath();
        g.moveTo(pa[0], pa[1]);
        g.lineTo(pb[0], pb[1]);
        g.globalAlpha = Math.min(1, line.alpha + this.boost * 0.1);
        g.strokeStyle = line.color;
        g.lineWidth = (line.width ?? 1.5) * (0.85 + (cmd.z + 1.4) * 0.14);
        g.lineCap = "round";
        g.stroke();
      }
    }
    g.globalAlpha = 1;
  }
}

// Keep unused-helper lint happy if scale is trimmed later
void scale;
