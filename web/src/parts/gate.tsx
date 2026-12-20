import { LoomElement, component, styles, css, query, observer, animationFrame, mount, unmount } from "@toyz/loom";
import { VOLUMES, chosen, wallpaper, scanlines, reducedMotion, isReducedMotion, type Wallpaper } from "../data";

/**
 * Four rich, procedural 3D cleanroom `.hack//IMOQ` geometric worlds in `<pa-gate>`:
 * 1. twilight (ALTIMIT Amber):
 *    - 3D perspective golden cyber-wave terrain stretching to a glowing twilight horizon
 *    - Monumental tilted 3D Chaos-Gate astrolabe (counter-rotating 3D rings, rune ticks,
 *      4 volume arcs & faceted crystal core) + warm diagonal volumetric light shafts
 *    - Drifting 3D depth-sorted golden data motes & dark left architectural shadow
 * 2. midnight (ALTIMIT Midnight — Chaos Gate):
 *    - True 3D perspective rotating cylindrical hyperspace tunnel with glowing fiber rails,
 *      segmented receding rings, and streaking volume-coloured photon packets
 *    - Tilted 3D Chaos-Gate glyph rings & faceted glass diamond core
 * 3. signal (Carrier Signal — Data Drain Phase):
 *    - 3D perspective undulating harmonic ribbon topography with glowing crest nodes
 *    - Giant slowly tumbling 3D wireframe icosahedron + counter-tilted orbital phase rings
 *    - Subtle periodic chromatic phase-glitch pulses
 * 4. network (Root Town Server Mesh):
 *    - True 3D rotating constellation of 68 depth-sorted nodes & geodesic links
 *    - Multi-segment glowing data packets zipping in 3D with arrival shockwave rings
 *    - Five orbiting server beacons (Δ Mac Anu, Θ Dun Loireag, Λ Carmina Gadelica, Σ Fort Ouph, Ω Lia Fail)
 *
 * Switching wallpapers in Accessory triggers a crisp `.hack//` digital scan-dissolve transition.
 */

const COLORS = VOLUMES.map((v) => v.color);
const GLASS = "#7fd4ff";

type Vec3 = [number, number, number];

interface NetNode { p: Vec3; flash: number; beacon?: string }
interface NetPacket { edge: number; at: number; speed: number; back: boolean; color: number }
interface Mote { x: number; y: number; z: number; size: number; speed: number; color: number }
interface TunnelStreak { lane: number; z: number; speed: number; color: number }

const SERVERS: [string, string][] = [
  ["Δ", "MAC ANU"],
  ["Θ", "DUN LOIREAG"],
  ["Λ", "CARMINA"],
  ["Σ", "FORT OUPH"],
  ["Ω", "LIA FAIL"],
];

// Unit icosahedron geometry for Carrier Signal's 3D phase core
const PHI = (1 + Math.sqrt(5)) / 2;
const ICO_VERTS: Vec3[] = (
  [
    [-1, PHI, 0], [1, PHI, 0], [-1, -PHI, 0], [1, -PHI, 0],
    [0, -1, PHI], [0, 1, PHI], [0, -1, -PHI], [0, 1, -PHI],
    [PHI, 0, -1], [PHI, 0, 1], [-PHI, 0, -1], [-PHI, 0, 1],
  ] as Vec3[]
).map(([x, y, z]) => {
  const l = Math.hypot(x, y, z);
  return [x / l, y / l, z / l] as Vec3;
});

const ICO_FACES: [number, number, number][] = [
  [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
  [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
  [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
  [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
];

const ICO_EDGES: [number, number][] = (() => {
  const seen = new Set<string>();
  const out: [number, number][] = [];
  for (const [a, b, c] of ICO_FACES) {
    for (const [u, v] of [[a, b], [b, c], [c, a]]) {
      const k = u < v ? `${u}-${v}` : `${v}-${u}`;
      if (!seen.has(k)) {
        seen.add(k);
        out.push([u, v]);
      }
    }
  }
  return out;
})();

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

const gateStyles = css`
  :host {
    display: block;
    position: absolute;
    inset: 0;
    overflow: hidden;
    background:
      radial-gradient(ellipse 64% 64% at 68% 48%, #173a6470 0%, #0b1b3238 48%, #04091300 80%),
      linear-gradient(165deg, #040812 0%, #0a1426 50%, #121830 78%, #050912 100%);
  }
  :host([wall="twilight"]) {
    background:
      radial-gradient(ellipse 62% 58% at 72% 46%, #f4b65c62 0%, #c45c3034 40%, #090a1200 76%),
      linear-gradient(154deg, #080912 0%, #171123 22%, #3d1c2b 42%, #8e422e 58%, #cf823b 69%, #743429 84%, #100b17 100%);
  }
  :host([wall="midnight"]) {
    background:
      radial-gradient(ellipse 60% 60% at 70% 48%, #287ec272 0%, #10356348 42%, #050b1600 78%),
      linear-gradient(162deg, #040914 0%, #081529 44%, #0d2444 72%, #050a14 100%);
  }
  :host([wall="signal"]) {
    background:
      radial-gradient(ellipse 66% 54% at 66% 36%, #52299e68 0%, #1c104048 48%, #07051200 82%),
      linear-gradient(170deg, #060411 0%, #120b2a 48%, #1d1142 74%, #080514 100%);
  }
  :host([scanlines])::after {
    content: "";
    position: absolute;
    inset: 0;
    pointer-events: none;
    background: repeating-linear-gradient(to bottom, #00000000 0 2px, #0000001e 2px 3px);
  }
  canvas { display: block; width: 100%; height: 100%; }
`;

@component("pa-gate")
@styles(gateStyles)
export class Gate extends LoomElement {
  @query<HTMLCanvasElement>("canvas") accessor canvas!: HTMLCanvasElement;

  private w = 0;
  private h = 0;
  private dpr = 1;
  private t = 0;
  private lean = { x: 0, y: 0 };
  private aim = { x: 0, y: 0 };
  private tint = -1;
  private paper: Wallpaper = wallpaper.peek();
  private seen = true;
  private glitch = 0;
  private nextSignalGlitch = 6.5;

  private motes: Mote[] = [];
  private streaks: TunnelStreak[] = [];
  private netNodes: NetNode[] = [];
  private netEdges: [number, number][] = [];
  private netPackets: NetPacket[] = [];
  private netRand = seeded(0x2e4ac);

  private io?: IntersectionObserver;
  private offs: (() => void)[] = [];

  update() {
    const c = document.createElement("canvas");
    c.setAttribute("loom-keep", "");
    c.setAttribute("aria-hidden", "true");
    return c;
  }

  private onPointer = (e: PointerEvent) => {
    this.aim.x = (e.clientX / innerWidth - 0.5) * 2;
    this.aim.y = (e.clientY / innerHeight - 0.5) * 2;
  };

  @mount
  start() {
    addEventListener("pointermove", this.onPointer, { passive: true });
    this.io = new IntersectionObserver(([e]) => (this.seen = e.isIntersecting));
    this.io.observe(this);
    this.setAttribute("wall", this.paper);
    this.toggleAttribute("scanlines", scanlines.peek());
    this.initSceneData();
    this.offs.push(
      chosen.subscribe(() => {
        if (isReducedMotion()) this.draw();
      }),
      wallpaper.subscribe((w) => {
        this.paper = w;
        this.setAttribute("wall", w);
        this.glitch = isReducedMotion() ? 0 : 0.36;
        this.draw();
      }),
      scanlines.subscribe((on) => this.toggleAttribute("scanlines", on)),
      reducedMotion.subscribe(() => this.draw()),
    );
  }

  @unmount
  stop() {
    removeEventListener("pointermove", this.onPointer);
    this.io?.disconnect();
    this.offs.forEach((off) => off());
  }

  private initSceneData() {
    // 3D floating golden/cyan data motes
    const rm = seeded(0x77aa);
    this.motes = Array.from({ length: 56 }, () => ({
      x: (rm() - 0.5) * 3.6,
      y: (rm() - 0.5) * 2.2,
      z: 0.4 + rm() * 4.4,
      size: 1.4 + rm() * 3.2,
      speed: 0.22 + rm() * 0.48,
      color: Math.floor(rm() * 4),
    }));

    // Hyperspace tunnel photon streaks
    const rs = seeded(0x311e);
    this.streaks = Array.from({ length: 28 }, () => ({
      lane: Math.floor(rs() * 16),
      z: 0.5 + rs() * 6.5,
      speed: 1.6 + rs() * 2.2,
      color: Math.floor(rs() * 4),
    }));

    // 3D Root Town Server Constellation (68 nodes on concentric 3D shells + 5 server beacons)
    const rn = this.netRand;
    const nodes: NetNode[] = [];
    for (let i = 0; i < 63; i++) {
      const u = rn() * 2 - 1;
      const theta = rn() * Math.PI * 2;
      const rad = 0.75 + rn() * 1.15;
      const s = Math.sqrt(Math.max(0, 1 - u * u));
      nodes.push({
        p: [Math.cos(theta) * s * rad, u * rad * 0.72, Math.sin(theta) * s * rad],
        flash: 0,
      });
    }
    // Add the 5 named `.hack//IMOQ` Root Town server beacons evenly around an equatorial ring
    for (let i = 0; i < SERVERS.length; i++) {
      const a = (i / SERVERS.length) * Math.PI * 2;
      nodes.push({
        p: [Math.cos(a) * 1.45, Math.sin(a * 2) * 0.26, Math.sin(a) * 1.45],
        flash: 0.4,
        beacon: `${SERVERS[i][0]} ${SERVERS[i][1]}`,
      });
    }
    this.netNodes = nodes;

    const tied = new Set<string>();
    const edges: [number, number][] = [];
    nodes.forEach((a, i) => {
      const near = nodes
        .map((b, j) => ({
          j,
          d: (a.p[0] - b.p[0]) ** 2 + (a.p[1] - b.p[1]) ** 2 + (a.p[2] - b.p[2]) ** 2,
        }))
        .filter((n) => n.j !== i)
        .sort((p, q) => p.d - q.d)
        .slice(0, a.beacon ? 3 : 2);
      for (const { j } of near) {
        const key = i < j ? `${i}-${j}` : `${j}-${i}`;
        if (tied.has(key)) continue;
        tied.add(key);
        edges.push([i, j]);
      }
    });
    this.netEdges = edges;
    this.netPackets = Array.from({ length: 28 }, () => this.makePacket(rn()));
  }

  private makePacket(at = 0): NetPacket {
    const r = this.netRand;
    return {
      edge: Math.floor(r() * Math.max(1, this.netEdges.length)),
      at,
      speed: 0.28 + r() * 0.48,
      back: r() < 0.5,
      color: Math.floor(r() * 4),
    };
  }

  @observer("resize")
  resize(entry: ResizeObserverEntry) {
    this.w = entry.contentRect.width;
    this.h = entry.contentRect.height;
    const budget = Math.sqrt(1_600_000 / Math.max(1, this.w * this.h));
    this.dpr = Math.min(devicePixelRatio || 1, 1.25, budget);
    this.canvas.width = Math.round(this.w * this.dpr);
    this.canvas.height = Math.round(this.h * this.dpr);
    this.draw();
  }

  @animationFrame
  tick(dt: number) {
    if (isReducedMotion() || !this.seen || !this.w) return;
    const step = Math.min(dt, 0.05);
    this.t += step;
    this.lean.x += (this.aim.x - this.lean.x) * Math.min(1, step * 1.9);
    this.lean.y += (this.aim.y - this.lean.y) * Math.min(1, step * 1.9);

    for (const m of this.motes) {
      m.z -= m.speed * step;
      if (m.z <= 0.3) m.z = 4.8;
    }
    for (const s of this.streaks) {
      s.z -= s.speed * step;
      if (s.z <= 0.45) s.z = 7.0;
    }
    for (const p of this.netPackets) {
      p.at += p.speed * step;
      if (p.at < 1) continue;
      const [a, b] = this.netEdges[p.edge];
      this.netNodes[p.back ? a : b].flash = 1;
      Object.assign(p, this.makePacket());
    }
    for (const n of this.netNodes) n.flash = Math.max(0, n.flash - step * 1.4);

    if (this.glitch > 0) this.glitch = Math.max(0, this.glitch - step);
    if (this.paper === "signal") {
      this.nextSignalGlitch -= step;
      if (this.nextSignalGlitch <= 0) {
        this.glitch = 0.16;
        this.nextSignalGlitch = 6 + Math.random() * 7;
      }
    }
    this.draw();
  }

  private lit(q: number) {
    return this.tint < -0.5 ? 1 : Math.max(0.16, 1 - Math.abs(q - this.tint) * 1.5);
  }

  private draw() {
    const g = this.canvas.getContext("2d");
    if (!g || !this.w) return;
    const pick = chosen.peek();
    const still = isReducedMotion();
    this.tint = still ? pick : this.tint + (pick - this.tint) * 0.06;
    g.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    g.clearRect(0, 0, this.w, this.h);
    g.lineWidth = 1;

    switch (this.paper) {
      case "midnight":
        this.drawChaosGateTunnel(g);
        break;
      case "signal":
        this.drawDataDrainSignal(g);
        break;
      case "network":
        this.drawServerNetwork3D(g);
        break;
      default:
        this.drawAltimitAmber3D(g);
        break;
    }

    // Crisp `.hack//` digital phase-dissolve on wallpaper switch (or subtle Signal pulse)
    if (!still && this.glitch > 0) {
      this.drawDigitalGlitch(g);
    }
  }

  /**
   * 1. ALTIMIT AMBER (`twilight`) — Signature `.hack//Infection` 3D Cyber-Horizon & Astrolabe:
   *    - Volumetric diagonal amber/pearl light shafts
   *    - True 3D perspective undulating golden cyber-wave terrain receding into twilight
   *    - Monumental counter-tilted 3D Chaos-Gate astrolabe (nested 3D rings, ticks, 4 volume arcs, crystal core)
   *    - Drifting 3D golden data motes & calm dark architectural left shadow band
   */
  private drawAltimitAmber3D(g: CanvasRenderingContext2D) {
    const { w, h, t } = this;
    const lx = this.lean.x * 16;
    const ly = this.lean.y * 10;
    const cx = w * 0.74 + lx;
    const cy = h * 0.44 + ly;
    const unit = Math.min(w, h) * 0.42;

    // Warm diagonal volumetric light rays streaming through the twilight sky
    g.save();
    g.globalCompositeOperation = "screen";
    g.translate(cx, cy);
    g.rotate(-0.48);
    const rays: [string, number, number, number][] = [
      ["#ffe2a6", -70, 86, 0.12],
      ["#f5a44c", 10, 64, 0.11],
      ["#ff9aa8", 78, 52, 0.07],
      ["#8ce2ff", -124, 44, 0.05],
    ];
    for (let i = 0; i < rays.length; i++) {
      const [col, off, bw, al] = rays[i];
      const y = off + Math.sin(t * 0.2 + i) * 14;
      const grad = g.createLinearGradient(-w * 0.65, y, w * 0.65, y);
      grad.addColorStop(0, withAlpha(col, 0));
      grad.addColorStop(0.5, withAlpha(col, al));
      grad.addColorStop(1, withAlpha(col, 0));
      g.fillStyle = grad;
      g.fillRect(-w * 0.65, y - bw / 2, w * 1.3, bw);
    }
    g.restore();

    // True 3D perspective golden cyber-wave terrain plane across the lower half
    const focal = Math.min(w, h) * 0.92;
    const hzX = w * 0.68 + lx * 0.7;
    const hzY = h * 0.56 + ly * 0.5;
    const terrainProj = (x: number, y: number, z: number): [number, number] => {
      const s = focal / Math.max(0.25, z);
      return [hzX + x * s, hzY + y * s];
    };

    const cols = 18;
    const rows = 14;
    const gridPts: [number, number][][] = [];
    for (let r = 0; r < rows; r++) {
      const z = 0.85 + r * 0.42 - ((t * 0.48) % 0.42);
      const rowArr: [number, number][] = [];
      for (let c = 0; c <= cols; c++) {
        const x = (c - cols / 2) * 0.42;
        const y = 0.88 + Math.sin(x * 1.15 + t * 0.75) * 0.14 * Math.cos(z * 0.65 - t * 0.55);
        rowArr.push(terrainProj(x, y, z));
      }
      gridPts.push(rowArr);
    }
    // Depth-faded lateral contour waves
    for (let r = rows - 1; r >= 0; r--) {
      const depthFade = Math.sin(((r + 0.5) / rows) * Math.PI);
      g.strokeStyle = `rgba(255, 214, 146, ${(depthFade * 0.34).toFixed(3)})`;
      g.lineWidth = r < 3 ? 1.4 : 0.9;
      g.beginPath();
      for (let c = 0; c <= cols; c++) {
        const [px, py] = gridPts[r][c];
        if (c === 0) g.moveTo(px, py);
        else g.lineTo(px, py);
      }
      g.stroke();
    }
    // Longitudinal perspective terrain rails
    g.strokeStyle = "rgba(255, 198, 122, 0.14)";
    g.lineWidth = 0.85;
    for (let c = 0; c <= cols; c += 2) {
      g.beginPath();
      for (let r = 0; r < rows; r++) {
        const [px, py] = gridPts[r][c];
        if (r === 0) g.moveTo(px, py);
        else g.lineTo(px, py);
      }
      g.stroke();
    }

    // Monumental 3D tilted Chaos-Gate Astrolabe floating majestically over the horizon
    const astZoom = unit * 2.15;
    const camZ = 4.3;
    const astProj = (p: Vec3): [number, number, number] => {
      const s = astZoom / (camZ - p[2]);
      return [cx + p[0] * s, cy + p[1] * s, p[2]];
    };

    const drawRing3D = (
      rad: number,
      segs: number,
      rx: number,
      ry: number,
      rz: number,
      color: string,
      alpha: number,
      lw = 1.2,
      ticks = false,
      volArcs = false,
    ) => {
      const pts: [number, number, number][] = [];
      for (let i = 0; i <= segs; i++) {
        const a = (i / segs) * Math.PI * 2;
        const v = rotZ(rotX(rotY([Math.cos(a) * rad, 0, Math.sin(a) * rad], ry), rx), rz);
        pts.push(astProj(v));
      }
      for (let i = 0; i < segs; i++) {
        const p0 = pts[i], p1 = pts[i + 1];
        const depthMul = 0.45 + Math.max(0, (p0[2] + rad) / (rad * 2)) * 0.55;
        if (volArcs) {
          const q = Math.floor((i / segs) * 4) % 4;
          const local = ((i / segs) * 4) % 1;
          if (local < 0.08 || local > 0.92) continue;
          g.strokeStyle = withAlpha(COLORS[q], alpha * depthMul * this.lit(q));
          g.lineWidth = lw * (0.8 + depthMul * 0.6);
        } else {
          g.strokeStyle = withAlpha(color, alpha * depthMul);
          g.lineWidth = lw;
        }
        g.beginPath();
        g.moveTo(p0[0], p0[1]);
        g.lineTo(p1[0], p1[1]);
        g.stroke();

        if (ticks && i % 2 === 0) {
          const a = (i / segs) * Math.PI * 2;
          const outR = i % 10 === 0 ? rad * 1.09 : rad * 1.045;
          const t0 = astProj(rotZ(rotX(rotY([Math.cos(a) * rad, 0, Math.sin(a) * rad], ry), rx), rz));
          const t1 = astProj(rotZ(rotX(rotY([Math.cos(a) * outR, 0, Math.sin(a) * outR], ry), rx), rz));
          g.strokeStyle = withAlpha(color, alpha * 0.85 * depthMul);
          g.lineWidth = i % 10 === 0 ? 1.3 : 0.8;
          g.beginPath();
          g.moveTo(t0[0], t0[1]);
          g.lineTo(t1[0], t1[1]);
          g.stroke();
        }
      }
    };

    // Outer graduated degree ring, middle 4-volume orbital ring, inner counter-tilted gyroscope
    drawRing3D(1.52, 80, 0.96 + this.lean.y * 0.12, t * 0.08, 0.24, "#ffe2ad", 0.44, 1.1, true, false);
    drawRing3D(1.18, 64, 1.12 - this.lean.y * 0.1, -t * 0.14, -0.32, "#ffffff", 0.82, 2.6, false, true);
    drawRing3D(0.84, 48, 0.52, t * 0.22, 0.58, "#f7c478", 0.36, 1.0, false, false);

    // Breathing faceted crystal octahedron core inside the astrolabe
    const cr = 0.26 + Math.sin(t * 1.4) * 0.015;
    const coreGlow = g.createRadialGradient(cx, cy, 0, cx, cy, unit * 0.52);
    coreGlow.addColorStop(0, "rgba(255, 232, 184, 0.42)");
    coreGlow.addColorStop(0.5, "rgba(236, 154, 68, 0.14)");
    coreGlow.addColorStop(1, "rgba(236, 154, 68, 0)");
    g.fillStyle = coreGlow;
    g.fillRect(cx - unit * 0.55, cy - unit * 0.55, unit * 1.1, unit * 1.1);

    const spinCore = (p: Vec3) => rotX(rotY(p, t * 0.45), 0.35);
    const cTop = astProj(spinCore([0, -cr, 0]));
    const cBot = astProj(spinCore([0, cr, 0]));
    const cEq = ([[cr, 0, 0], [0, 0, cr], [-cr, 0, 0], [0, 0, -cr]] as Vec3[]).map((p) => astProj(spinCore(p)));
    for (let i = 0; i < 4; i++) {
      const a = cEq[i], b = cEq[(i + 1) % 4];
      g.beginPath();
      g.moveTo(cTop[0], cTop[1]); g.lineTo(a[0], a[1]); g.lineTo(b[0], b[1]); g.closePath();
      g.fillStyle = "rgba(255, 236, 198, 0.22)";
      g.fill();
      g.strokeStyle = "rgba(255, 240, 210, 0.72)";
      g.lineWidth = 1.1;
      g.stroke();

      g.beginPath();
      g.moveTo(cBot[0], cBot[1]); g.lineTo(b[0], b[1]); g.lineTo(a[0], a[1]); g.closePath();
      g.fillStyle = "rgba(232, 152, 68, 0.18)";
      g.fill();
      g.strokeStyle = "rgba(255, 224, 170, 0.55)";
      g.stroke();
    }

    // Drifting 3D golden/amber data motes
    for (const m of this.motes) {
      const s = focal / Math.max(0.25, m.z);
      const px = cx + m.x * s * 0.65;
      const py = cy + m.y * s * 0.55;
      if (px < -10 || px > w + 10 || py < -10 || py > h + 10) continue;
      const al = Math.max(0, Math.min(0.68, (4.8 - m.z) * 0.16 * Math.min(1, m.z)));
      const sz = Math.max(1.4, m.size * (1.5 / Math.max(0.6, m.z)));
      g.fillStyle = m.color === 0 ? `rgba(255, 234, 192, ${al.toFixed(3)})` : withAlpha(COLORS[m.color], al * 0.65);
      g.fillRect(Math.round(px - sz / 2), Math.round(py - sz / 2), sz, sz);
    }

    // Calm dark left architectural shadow veil so the 3D left icon rail reads cleanly
    const leftShade = g.createLinearGradient(0, 0, w * 0.3, 0);
    leftShade.addColorStop(0, "rgba(8, 9, 18, 0.84)");
    leftShade.addColorStop(0.55, "rgba(10, 11, 20, 0.42)");
    leftShade.addColorStop(1, "rgba(10, 11, 20, 0)");
    g.fillStyle = leftShade;
    g.fillRect(0, 0, w * 0.3, h);
  }

  /**
   * 2. ALTIMIT MIDNIGHT (`midnight`) — True `.hack//` Chaos Gate Hyperspace Tunnel:
   *    - Rotating 3D cylindrical wireframe tunnel with 16 fiber rails + 16 receding depth rings
   *    - Streaking 3D volume-coloured photon packets racing along tunnel rails
   *    - Counter-rotating 3D Chaos-Gate glyph rings & luminous glass diamond portal core
   */
  private drawChaosGateTunnel(g: CanvasRenderingContext2D) {
    const { w, h, t } = this;
    const cx = w * 0.72 + this.lean.x * 20;
    const cy = h * 0.48 + this.lean.y * 12;
    const focal = Math.min(w, h) * 0.92;
    const cylR = 1.52;
    const zNear = 0.45;
    const zFar = 7.4;

    const tunProj = (x: number, y: number, z: number): [number, number] => {
      const s = focal / Math.max(0.2, z);
      return [cx + x * s, cy + y * s];
    };

    // Portal core halo
    const halo = g.createRadialGradient(cx, cy, 0, cx, cy, Math.min(w, h) * 0.42);
    halo.addColorStop(0, "rgba(186, 238, 255, 0.46)");
    halo.addColorStop(0.35, "rgba(60, 182, 236, 0.18)");
    halo.addColorStop(1, "rgba(10, 30, 62, 0)");
    g.fillStyle = halo;
    g.fillRect(0, 0, w, h);

    // 16 longitudinal twisting tunnel rails
    const lanes = 16;
    for (let m = 0; m < lanes; m++) {
      const a0 = (m / lanes) * Math.PI * 2 + t * 0.08;
      const a1 = a0 + 0.35; // gentle helical twist into depth
      const p0 = tunProj(Math.cos(a0) * cylR, Math.sin(a0) * cylR * 0.82, zNear);
      const p1 = tunProj(Math.cos(a1) * cylR, Math.sin(a1) * cylR * 0.82, zFar);
      const lg = g.createLinearGradient(p0[0], p0[1], p1[0], p1[1]);
      lg.addColorStop(0, "rgba(127, 212, 255, 0.36)");
      lg.addColorStop(0.6, "rgba(60, 200, 220, 0.16)");
      lg.addColorStop(1, "rgba(60, 200, 220, 0)");
      g.strokeStyle = lg;
      g.lineWidth = m % 4 === 0 ? 1.4 : 0.9;
      g.beginPath();
      g.moveTo(p0[0], p0[1]);
      g.lineTo(p1[0], p1[1]);
      g.stroke();
    }

    // 16 receding octagonal-circle depth rings
    const rings = 16;
    for (let i = 0; i < rings; i++) {
      const raw = (i / rings - ((t * 0.22) % 1) + 1) % 1;
      const z = zNear + raw * raw * (zFar - zNear);
      const fade = Math.sin(raw * Math.PI);
      const twist = t * 0.08 + raw * 0.35;
      g.strokeStyle = i % 4 === 0 ? withAlpha(COLORS[i % 4], fade * 0.55 * this.lit(i % 4)) : `rgba(148, 222, 255, ${(fade * 0.36).toFixed(3)})`;
      g.lineWidth = 0.8 + (1 - raw) * 1.5;
      g.beginPath();
      for (let s = 0; s <= lanes; s++) {
        const a = (s / lanes) * Math.PI * 2 + twist;
        const [px, py] = tunProj(Math.cos(a) * cylR, Math.sin(a) * cylR * 0.82, z);
        if (s === 0) g.moveTo(px, py);
        else g.lineTo(px, py);
      }
      g.stroke();
    }

    // Streaking 3D photon packets along the tunnel lanes
    for (const st of this.streaks) {
      const z0 = st.z;
      const z1 = Math.min(zFar, st.z + 0.65);
      const raw0 = (z0 - zNear) / (zFar - zNear);
      const raw1 = (z1 - zNear) / (zFar - zNear);
      const a0 = (st.lane / lanes) * Math.PI * 2 + t * 0.08 + raw0 * 0.35;
      const a1 = (st.lane / lanes) * Math.PI * 2 + t * 0.08 + raw1 * 0.35;
      const p0 = tunProj(Math.cos(a0) * cylR * 0.96, Math.sin(a0) * cylR * 0.78, z0);
      const p1 = tunProj(Math.cos(a1) * cylR * 0.96, Math.sin(a1) * cylR * 0.78, z1);
      const fade = Math.sin(Math.max(0, Math.min(1, raw0)) * Math.PI);
      g.strokeStyle = withAlpha(COLORS[st.color], fade * 0.88 * this.lit(st.color));
      g.lineWidth = 1.4 + (1 - raw0) * 1.8;
      g.beginPath();
      g.moveTo(p0[0], p0[1]);
      g.lineTo(p1[0], p1[1]);
      g.stroke();
    }

    // Central glass Chaos-Gate diamond & 4 volume quarter-arcs
    const unit = Math.min(w, h) * 0.28;
    g.lineWidth = 2.6;
    for (let q = 0; q < 4; q++) {
      const start = t * 0.16 + (q * Math.PI) / 2 + 0.14;
      g.strokeStyle = withAlpha(COLORS[q], 0.88 * this.lit(q));
      g.beginPath();
      g.arc(cx, cy, unit * 0.72, start, start + Math.PI / 2 - 0.28);
      g.stroke();
    }
    const k = unit * 0.12 + Math.sin(t * 1.8) * 2;
    diamond(g, cx, cy, k, "#e2f5ff");
    diamond(g, cx, cy, k * 0.5, "#2b7de9");
  }

  /**
   * 3. CARRIER SIGNAL (`signal`) — `.hack//` Data Drain Phase Topography & 3D Icosahedron:
   *    - 3D tilted undulating violet/cyan harmonic ribbon mesh with luminous crest nodes
   *    - Giant slowly tumbling 3D wireframe icosahedron + counter-tilted phase rings
   */
  private drawDataDrainSignal(g: CanvasRenderingContext2D) {
    const { w, h, t } = this;
    const cx = w * 0.7 + this.lean.x * 18;
    const cy = h * 0.42 + this.lean.y * 10;
    const focal = Math.min(w, h) * 0.88;

    const proj = (p: Vec3, oy = 0): [number, number] => {
      const s = focal / Math.max(0.3, 4.2 - p[2]);
      return [cx + p[0] * s, cy + oy + p[1] * s];
    };

    // 3D undulating harmonic wave mesh across lower stage
    const rows = 16;
    const cols = 26;
    for (let r = rows - 1; r >= 0; r--) {
      const z = -2.4 + (r / rows) * 4.4;
      const fade = Math.sin(((r + 0.5) / rows) * Math.PI);
      const isAccent = r % 4 === 0;
      g.strokeStyle = isAccent
        ? withAlpha("#3cc8dc", fade * 0.5)
        : withAlpha("#b89aff", fade * 0.36);
      g.lineWidth = isAccent ? 1.5 : 1;
      g.beginPath();
      for (let c = 0; c <= cols; c++) {
        const x = (c - cols / 2) * 0.28;
        const amp = Math.sin(x * 1.2 + t * 1.15 + r * 0.5) * Math.cos(z * 0.85 - t * 0.7) * 0.28;
        const p = proj(rotX([x, 0.88 + amp, z], 0.22), 0);
        if (c === 0) g.moveTo(p[0], p[1]);
        else g.lineTo(p[0], p[1]);
        // Luminous data node at harmonic crests
        if (isAccent && c % 4 === 0 && amp < -0.1) {
          g.fillStyle = "rgba(235, 224, 255, 0.78)";
          g.fillRect(p[0] - 1.5, p[1] - 1.5, 3, 3);
        }
      }
      g.stroke();
    }

    // Giant slowly tumbling 3D icosahedron core
    const rad = 0.92;
    const tVerts = ICO_VERTS.map((v) => {
      const r = rotZ(rotX(rotY([v[0] * rad, v[1] * rad, v[2] * rad], t * 0.24), 0.4 + this.lean.y * 0.2), t * 0.11);
      return { v: r, p: proj(r, -h * 0.05) };
    });

    // Subtle translucent crystal faces on front hemisphere
    for (const [a, b, c] of ICO_FACES) {
      const za = tVerts[a].v[2], zb = tVerts[b].v[2], zc = tVerts[c].v[2];
      const avgZ = (za + zb + zc) / 3;
      if (avgZ < -0.1) continue;
      g.beginPath();
      g.moveTo(tVerts[a].p[0], tVerts[a].p[1]);
      g.lineTo(tVerts[b].p[0], tVerts[b].p[1]);
      g.lineTo(tVerts[c].p[0], tVerts[c].p[1]);
      g.closePath();
      g.fillStyle = `rgba(168, 138, 245, ${(0.06 + Math.max(0, avgZ) * 0.1).toFixed(3)})`;
      g.fill();
    }
    // Crisp icosahedron wireframe edges
    for (const [u, v] of ICO_EDGES) {
      const avgZ = (tVerts[u].v[2] + tVerts[v].v[2]) / 2;
      const al = 0.18 + Math.max(0, (avgZ + 1) * 0.32);
      g.strokeStyle = `rgba(218, 202, 255, ${al.toFixed(3)})`;
      g.lineWidth = avgZ > 0 ? 1.35 : 0.85;
      g.beginPath();
      g.moveTo(tVerts[u].p[0], tVerts[u].p[1]);
      g.lineTo(tVerts[v].p[0], tVerts[v].p[1]);
      g.stroke();
    }

    // Two counter-tilted 3D phase rings around the icosahedron
    for (let ring = 0; ring < 2; ring++) {
      const rR = ring === 0 ? 1.32 : 1.54;
      const col = ring === 0 ? "#a88af5" : "#3cc8dc";
      g.strokeStyle = withAlpha(col, 0.52);
      g.lineWidth = ring === 0 ? 1.6 : 1.1;
      g.beginPath();
      for (let i = 0; i <= 56; i++) {
        const a = (i / 56) * Math.PI * 2;
        const pt = rotZ(
          rotX(rotY([Math.cos(a) * rR, 0, Math.sin(a) * rR], t * (ring === 0 ? 0.32 : -0.22)), ring === 0 ? 0.65 : -0.78),
          ring === 0 ? 0.35 : -0.25,
        );
        const [px, py] = proj(pt, -h * 0.05);
        if (i === 0) g.moveTo(px, py);
        else g.lineTo(px, py);
      }
      g.stroke();
    }
  }

  /**
   * 4. NETWORK (`network`) — 3D Root Town Server Constellation (`Δ · Θ · Λ · Σ · Ω`):
   *    - 68 3D rotating nodes & depth-sorted geodesic edges
   *    - Glowing 3D data-packet trails with expanding arrival rings
   *    - Five orbiting `.hack//IMOQ` Root Town server beacons
   */
  private drawServerNetwork3D(g: CanvasRenderingContext2D) {
    const { w, h, t } = this;
    const cx = w * 0.68 + this.lean.x * 16;
    const cy = h * 0.5 + this.lean.y * 10;
    const zoom = Math.min(w, h) * 0.82;
    const camZ = 4.4;

    const spinY = t * 0.14 + this.lean.x * 0.35;
    const tiltX = 0.24 + this.lean.y * 0.2;

    const projNodes = this.netNodes.map((n) => {
      const r = rotX(rotY(n.p, spinY), tiltX);
      const s = zoom / Math.max(0.4, camZ - r[2]);
      return { x: cx + r[0] * s, y: cy + r[1] * s, z: r[2], node: n };
    });

    // Geodesic 3D links
    for (const [a, b] of this.netEdges) {
      const pa = projNodes[a], pb = projNodes[b];
      const depth = ((pa.z + pb.z) / 2 + 2) / 4;
      const al = 0.04 + Math.max(0, Math.min(1, depth)) * 0.16;
      g.strokeStyle = `rgba(127, 212, 255, ${al.toFixed(3)})`;
      g.lineWidth = 0.9;
      g.beginPath();
      g.moveTo(pa.x, pa.y);
      g.lineTo(pb.x, pb.y);
      g.stroke();
    }

    // 3D glowing data packets zipping along edges
    for (const p of this.netPackets) {
      const [a, b] = this.netEdges[p.edge];
      const from = projNodes[p.back ? b : a];
      const to = projNodes[p.back ? a : b];
      const f0 = p.at;
      const f1 = Math.max(0, p.at - 0.14);
      const hx = from.x + (to.x - from.x) * f0;
      const hy = from.y + (to.y - from.y) * f0;
      const tx = from.x + (to.x - from.x) * f1;
      const ty = from.y + (to.y - from.y) * f1;
      const col = COLORS[p.color];
      const lit = this.lit(p.color);
      g.strokeStyle = withAlpha(col, 0.72 * lit);
      g.lineWidth = 1.8;
      g.beginPath();
      g.moveTo(tx, ty);
      g.lineTo(hx, hy);
      g.stroke();
      g.fillStyle = withAlpha(col, 0.95 * lit);
      g.fillRect(hx - 2, hy - 2, 4, 4);
    }

    // Nodes & 5 Root Town Server Beacons (depth sorted back-to-front)
    const sorted = [...projNodes].sort((a, b) => a.z - b.z);
    g.font = "600 10px 'Fira Sans', sans-serif";
    g.textBaseline = "middle";
    for (const item of sorted) {
      const depth = Math.max(0.15, Math.min(1, (item.z + 2) / 3.6));
      const fl = item.node.flash;
      if (item.node.beacon) {
        // Diamond server beacon + label
        const k = 4.5 + depth * 3.5 + fl * 3;
        diamond(g, item.x, item.y, k, withAlpha("#9fd3ff", 0.25 + depth * 0.4));
        g.strokeStyle = `rgba(232, 246, 255, ${(0.45 + depth * 0.5).toFixed(3)})`;
        g.lineWidth = 1.2;
        g.beginPath();
        g.moveTo(item.x, item.y - k);
        g.lineTo(item.x + k, item.y);
        g.lineTo(item.x, item.y + k);
        g.lineTo(item.x - k, item.y);
        g.closePath();
        g.stroke();
        g.fillStyle = `rgba(216, 236, 255, ${(0.35 + depth * 0.55).toFixed(3)})`;
        g.fillText(item.node.beacon, item.x + k + 6, item.y);
      } else {
        const k = 1.6 + depth * 2 + fl * 2;
        g.strokeStyle = withAlpha(GLASS, 0.16 + depth * 0.35 + fl * 0.5);
        g.lineWidth = 1;
        g.strokeRect(Math.round(item.x - k) + 0.5, Math.round(item.y - k) + 0.5, k * 2, k * 2);
        if (fl > 0.15) {
          g.strokeStyle = withAlpha("#3cc8dc", fl * 0.45);
          g.beginPath();
          g.arc(item.x, item.y, (1.1 - fl) * 18, 0, Math.PI * 2);
          g.stroke();
        }
      }
    }
  }

  /** Crisp `.hack//` digital slice & data-block dissolve on wallpaper transitions. */
  private drawDigitalGlitch(g: CanvasRenderingContext2D) {
    const W = this.canvas.width;
    const H = this.canvas.height;
    const d = this.dpr;
    const power = Math.min(1, this.glitch * 3.2);
    g.setTransform(1, 0, 0, 1, 0, 0);
    const slices = 4 + Math.floor(power * 6);
    for (let i = 0; i < slices; i++) {
      const bh = Math.max(3, Math.round((6 + Math.random() * 28) * d));
      const y = Math.floor(Math.random() * Math.max(1, H - bh));
      const dx = Math.round((Math.random() - 0.5) * 64 * power * d);
      g.drawImage(this.canvas, 0, y, W, bh, dx, y, W, bh);
    }
    const blocks = 6 + Math.floor(power * 10);
    const cell = Math.max(3, Math.round(8 * d));
    for (let i = 0; i < blocks; i++) {
      const bx = Math.floor((Math.random() * W) / cell) * cell;
      const by = Math.floor((Math.random() * H) / cell) * cell;
      const bw = cell * (2 + Math.floor(Math.random() * 5));
      const bh = cell * (1 + Math.floor(Math.random() * 2));
      g.fillStyle = withAlpha(COLORS[Math.floor(Math.random() * 4)], 0.18 + power * 0.3);
      g.fillRect(bx, by, bw, bh);
    }
    g.setTransform(d, 0, 0, d, 0, 0);
  }
}

function seeded(seed: number) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let x = Math.imul(s ^ (s >>> 15), 1 | s);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

function diamond(g: CanvasRenderingContext2D, x: number, y: number, k: number, fill: string) {
  g.fillStyle = fill;
  g.beginPath();
  g.moveTo(x, y - k);
  g.lineTo(x + k, y);
  g.lineTo(x, y + k);
  g.lineTo(x - k, y);
  g.closePath();
  g.fill();
}

function withAlpha(hex: string, a: number) {
  const n = parseInt(hex.slice(1), 16);
  return `rgba(${n >> 16}, ${(n >> 8) & 255}, ${n & 255}, ${Math.max(0, Math.min(1, a)).toFixed(3)})`;
}
