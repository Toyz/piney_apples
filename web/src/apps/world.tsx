import { LoomElement, component, styles, css, reactive, inject, watch, app } from "@toyz/loom";
import { route, LoomRouter } from "@toyz/loom/router";
import { t } from "../tokens";
import { TOUR, FEATURES, VOLUMES, REPO, DOCS } from "../data";
import { Releases, day } from "../releases";
import { Mark } from "../marks";
import { playTone } from "../sound";
import "./get";

/**
 * 01. The World (`/` & `/world`): ALTIMIT launcher hub.
 * - Left section deck: 01..04 navigation with amber diamond cursor + pinned release/repo footer
 * - Right workspace: dedicated section bar (`01 // DOWNLOAD & START` + release version or
 *   screenshot stepper) above crisp, 0px-overflow content panes.
 */

type Page = "download" | "tour" | "deck" | "inside";

const PAGES: { id: Page; num: string; label: string; hint: string; bar: string }[] = [
  { id: "download", num: "01", label: "Download & Start", hint: "Packages & 4-step setup", bar: "01 // DOWNLOAD & START" },
  { id: "tour", num: "02", label: "Launcher Screens", hint: "6 real screenshots", bar: "02 // LAUNCHER SCREENS" },
  { id: "deck", num: "03", label: "Steam Deck", hint: "Desktop & Game Mode", bar: "03 // STEAM DECK" },
  { id: "inside", num: "04", label: "What It Gives You", hint: "Features & rules", bar: "04 // ENGINE EXTRAS" },
];

const QUICK_STEPS = [
  {
    num: "01",
    title: "Unzip or mark executable",
    text: "On Windows unzip anywhere writable; on Linux mark the AppImage executable (chmod +x).",
  },
  {
    num: "02",
    title: "Add your PS2 disc images",
    text: "Drop North American .iso files onto the launcher or press Scan a folder. Each disc is verified by its own data.",
  },
  {
    num: "03",
    title: "Let the shared build finish",
    text: "One native copy holds all four volumes (~2 GB per disc, a few minutes each). Afterwards the ISO images can move or go.",
  },
  {
    num: "04",
    title: "Press Play",
    text: "With two or more parts built, Play .hack// launches the four-part selector carried on Outbreak's disc.",
  },
];

const DECK_STEPS = [
  {
    num: "01",
    title: "Desktop Mode setup",
    text: "Place the AppImage in a folder such as ~/Games/piney-apples and tick Is executable in Properties.",
  },
  {
    num: "02",
    title: "Build from your discs once",
    text: "Run it once to add your disc images from ~/Downloads, ~/Games, or an SD card and let the build finish.",
  },
  {
    num: "03",
    title: "Add to Steam for Game Mode",
    text: "Add the AppImage as a Non-Steam Game so both launcher and game fill the screen on the Deck's own controls.",
  },
];

const worldStyles = css`
  :host { display: block; height: 100%; font-family: ${t.font}; color: ${t.ink}; }
  .layout {
    display: grid;
    grid-template-columns: 15.2rem minmax(0, 1fr);
    height: 100%;
  }

  /* ── Left Section Deck ── */
  .col {
    background: ${t.column};
    border-right: 1px solid ${t.rule};
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .col-head {
    padding: 0.62rem 0.95rem;
    border-bottom: 1px solid ${t.rule};
    background: ${t.page};
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
  }
  .col-brand {
    display: flex;
    align-items: center;
    gap: 0.52rem;
    min-width: 0;
  }
  .col-brand img { width: 1.45rem; height: 1.45rem; flex-shrink: 0; }
  .col-brand strong {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.9rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: ${t.ink};
    white-space: nowrap;
  }
  .col-badge {
    font-size: 0.64rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: ${t.out};
    font-variant-numeric: tabular-nums;
  }

  .nav {
    display: flex;
    flex-direction: column;
    overflow: auto;
  }
  .nav button {
    all: unset;
    box-sizing: border-box;
    position: relative;
    padding: 0.72rem 0.95rem 0.75rem;
    border-bottom: 1px solid ${t.rule};
    cursor: pointer;
    display: grid;
    gap: 0.14rem;
    transition: background 130ms;
  }
  .nav button:hover { background: ${t.tile}; }
  .nav button[aria-selected="true"] { background: ${t.hover}; }
  .nav button::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: ${t.out};
    opacity: 0;
    transition: opacity 140ms;
  }
  .nav button[aria-selected="true"]::after { opacity: 1; }
  .nav button:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }

  .nav-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.45rem;
  }
  .nav-left {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
  }
  .nav-pip {
    width: 6px;
    height: 6px;
    transform: rotate(45deg);
    background: ${t.ruleStrong};
    flex-shrink: 0;
    transition: background 140ms, box-shadow 140ms;
  }
  .nav button[aria-selected="true"] .nav-pip {
    background: ${t.out};
    box-shadow: 0 0 8px rgba(232, 168, 72, 0.75);
  }
  .nav-num {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.7rem;
    letter-spacing: 0.08em;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
  }
  .nav button[aria-selected="true"] .nav-num { color: ${t.out}; }
  .nav strong { font-size: 0.86rem; font-weight: 600; color: ${t.ink}; }
  .nav span.hint { font-size: 0.72rem; color: ${t.muted}; padding-left: 0.78rem; }

  /* Pinned left-column status footer */
  .col-foot {
    margin-top: auto;
    padding: 0.72rem 0.95rem 0.78rem;
    border-top: 1px solid ${t.rule};
    display: grid;
    gap: 0.42rem;
    font-size: 0.74rem;
    color: ${t.muted};
  }
  .foot-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.4rem;
    font-variant-numeric: tabular-nums;
  }
  .foot-row strong { color: ${t.ink}; font-weight: 600; }
  .foot-links {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.35rem;
    margin-top: 0.1rem;
  }
  .foot-links a {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0.28rem 0.4rem;
    background: ${t.page};
    border: 1px solid ${t.rule};
    color: ${t.text};
    text-decoration: none;
    font-size: 0.72rem;
    font-weight: 600;
  }
  .foot-links a:hover { border-color: ${t.out}; color: ${t.ink}; }

  /* ── Right Workspace Column ── */
  .main-col {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
    background: ${t.page};
  }
  .sub-bar {
    padding: 0.52rem 1.25rem;
    border-bottom: 1px solid ${t.rule};
    background: ${t.column};
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }
  .sub-code {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.82rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: ${t.out};
  }
  .sub-meta {
    font-size: 0.74rem;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
  }
  .sub-meta strong { color: ${t.ink}; font-weight: 600; }

  .stepper {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
  }
  .step-pos { font-size: 0.7rem; color: ${t.muted}; font-variant-numeric: tabular-nums; }
  .step-group {
    display: inline-flex;
    border: 1px solid ${t.rule};
    background: ${t.page};
  }
  .step-group button {
    all: unset;
    cursor: pointer;
    padding: 0.16rem 0.5rem;
    font-size: 0.72rem;
    font-weight: 600;
    color: ${t.ink};
    border-right: 1px solid ${t.rule};
  }
  .step-group button:last-child { border-right: 0; }
  .step-group button:hover { background: ${t.hover}; color: ${t.out}; }
  .step-group button:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }

  .pane {
    overflow: auto;
    padding: 0.92rem 1.25rem 1rem;
    scrollbar-width: thin;
    scrollbar-color: ${t.ruleStrong} transparent;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .pane.tour-pane { overflow: hidden; }

  .lead {
    margin: 0 0 0.72rem;
    font-size: 0.84rem;
    color: ${t.muted};
    line-height: 1.44;
    max-width: 66ch;
  }
  .sec-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.5rem;
    margin: 0.78rem 0 0.42rem;
  }
  .sec-head h2 {
    margin: 0;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.88rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: ${t.ink};
  }
  .sec-head span {
    font-size: 0.7rem;
    color: ${t.muted};
    letter-spacing: 0.05em;
    text-transform: uppercase;
  }

  /* 2x2 Flat 1px-ruled Numbered Step Grid */
  .step-grid {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    border-top: 1px solid ${t.rule};
    border-left: 1px solid ${t.rule};
    background: ${t.column};
  }
  .step-grid.stack { grid-template-columns: minmax(0, 1fr); }
  .step-grid li {
    padding: 0.52rem 0.72rem;
    border-right: 1px solid ${t.rule};
    border-bottom: 1px solid ${t.rule};
    display: grid;
    grid-template-columns: 1.65rem minmax(0, 1fr);
    gap: 0.08rem 0.5rem;
    align-items: start;
  }
  .step-num {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.96rem;
    line-height: 1.1;
    color: ${t.out};
    font-variant-numeric: tabular-nums;
  }
  .step-body strong { display: block; font-size: 0.83rem; color: ${t.ink}; margin-bottom: 0.08rem; }
  .step-body p { margin: 0; font-size: 0.77rem; line-height: 1.4; color: ${t.text}; max-width: none; }

  p { margin: 0 0 0.6rem; max-width: 64ch; font-size: 0.85rem; line-height: 1.48; color: ${t.text}; }
  a { color: ${t.glass}; }
  code { font: inherit; font-size: 0.88em; padding: 0.04em 0.32em; background: ${t.tile}; border: 1px solid ${t.rule}; }

  /* Steam Deck quick launch flags bar */
  .flags-bar {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    border: 1px solid ${t.rule};
    background: ${t.column};
    margin: 0 0 0.65rem;
  }
  .flag-cell {
    padding: 0.45rem 0.6rem;
    border-right: 1px solid ${t.rule};
    display: grid;
    gap: 0.08rem;
  }
  .flag-cell:last-child { border-right: 0; }
  .flag-cmd {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.78rem;
    font-weight: 600;
    color: ${t.ink};
    font-variant-numeric: tabular-nums;
  }
  .flag-cmd::before {
    content: "";
    width: 5px;
    height: 5px;
    transform: rotate(45deg);
    background: var(--vc);
  }
  .flag-vol { font-size: 0.72rem; color: ${t.muted}; }

  /* Launcher screenshot viewer — auto-fits exact remaining height */
  .tour-wrap {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
  }
  .shot-bar {
    display: flex;
    flex-wrap: wrap;
    border: 1px solid ${t.rule};
    border-bottom: 0;
    background: ${t.column};
  }
  .shot-bar button {
    all: unset;
    cursor: pointer;
    padding: 0.34rem 0.68rem;
    font-size: 0.78rem;
    font-weight: 600;
    color: ${t.muted};
    border-right: 1px solid ${t.rule};
    border-bottom: 1px solid ${t.rule};
  }
  .shot-bar button:hover { color: ${t.ink}; background: ${t.tile}; }
  .shot-bar button[aria-selected="true"] {
    background: ${t.out};
    color: #0b1320;
  }
  .shot-bar button:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }
  .shot-box {
    min-height: 0;
    border: 1px solid ${t.rule};
    background: #070e18;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }
  .shot-box img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  .shot-note {
    margin: 0;
    padding: 0.52rem 0.8rem;
    background: ${t.column};
    border: 1px solid ${t.rule};
    border-top: 0;
    font-size: 0.82rem;
    line-height: 1.42;
    color: ${t.text};
    max-width: none;
  }
  .shot-note strong { color: ${t.ink}; }

  /* Compact 2-column 1px-ruled feature grid */
  .feat-list {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    border-top: 1px solid ${t.rule};
    border-left: 1px solid ${t.rule};
    background: ${t.column};
  }
  .feat-list li {
    padding: 0.68rem 0.82rem;
    border-right: 1px solid ${t.rule};
    border-bottom: 1px solid ${t.rule};
    display: grid;
    align-content: start;
    gap: 0.18rem;
  }
  .feat-top {
    display: flex;
    align-items: baseline;
    gap: 0.45rem;
  }
  .feat-idx {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.82rem;
    color: ${t.out};
    font-variant-numeric: tabular-nums;
  }
  .feat-list strong { font-size: 0.87rem; color: ${t.ink}; }
  .feat-list span.feat-desc { font-size: 0.8rem; line-height: 1.44; color: ${t.text}; }

  /* Unified 4-part IMOQ Volume Selector Strip */
  .vol-strip {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    border: 1px solid ${t.rule};
    background: ${t.column};
  }
  .vol-cell {
    all: unset;
    box-sizing: border-box;
    position: relative;
    cursor: pointer;
    display: grid;
    grid-template-columns: 2.4rem minmax(0, 1fr);
    align-items: center;
    gap: 0.48rem;
    padding: 0.44rem 0.54rem;
    border-right: 1px solid ${t.rule};
    transition: background 140ms;
  }
  .vol-cell:last-child { border-right: 0; }
  .vol-cell::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--vc);
    opacity: 0.55;
    transition: opacity 140ms, height 140ms;
  }
  .vol-cell:hover { background: ${t.hover}; }
  .vol-cell:hover::after { opacity: 1; height: 3px; }
  .vol-cell:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }

  .vol-motif {
    width: 2.4rem;
    height: 1.82rem;
    display: grid;
    place-items: center;
    color: var(--vc);
    background: ${t.page};
    border: 1px solid ${t.rule};
    padding: 0.12rem;
    box-sizing: border-box;
  }
  .vol-motif .mark { width: 100%; height: 100%; display: block; overflow: visible; }

  .vol-info { min-width: 0; display: grid; gap: 0.04rem; }
  .vol-info strong {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.9rem;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: ${t.ink};
    line-height: 1.05;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .vol-info span {
    font-size: 0.66rem;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.02em;
  }

  @container (max-width: 700px) {
    .layout { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
    .col { border-right: 0; border-bottom: 1px solid ${t.rule}; }
    .col-head, .col-foot { display: none; }
    .nav { flex-direction: row; overflow-x: auto; }
    .nav button { flex: 1 0 auto; border-bottom: 0; border-right: 1px solid ${t.rule}; padding: 0.5rem 0.72rem; }
    .nav span.hint, .nav-num { display: none; }
    .sub-bar { padding: 0.45rem 0.9rem; }
    .pane { padding: 0.85rem 0.9rem 1.2rem; }
    .pane.tour-pane { overflow: auto; }
    .step-grid, .feat-list { grid-template-columns: minmax(0, 1fr); }
    .vol-strip, .flags-bar { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .vol-cell, .flag-cell { border-bottom: 1px solid ${t.rule}; }
    .shot-box img { height: auto; max-height: 16rem; }
  }
`;

@route("/")
@route("/world")
@component("pa-world")
@styles(worldStyles)
export class WorldApp extends LoomElement {
  @inject(Releases) accessor releases!: Releases;
  @reactive accessor page: Page = "download";
  @reactive accessor tourAt = 0;

  @watch(Releases, "list")
  onReleases() {}

  private stepTour(delta: number) {
    this.tourAt = (this.tourAt + delta + TOUR.length) % TOUR.length;
    playTone("move");
  }

  private onTourKeys(e: KeyboardEvent) {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    this.stepTour(step);
    this.shadow.querySelectorAll<HTMLButtonElement>(".shot-bar button")[this.tourAt]?.focus();
  }

  update() {
    const shot = TOUR[this.tourAt];
    const activePage = PAGES.find((p) => p.id === this.page) ?? PAGES[0];
    const r = this.releases.latest;

    return (
      <div class="layout">
        <aside class="col" aria-label="The World sections">
          <div class="col-head">
            <div class="col-brand">
              <img src="/favicon.svg" alt="" />
              <strong>piney apples</strong>
            </div>
            <span class="col-badge">4/4 IMOQ</span>
          </div>

          <div class="nav" role="tablist">
            {PAGES.map((p) => (
              <button
                role="tab"
                aria-selected={String(this.page === p.id)}
                onClick={() => {
                  this.page = p.id;
                  playTone("move");
                }}
              >
                <span class="nav-top">
                  <span class="nav-left">
                    <span class="nav-pip" aria-hidden="true" />
                    <strong>{p.label}</strong>
                  </span>
                  <span class="nav-num">{p.num}</span>
                </span>
                <span class="hint">{p.hint}</span>
              </button>
            ))}
          </div>

          <div class="col-foot">
            <div class="foot-row">
              <span>Latest build</span>
              <strong>{r ? r.tag_name : "GitHub"}</strong>
            </div>
            <div class="foot-row">
              <span>Engine</span>
              <strong>Cleanroom Rust</strong>
            </div>
            <div class="foot-links">
              <a href={REPO} target="_blank" rel="noopener">GitHub ↗</a>
              <a href={DOCS} target="_blank" rel="noopener">Cairns ↗</a>
            </div>
          </div>
        </aside>

        <section class="main-col" aria-label={activePage.label}>
          <div class="sub-bar">
            <span class="sub-code">{activePage.bar}</span>
            {this.page === "tour" ? (
              <div class="stepper">
                <span class="step-pos">{this.tourAt + 1} / {TOUR.length}</span>
                <div class="step-group">
                  <button aria-label="Previous screenshot" onClick={() => this.stepTour(-1)}>← Prev</button>
                  <button aria-label="Next screenshot" onClick={() => this.stepTour(1)}>Next →</button>
                </div>
              </div>
            ) : (
              <span class="sub-meta">
                {r ? <><strong>{r.tag_name}</strong> · {day(r.published_at)} · </> : null}
                MIT / Apache-2.0
              </span>
            )}
          </div>

          <div class={this.page === "tour" ? "pane tour-pane" : "pane"} role="tabpanel">
            {this.page === "download" ? (
              <>
                <pa-get noHeader={true}></pa-get>

                <div class="sec-head">
                  <h2>Playable Volumes</h2>
                  <span>Select for Memory Card dossier</span>
                </div>
                <div class="vol-strip" aria-label="Playable .hack IMOQ volumes">
                  {VOLUMES.map((v) => (
                    <button
                      class="vol-cell"
                      style={`--vc: ${v.color}`}
                      onClick={() => {
                        playTone("confirm");
                        void app.get(LoomRouter).go(`/data/${v.key}`);
                      }}
                    >
                      <span class="vol-motif" aria-hidden="true">{Mark(v, `world-clip-${v.key}`)}</span>
                      <span class="vol-info">
                        <strong>{v.name}</strong>
                        <span>{v.disc}</span>
                      </span>
                    </button>
                  ))}
                </div>

                <div class="sec-head">
                  <h2>Quick Start</h2>
                  <span>4 steps · ~2 GB per disc</span>
                </div>
                <ol class="step-grid">
                  {QUICK_STEPS.map((s) => (
                    <li>
                      <span class="step-num">{s.num}</span>
                      <div class="step-body">
                        <strong>{s.title}</strong>
                        <p>{s.text}</p>
                      </div>
                    </li>
                  ))}
                </ol>
              </>
            ) : null}

            {this.page === "tour" ? (
              <>
                <p class="lead">Actual screenshots of the native GPUI launcher across library, build progress, optional rules, settings, logs and Steam Deck Game Mode.</p>
                <div class="tour-wrap">
                  <div class="shot-bar" role="tablist" aria-label="Launcher pages">
                    {TOUR.map((p, i) => (
                      <button
                        role="tab"
                        aria-selected={String(i === this.tourAt)}
                        tabIndex={i === this.tourAt ? 0 : -1}
                        onClick={() => {
                          this.tourAt = i;
                          playTone("move");
                        }}
                        onKeyDown={(e: KeyboardEvent) => this.onTourKeys(e)}
                      >
                        {p.name}
                      </button>
                    ))}
                  </div>
                  <div class="shot-box">
                    <img src={shot.image} alt={shot.alt} />
                  </div>
                  <p class="shot-note">
                    <strong>{shot.name}.</strong> {shot.says}
                  </p>
                </div>
              </>
            ) : null}

            {this.page === "deck" ? (
              <>
                <p class="lead">First-class support for Desktop Mode setup and Game Mode controller navigation.</p>
                <ol class="step-grid stack">
                  {DECK_STEPS.map((s) => (
                    <li>
                      <span class="step-num">{s.num}</span>
                      <div class="step-body">
                        <strong>{s.title}</strong>
                        <p>{s.text}</p>
                      </div>
                    </li>
                  ))}
                </ol>
                <div class="sec-head">
                  <h2>Direct Boot Launch Options</h2>
                  <span>Optional Steam flags</span>
                </div>
                <div class="flags-bar" aria-label="Steam Deck direct launch flags">
                  {VOLUMES.map((v) => (
                    <div class="flag-cell" style={`--vc: ${v.color}`}>
                      <span class="flag-cmd">--start {v.number}</span>
                      <span class="flag-vol">Vol. {v.roman} · {v.name}</span>
                    </div>
                  ))}
                </div>
                <p>
                  In Game Mode, <strong>Add discs</strong> automatically switches to <strong>Find discs</strong> (scanning beside the AppImage, Downloads, Games, and SD/USB storage).{" "}
                  <a href={`${REPO}#steam-deck`} target="_blank" rel="noopener">Read the README&apos;s Steam Deck guide ↗</a>
                </p>
              </>
            ) : null}

            {this.page === "inside" ? (
              <>
                <p class="lead">Because piney apples rewrites the PS2 engine natively in Rust, extras stay clean, deterministic and opt-in.</p>
                <ul class="feat-list">
                  {FEATURES.map((f, i) => (
                    <li>
                      <div class="feat-top">
                        <span class="feat-idx">0{i + 1}</span>
                        <strong>{f.title}</strong>
                      </div>
                      <span class="feat-desc">{f.text}</span>
                    </li>
                  ))}
                </ul>
              </>
            ) : null}
          </div>
        </section>
      </div>
    );
  }
}
