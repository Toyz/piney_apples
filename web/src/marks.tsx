/**
 * The four volume marks, as the launcher draws them (motif.rs): rings round
 * a point, parallel slants, a burst, nested squares sealed by a bar. Plain
 * geometry made for the project; nothing from the discs or their covers.
 * Every stroke carries pathLength 1, so CSS can draw it in.
 */
import type { Volume } from "./data";

const W = 128;
const H = 96;
const C = { x: 64, y: 48 };
/** pathLength 1 on every stroke (Loom's SVG types do not list it). */
const DRAW = { pathLength: "1" } as Record<string, string>;

function rings() {
  return (
    <g fill="none" stroke="currentColor" stroke-width="1.5">
      {[12, 24, 36].map((r) => <circle class="stroke" cx={C.x} cy={C.y} r={r} {...DRAW} />)}
      <circle class="dot" cx={C.x} cy={C.y} r={4} fill="currentColor" stroke="none" />
    </g>
  );
}

function slants(id: string) {
  const lines = [];
  for (let i = -4; i < 12; i++) {
    const x = i * 14;
    lines.push(
      <line class="stroke" x1={x} y1={H} x2={x + H * 0.55} y2={0}
        stroke-width={((i % 3) + 3) % 3 === 0 ? "3" : "1.2"} {...DRAW} />,
    );
  }
  return (
    <g>
      <clipPath id={id}><rect width={W} height={H} /></clipPath>
      <g clip-path={`url(#${id})`} fill="none" stroke="currentColor">{lines}</g>
    </g>
  );
}

function burst() {
  const rays = [];
  for (let i = 0; i < 16; i++) {
    const a = (i / 16) * Math.PI * 2;
    const r1 = i % 2 === 0 ? 40 : 26;
    rays.push(
      <line class="stroke" x1={C.x + 10 * Math.cos(a)} y1={C.y + 10 * Math.sin(a)}
        x2={C.x + r1 * Math.cos(a)} y2={C.y + r1 * Math.sin(a)} {...DRAW} />,
    );
  }
  return (
    <g fill="none" stroke="currentColor" stroke-width="1.5">
      {rays}
      <circle class="dot" cx={C.x} cy={C.y} r={4} fill="currentColor" stroke="none" />
    </g>
  );
}

function squares() {
  return (
    <g fill="none" stroke="currentColor">
      {[8, 20, 32].map((r) => (
        <rect class="stroke" x={C.x - r} y={C.y - r} width={r * 2} height={r * 2} stroke-width="1.5" {...DRAW} />
      ))}
      <line class="stroke" x1={C.x - 44} y1={C.y} x2={C.x + 44} y2={C.y} stroke-width="3" {...DRAW} />
    </g>
  );
}

/** Volume `v`'s mark as an SVG, `id` unique on the page (Mutation clips). */
export function Mark(v: Volume, id: string) {
  const body = { inf: rings, mut: () => slants(id), out: burst, qua: squares }[v.key]();
  return (
    <svg class="mark" viewBox={`0 0 ${W} ${H}`} aria-hidden="true">{body}</svg>
  );
}
