/**
 * Solid architectural palette matching piney-launcher (crates/piney-launcher/src/theme.rs)
 * and the four .hack//IMOQ volumes. One solid colour per surface, 1px rules, no neon haze.
 */
import { tokens } from "@toyz/loom";

export const t = tokens({
  deep: "#070e18",
  column: "#0b1421",
  page: "#101b2b",
  tile: "#16253a",
  hover: "#1e304a",
  rule: "#263852",
  ruleStrong: "#5a7496",
  ink: "#e6edf5",
  muted: "#93a4ba",
  faint: "#5f748f",
  action: "#2f7be6",
  actionHover: "#4089ee",
  good: "#3fb97a",
  focus: "#ffe07a",
  glass: "#7cc8f8",
  cyan: "#3cc8dc",
  inf: "#3cc8dc",
  mut: "#a88af5",
  out: "#e8a848",
  qua: "#e06478",
  text: "#c9d5e4",
  font: "'Fira Sans', system-ui, sans-serif",
  display: "'Fira Sans Condensed', 'Fira Sans', sans-serif",
});
