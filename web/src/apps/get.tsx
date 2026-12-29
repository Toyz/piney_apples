import { LoomElement, component, styles, css, prop, inject, watch } from "@toyz/loom";
import { t } from "../tokens";
import { REPO, RELEASES } from "../data";
import { Releases, asset, day } from "../releases";

/**
 * IMOQ ALTIMIT-styled download command plates:
 * - Primary plate: chamfered warm amber-gold execute bar with diagonal hatched grip & inset size readout
 * - Secondary plate: chamfered architectural slate/ice plate with geometric OS glyph & size tag
 * - Works full-size in The World and compactly inside Mailer's Welcome dispatch, in both Dark & Light themes.
 */

type System = "windows" | "linux" | "mac" | "other";

interface UAData {
  platform?: string;
  mobile?: boolean;
}

function system(): System {
  if (typeof navigator === "undefined") return "other";
  const uad = (navigator as Navigator & { userAgentData?: UAData }).userAgentData;
  const ua = navigator.userAgent || "";
  if (uad?.mobile || /Android|iPhone|iPad|iPod/i.test(ua)) return "other";
  const plat = uad?.platform || navigator.platform || ua;
  if (/Win/i.test(plat)) return "windows";
  if (/Mac/i.test(plat)) return "mac";
  if (/Linux|X11|CrOS|SteamOS/i.test(plat) || /Linux|SteamOS/i.test(ua)) return "linux";
  return "other";
}

const FILES = {
  windows: { label: "Windows 10 & 11", short: "WINDOWS", ends: "windows-x86_64.zip", kind: "ZIP" },
  appimage: { label: "Linux & Steam Deck", short: "LINUX / DECK", ends: "x86_64.AppImage", kind: "APPIMAGE" },
  tar: { label: "Linux (tar.gz)", short: "LINUX TAR", ends: "linux-x86_64.tar.gz", kind: "TAR.GZ" },
} as const;
type FileKey = keyof typeof FILES;

function osGlyph(file: FileKey | "mac") {
  if (file === "windows") {
    return (
      <svg class="os-ico" viewBox="0 0 16 16" aria-hidden="true">
        <rect x={2} y={2} width={5.2} height={5.2} fill="currentColor" />
        <rect x={8.8} y={2} width={5.2} height={5.2} fill="currentColor" />
        <rect x={2} y={8.8} width={5.2} height={5.2} fill="currentColor" />
        <rect x={8.8} y={8.8} width={5.2} height={5.2} fill="currentColor" />
      </svg>
    );
  }
  if (file === "mac") {
    return (
      <svg class="os-ico" viewBox="0 0 16 16" aria-hidden="true">
        <polygon points="8,1.5 14.5,8 8,14.5 1.5,8" fill="none" stroke="currentColor" stroke-width="1.6" />
        <polyline points="5.5,7.5 8,10 10.5,7.5" fill="none" stroke="currentColor" stroke-width="1.6" />
      </svg>
    );
  }
  // Geometric Linux / Steam Deck terminal diamond + download chevron
  return (
    <svg class="os-ico" viewBox="0 0 16 16" aria-hidden="true">
      <polygon points="8,1.2 14.8,8 8,14.8 1.2,8" fill="none" stroke="currentColor" stroke-width="1.5" />
      <path d="M8 4.6v5.2M5.5 7.6L8 10.2l2.5-2.6" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square" />
    </svg>
  );
}

const getStyles = css`
  :host { display: block; font-family: ${t.font}; color: ${t.ink}; }
  .head-row {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.25rem 1rem;
    margin-bottom: 0.65rem;
  }
  h3 {
    margin: 0;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1.32rem;
    letter-spacing: 0.05em;
    text-transform: uppercase;
  }
  .ver-meta {
    margin: 0;
    color: ${t.muted};
    font-size: 0.8rem;
    font-variant-numeric: tabular-nums;
  }
  .ver-meta strong { color: ${t.ink}; font-weight: 600; }

  .plates {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.6rem;
  }

  /* Chamfered IMOQ Execute Plate (outer 1px border shell via clip-path) */
  .plate {
    position: relative;
    display: block;
    padding: 1px;
    text-decoration: none;
    background: ${t.ruleStrong};
    clip-path: polygon(10px 0, 100% 0, 100% calc(100% - 10px), calc(100% - 10px) 100%, 0 100%, 0 10px);
    transition: background 140ms;
  }
  .plate:focus-visible { outline: 2px solid ${t.focus}; outline-offset: 2px; }
  .plate.primary {
    background: #f5c26b;
  }
  .plate.primary:hover {
    background: #ffe094;
  }
  .plate.secondary:hover {
    background: #e8a848;
  }

  .plate-in {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 0.7rem;
    padding: 0.54rem 0.85rem 0.54rem 0.65rem;
    background: ${t.column};
    color: ${t.ink};
    clip-path: polygon(9.5px 0, 100% 0, 100% calc(100% - 9.5px), calc(100% - 9.5px) 100%, 0 100%, 0 9.5px);
    transition: background 140ms, color 140ms;
  }
  .plate.primary .plate-in {
    background: linear-gradient(180deg, #f2ba5c 0%, #dc9435 100%);
    color: #0b1320;
  }
  .plate.primary:hover .plate-in {
    background: linear-gradient(180deg, #ffce78 0%, #e8a243 100%);
  }
  .plate.secondary:hover .plate-in {
    background: ${t.hover};
  }

  .grip {
    display: flex;
    align-items: center;
    gap: 0.48rem;
  }
  .grip::before {
    content: "";
    width: 6px;
    height: 1.85rem;
    background: repeating-linear-gradient(
      -45deg,
      currentColor 0 2px,
      transparent 2px 4px
    );
    opacity: 0.35;
  }
  .os-ico {
    width: 1.15rem;
    height: 1.15rem;
    flex-shrink: 0;
  }

  .plate-copy {
    min-width: 0;
    display: grid;
    gap: 0.08rem;
  }
  .plate-meta {
    font-size: 0.68rem;
    font-weight: 600;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    font-variant-numeric: tabular-nums;
    color: ${t.muted};
    line-height: 1.1;
    white-space: nowrap;
  }
  .plate.primary .plate-meta {
    color: rgba(11, 19, 32, 0.78);
  }
  .plate-name {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1.06rem;
    letter-spacing: 0.03em;
    text-transform: uppercase;
    line-height: 1.08;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .arrow-box {
    display: grid;
    place-items: center;
    width: 1.65rem;
    height: 1.65rem;
    font-size: 0.92rem;
    font-weight: 900;
    background: ${t.tile};
    color: ${t.ink};
    border: 1px solid ${t.rule};
    transition: transform 140ms, background 140ms;
  }
  .plate.primary .arrow-box {
    background: rgba(11, 19, 32, 0.16);
    color: #0b1320;
    border-color: rgba(11, 19, 32, 0.28);
  }
  .plate:hover .arrow-box { transform: translateX(2px); }

  /* Roomy compact sizing for Mailer's narrower reading pane (uses class so prop or attr both match) */
  .compact .plates { gap: 0.5rem; }
  .compact .plate-in {
    gap: 0.48rem;
    padding: 0.48rem 0.56rem 0.48rem 0.58rem;
  }
  .compact .grip::before { display: none; }
  .compact .os-ico { width: 1rem; height: 1rem; }
  .compact .plate-meta { font-size: 0.64rem; letter-spacing: 0.07em; }
  .compact .plate-name { font-size: 0.92rem; letter-spacing: 0.02em; }
  .compact .arrow-box {
    width: 1.42rem;
    height: 1.42rem;
    font-size: 0.82rem;
  }
  .compact .pkg-bar { font-size: 0.73rem; gap: 0.24rem 0.42rem; margin-top: 0.48rem; }

  /* Tabular all-packages strip */
  .pkg-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem 0.55rem;
    margin: 0.6rem 0 0;
    font-size: 0.78rem;
    color: ${t.muted};
  }
  .pkg-bar a {
    color: ${t.glass};
    text-decoration: none;
    font-weight: 600;
  }
  .pkg-bar a:hover { text-decoration: underline; }
  .pkg-bar .sep { color: ${t.faint}; }

  .needs {
    margin: 0.55rem 0 0;
    padding-top: 0.55rem;
    border-top: 1px solid ${t.rule};
    color: ${t.muted};
    font-size: 0.8rem;
    line-height: 1.45;
  }
  code { font: inherit; font-size: 0.9em; padding: 0.03em 0.3em; background: ${t.tile}; border: 1px solid ${t.rule}; }

  @container (max-width: 560px) {
    .plates { grid-template-columns: minmax(0, 1fr); }
  }
`;

@component("pa-get")
@styles(getStyles)
export class Get extends LoomElement {
  @prop accessor compact = false;
  @prop accessor noHeader = false;
  @inject(Releases) accessor releases!: Releases;
  private sys = system();

  @watch(Releases, "list")
  onList() {}

  private href(file: FileKey) {
    return asset(this.releases.latest, FILES[file].ends)?.browser_download_url ?? RELEASES;
  }

  private plate(file: FileKey, primary: boolean) {
    const a = asset(this.releases.latest, FILES[file].ends);
    const meta = a ? `${FILES[file].kind} · ${Math.round(a.size / 1e6)} MB` : FILES[file].kind;
    return (
      <a class={primary ? "plate primary" : "plate secondary"} href={this.href(file)} target="_blank" rel="noopener">
        <span class="plate-in">
          <span class="grip">{osGlyph(file)}</span>
          <span class="plate-copy">
            <span class="plate-meta">{primary && !this.compact ? `Download · ${meta}` : meta}</span>
            <span class="plate-name">{FILES[file].label}</span>
          </span>
          <span class="arrow-box" aria-hidden="true">→</span>
        </span>
      </a>
    );
  }

  update() {
    const r = this.releases.latest;
    const beta = this.releases.beta;
    const main = {
      windows: [this.plate("windows", true), this.plate("appimage", false)],
      linux: [this.plate("appimage", true), this.plate("windows", false)],
      mac: [
        <a class="plate primary" href={`${REPO}#building-from-source`} target="_blank" rel="noopener">
          <span class="plate-in">
            <span class="grip">{osGlyph("mac")}</span>
            <span class="plate-copy">
              <span class="plate-meta">Build from source · Cargo</span>
              <span class="plate-name">macOS (Rust)</span>
            </span>
            <span class="arrow-box" aria-hidden="true">→</span>
          </span>
        </a>,
        this.plate("appimage", false),
      ],
      other: [this.plate("windows", true), this.plate("appimage", false)],
    }[this.sys];

    return (
      <div class={this.compact ? "compact" : ""}>
        {this.compact || this.noHeader ? null : (
          <div class="head-row">
            <h3>Get piney apples</h3>
            <p class="ver-meta">
              {r ? <><strong>{r.tag_name}</strong> · {day(r.published_at)} · </> : null}
              Free &amp; open source (MIT / Apache-2.0)
            </p>
          </div>
        )}
        <div class="plates">{main}</div>
        <div class="pkg-bar">
          {this.compact && r ? <><span>{r.tag_name} ({day(r.published_at)})</span><span class="sep">/</span></> : null}
          <a href={this.href("windows")} target="_blank" rel="noopener">Windows .zip</a>
          <span class="sep">/</span>
          <a href={this.href("appimage")} target="_blank" rel="noopener">Linux &amp; Deck .AppImage</a>
          <span class="sep">/</span>
          <a href={this.href("tar")} target="_blank" rel="noopener">Linux .tar.gz</a>
          <span class="sep">/</span>
          <a href={`${REPO}#building-from-source`} target="_blank" rel="noopener">Source</a>
          {beta ? <><span class="sep">/</span><a href={beta.html_url} target="_blank" rel="noopener">Beta {beta.tag_name}</a></> : null}
        </div>
        {this.compact || this.noHeader ? null : (
          <p class="needs">
            Built locally from your own North American PS2 disc images (<code>.iso</code>) · Vulkan or DirectX 12 GPU · ~2 GB disk per disc.
          </p>
        )}
      </div>
    );
  }
}
