import { LoomElement, component, styles, css, watch } from "@toyz/loom";
import { route } from "@toyz/loom/router";
import { t } from "../tokens";
import { WALLPAPERS, THEMES, wallpaper, theme, scanlines, reducedMotion, sfxEnabled } from "../data";
import { playTone } from "../sound";
import "../parts/gate";

/**
 * 04. Accessory (`/accessory`): ALTIMIT OS Environment & Display Studio.
 * - Left deck: 4 procedural 3D `.hack//IMOQ` scenes with palette rails & diamond cursor
 * - Right studio: live real-time `<pa-gate>` monitor preview with HUD reticles +
 *   2x2 hardware switch matrix (Pane Surface, CRT Scanlines, 3D Motion, UI Chimes + Test).
 */

const SCENE_META: Record<string, { code: string; palette: [string, string, string]; mode: string }> = {
  network:  { code: "ENV 01", palette: ["#7fd4ff", "#e8a848", "#3fb97a"], mode: "5-Server Geodesic" },
  twilight: { code: "ENV 02", palette: ["#e8a848", "#c45c30", "#3cc8dc"], mode: "Astrolabe + Terrain" },
  midnight: { code: "ENV 03", palette: ["#3cc8dc", "#287ec2", "#e0f6ff"], mode: "Hyperspace Tunnel" },
  signal:   { code: "ENV 04", palette: ["#a88af5", "#3cc8dc", "#e06478"], mode: "Phase Icosahedron" },
};

const accessoryStyles = css`
  :host { display: block; height: 100%; font-family: ${t.font}; color: ${t.ink}; }
  .layout {
    display: grid;
    grid-template-columns: 16.5rem minmax(0, 1fr);
    height: 100%;
  }

  /* Left Scene Deck */
  .deck {
    background: ${t.column};
    border-right: 1px solid ${t.rule};
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .deck-head {
    padding: 0.68rem 1rem;
    border-bottom: 1px solid ${t.rule};
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 0.72rem;
    font-weight: 600;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: ${t.muted};
  }
  .deck-head strong { color: ${t.out}; }

  .scene-list {
    display: flex;
    flex-direction: column;
    overflow: auto;
  }
  .scene-btn {
    all: unset;
    box-sizing: border-box;
    position: relative;
    cursor: pointer;
    padding: 0.72rem 1rem 0.76rem;
    border-bottom: 1px solid ${t.rule};
    display: grid;
    gap: 0.16rem;
    transition: background 140ms;
  }
  .scene-btn:hover { background: ${t.tile}; }
  .scene-btn[aria-pressed="true"] { background: ${t.hover}; }
  .scene-btn::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--sc, ${t.out});
    opacity: 0;
    transition: opacity 140ms;
  }
  .scene-btn[aria-pressed="true"]::after { opacity: 1; }
  .scene-btn:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }

  .scene-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
  }
  .scene-code {
    display: inline-flex;
    align-items: center;
    gap: 0.38rem;
    font-size: 0.68rem;
    font-weight: 600;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: var(--sc, ${t.out});
    font-variant-numeric: tabular-nums;
  }
  .scene-pip {
    width: 6px;
    height: 6px;
    transform: rotate(45deg);
    background: ${t.ruleStrong};
    transition: background 140ms, box-shadow 140ms;
  }
  .scene-btn[aria-pressed="true"] .scene-pip {
    background: var(--sc, ${t.out});
    box-shadow: 0 0 8px var(--sc, ${t.out});
  }
  .palette-dots {
    display: inline-flex;
    gap: 3px;
  }
  .palette-dots i {
    display: block;
    width: 10px;
    height: 4px;
    background: var(--c);
  }
  .scene-name {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1.05rem;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: ${t.ink};
    line-height: 1.1;
  }
  .scene-mode {
    font-size: 0.74rem;
    color: ${t.muted};
  }

  .deck-foot {
    margin-top: auto;
    padding: 0.78rem 1rem;
    border-top: 1px solid ${t.rule};
    display: grid;
    gap: 0.45rem;
  }
  .peek-plate {
    all: unset;
    box-sizing: border-box;
    display: block;
    padding: 1px;
    cursor: pointer;
    background: #f5c26b;
    clip-path: polygon(9px 0, 100% 0, 100% calc(100% - 9px), calc(100% - 9px) 100%, 0 100%, 0 9px);
  }
  .peek-plate:hover { background: #ffe094; }
  .peek-plate:focus-visible { outline: 2px solid ${t.focus}; outline-offset: 2px; }
  .peek-plate-in {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.46rem 0.75rem;
    background: linear-gradient(180deg, #f2ba5c 0%, #dc9435 100%);
    color: #0b1320;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.86rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    clip-path: polygon(8.5px 0, 100% 0, 100% calc(100% - 8.5px), calc(100% - 8.5px) 100%, 0 100%, 0 8.5px);
  }
  .peek-plate:hover .peek-plate-in {
    background: linear-gradient(180deg, #ffce78 0%, #e8a243 100%);
  }
  .reset-btn {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
    text-align: center;
    padding: 0.3rem 0.5rem;
    font-size: 0.74rem;
    color: ${t.muted};
    border: 1px solid ${t.rule};
    background: ${t.page};
  }
  .reset-btn:hover { color: ${t.ink}; border-color: ${t.ruleStrong}; }
  .reset-btn:focus-visible { outline: 2px solid ${t.focus}; outline-offset: 1px; }

  /* Right Studio: Live 3D Monitor + 2x2 Hardware Switch Matrix */
  .studio {
    padding: 0.95rem 1.25rem 1.05rem;
    display: grid;
    grid-template-rows: minmax(11.5rem, 1fr) auto;
    gap: 0.9rem;
    min-height: 0;
    overflow: auto;
    scrollbar-width: thin;
    scrollbar-color: ${t.ruleStrong} transparent;
  }

  /* Live Real-Time 3D Monitor Viewport */
  .monitor-frame {
    position: relative;
    padding: 1px;
    background: ${t.ruleStrong};
    clip-path: polygon(12px 0, 100% 0, 100% calc(100% - 12px), calc(100% - 12px) 100%, 0 100%, 0 12px);
    min-height: 11.5rem;
    display: flex;
  }
  .monitor {
    position: relative;
    flex: 1;
    overflow: hidden;
    background: #070e18;
    clip-path: polygon(11px 0, 100% 0, 100% calc(100% - 11px), calc(100% - 11px) 100%, 0 100%, 0 11px);
  }
  .monitor pa-gate {
    position: absolute;
    inset: 0;
  }
  /* Crisp geometric ALTIMIT reticle overlay (no blur) */
  .hud {
    position: relative;
    z-index: 2;
    height: 100%;
    padding: 0.65rem 0.85rem;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    pointer-events: none;
    background: linear-gradient(180deg, rgba(6, 11, 20, 0.52) 0%, transparent 28%, transparent 66%, rgba(6, 11, 20, 0.72) 100%);
  }
  .hud-top, .hud-bot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
  }
  .hud-tag {
    display: inline-flex;
    align-items: center;
    gap: 0.38rem;
    padding: 0.14rem 0.48rem;
    background: rgba(9, 16, 28, 0.84);
    border: 1px solid rgba(232, 168, 72, 0.55);
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.74rem;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: #ffe094;
  }
  .hud-tag::before {
    content: "";
    width: 5px;
    height: 5px;
    transform: rotate(45deg);
    background: #3fb97a;
  }
  .hud-specs {
    font-size: 0.68rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: #dce7f3;
    padding: 0.14rem 0.48rem;
    background: rgba(9, 16, 28, 0.8);
    border: 1px solid rgba(90, 116, 150, 0.5);
    font-variant-numeric: tabular-nums;
  }
  .hud-desc {
    margin: 0;
    font-size: 0.8rem;
    color: #e6edf5;
    text-shadow: 0 1px 4px #040810;
  }
  .hud-btn {
    all: unset;
    pointer-events: auto;
    cursor: pointer;
    padding: 0.22rem 0.58rem;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.72rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    background: rgba(9, 16, 28, 0.88);
    color: #ffe094;
    border: 1px solid #e8a848;
    white-space: nowrap;
  }
  .hud-btn:hover { background: #e8a848; color: #09101c; }
  .hud-btn:focus-visible { outline: 2px solid ${t.focus}; outline-offset: 1px; }

  /* 2x2 Flat 1px-ruled Hardware Switch Matrix */
  .matrix {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    border-top: 1px solid ${t.rule};
    border-left: 1px solid ${t.rule};
    background: ${t.column};
  }
  .cell {
    padding: 0.68rem 0.85rem;
    border-right: 1px solid ${t.rule};
    border-bottom: 1px solid ${t.rule};
    display: grid;
    gap: 0.45rem;
    align-content: space-between;
  }
  .cell-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.5rem;
  }
  .cell-label {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.88rem;
    letter-spacing: 0.07em;
    text-transform: uppercase;
    color: ${t.ink};
  }
  .cell-sub {
    margin: 0;
    font-size: 0.75rem;
    line-height: 1.38;
    color: ${t.muted};
  }
  .ctrl-row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .seg {
    display: inline-flex;
    border: 1px solid ${t.rule};
    background: ${t.page};
  }
  .seg button {
    all: unset;
    cursor: pointer;
    padding: 0.3rem 0.72rem;
    font-size: 0.78rem;
    font-weight: 600;
    color: ${t.muted};
    border-right: 1px solid ${t.rule};
    transition: background 120ms, color 120ms;
  }
  .seg button:last-child { border-right: 0; }
  .seg button:hover { color: ${t.ink}; background: ${t.tile}; }
  .seg button[aria-pressed="true"] {
    background: ${t.out};
    color: #0b1320;
  }
  .seg button:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }

  .test-btn {
    all: unset;
    cursor: pointer;
    padding: 0.3rem 0.56rem;
    font-size: 0.74rem;
    font-weight: 600;
    color: ${t.glass};
    background: ${t.page};
    border: 1px solid ${t.rule};
  }
  .test-btn:hover { border-color: ${t.glass}; background: ${t.tile}; color: ${t.ink}; }
  .test-btn:focus-visible { outline: 2px solid ${t.focus}; outline-offset: 1px; }

  @container (max-width: 720px) {
    .layout { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
    .deck { border-right: 0; border-bottom: 1px solid ${t.rule}; }
    .deck-foot { display: none; }
    .scene-list { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .scene-btn { border-right: 1px solid ${t.rule}; padding: 0.55rem 0.7rem; }
    .scene-mode { display: none; }
    .studio { padding: 0.85rem; grid-template-rows: 10.5rem auto; }
    .matrix { grid-template-columns: minmax(0, 1fr); }
  }
`;

@route("/accessory")
@component("pa-accessory")
@styles(accessoryStyles)
export class Accessory extends LoomElement {
  @watch(wallpaper)
  @watch(theme)
  @watch(scanlines)
  @watch(reducedMotion)
  @watch(sfxEnabled)
  onChanged() {}

  private requestPeek() {
    window.dispatchEvent(new CustomEvent("pa-peek"));
  }

  private resetAll() {
    wallpaper.set("network");
    theme.set("dark");
    scanlines.set(true);
    reducedMotion.set(false);
    sfxEnabled.set(false);
    playTone("back", true);
  }

  update() {
    const activeWall = WALLPAPERS.find((w) => w.key === wallpaper.value) ?? WALLPAPERS[0];
    const meta = SCENE_META[activeWall.key] ?? SCENE_META.network;

    return (
      <div class="layout">
        <aside class="deck" aria-label="3D geometric wallpaper scenes">
          <div class="deck-head">
            <span>Environment</span>
            <strong>4 Scenes</strong>
          </div>
          <div class="scene-list" role="group" aria-label="Wallpaper selection">
            {WALLPAPERS.map((w) => {
              const sm = SCENE_META[w.key] ?? SCENE_META.twilight;
              return (
                <button
                  loom-key={w.key}
                  class="scene-btn"
                  aria-pressed={String(wallpaper.value === w.key)}
                  style={`--sc: ${sm.palette[0]}`}
                  onClick={() => {
                    wallpaper.set(w.key);
                    playTone("confirm");
                  }}
                >
                  <div class="scene-top">
                    <span class="scene-code">
                      <span class="scene-pip" aria-hidden="true" />
                      {sm.code}
                    </span>
                    <span class="palette-dots" aria-hidden="true">
                      {sm.palette.map((c) => <i style={`--c: ${c}`} />)}
                    </span>
                  </div>
                  <span class="scene-name">{w.name}</span>
                  <span class="scene-mode">{sm.mode}</span>
                </button>
              );
            })}
          </div>
          <div class="deck-foot">
            <button class="peek-plate" onClick={() => this.requestPeek()}>
              <span class="peek-plate-in">
                <span>Fullscreen Preview</span>
                <span aria-hidden="true">↗</span>
              </span>
            </button>
            <button class="reset-btn" onClick={() => this.resetAll()}>
              Reset defaults
            </button>
          </div>
        </aside>

        <div class="studio">
          <div class="monitor-frame" aria-label="Live 3D wallpaper monitor">
            <div class="monitor">
              <pa-gate wall={activeWall.key}></pa-gate>
              <div class="hud">
                <div class="hud-top">
                  <span class="hud-tag">
                    {meta.code} // {activeWall.name}
                  </span>
                  <span class="hud-specs">
                    {scanlines.value ? "CRT ON" : "CRT OFF"} · {reducedMotion.value ? "STATIC" : "LIVE 3D"}
                  </span>
                </div>
                <div class="hud-bot">
                  <p class="hud-desc">{activeWall.says}</p>
                  <button class="hud-btn" onClick={() => this.requestPeek()}>
                    Peek ↗
                  </button>
                </div>
              </div>
            </div>
          </div>

          <section class="matrix" aria-label="Display and audio preferences">
            <div class="cell">
              <div>
                <div class="cell-head">
                  <span class="cell-label">Pane Surface</span>
                </div>
                <p class="cell-sub">Dark matches piney-launcher; Auto tracks your OS.</p>
              </div>
              <div class="ctrl-row">
                <div class="seg" role="group" aria-label="Pane theme">
                  {THEMES.map((m) => (
                    <button
                      aria-pressed={String(theme.value === m.key)}
                      onClick={() => {
                        theme.set(m.key);
                        playTone("move");
                      }}
                    >
                      {m.name}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div class="cell">
              <div>
                <div class="cell-head">
                  <span class="cell-label">CRT Scanlines</span>
                </div>
                <p class="cell-sub">Horizontal line texture layered over the 3D scene.</p>
              </div>
              <div class="ctrl-row">
                <div class="seg" role="group" aria-label="CRT scanlines">
                  <button
                    aria-pressed={String(scanlines.value)}
                    onClick={() => {
                      scanlines.set(true);
                      playTone("move");
                    }}
                  >
                    On
                  </button>
                  <button
                    aria-pressed={String(!scanlines.value)}
                    onClick={() => {
                      scanlines.set(false);
                      playTone("move");
                    }}
                  >
                    Off
                  </button>
                </div>
              </div>
            </div>

            <div class="cell">
              <div>
                <div class="cell-head">
                  <span class="cell-label">3D Motion</span>
                </div>
                <p class="cell-sub">Freeze wallpaper animation and 3D icon rotation.</p>
              </div>
              <div class="ctrl-row">
                <div class="seg" role="group" aria-label="Motion preference">
                  <button
                    aria-pressed={String(!reducedMotion.value)}
                    onClick={() => {
                      reducedMotion.set(false);
                      playTone("move");
                    }}
                  >
                    Standard
                  </button>
                  <button
                    aria-pressed={String(reducedMotion.value)}
                    onClick={() => {
                      reducedMotion.set(true);
                      playTone("move");
                    }}
                  >
                    Reduced
                  </button>
                </div>
              </div>
            </div>

            <div class="cell">
              <div>
                <div class="cell-head">
                  <span class="cell-label">UI Chimes</span>
                </div>
                <p class="cell-sub">Synthesized ALTIMIT Web Audio tones on navigation.</p>
              </div>
              <div class="ctrl-row">
                <div class="seg" role="group" aria-label="UI sound effects">
                  <button
                    aria-pressed={String(sfxEnabled.value)}
                    onClick={() => {
                      sfxEnabled.set(true);
                      playTone("confirm", true);
                    }}
                  >
                    On
                  </button>
                  <button
                    aria-pressed={String(!sfxEnabled.value)}
                    onClick={() => sfxEnabled.set(false)}
                  >
                    Muted
                  </button>
                </div>
                <button
                  class="test-btn"
                  title="Play sample ALTIMIT chime"
                  onClick={() => playTone("gate", true)}
                >
                  Test ▷
                </button>
              </div>
            </div>
          </section>
        </div>
      </div>
    );
  }
}
