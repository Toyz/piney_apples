import { LoomElement, component, styles, css, prop, app, mount, inject, watch } from "@toyz/loom";
import { route, LoomRouter } from "@toyz/loom/router";
import { t } from "../tokens";
import { VOLUMES, chosen } from "../data";
import { Mark } from "../marks";
import { Cairns, CAIRNS_DOCS, type CairnsDoc } from "../cairns";
import { playTone } from "../sound";

/**
 * 06. Data (`/data` and `/data/:vol`): IMOQ Memory Card slot manager —
 * left vertical slot list (`SLOT 01..04`) + right crisp 1px-ruled volume dossier
 * enriched with live per-volume cairns reference docs.
 */

const dataStyles = css`
  :host { display: block; height: 100%; font-family: ${t.font}; color: ${t.ink}; }
  .layout {
    display: grid;
    grid-template-columns: 16rem minmax(0, 1fr);
    height: 100%;
  }

  /* Left Memory Card Slot List */
  .slots {
    background: ${t.column};
    border-right: 1px solid ${t.rule};
    display: flex;
    flex-direction: column;
    overflow: auto;
  }
  .slots-head {
    padding: 0.72rem 1rem;
    border-bottom: 1px solid ${t.rule};
    font-size: 0.76rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: ${t.muted};
    font-weight: 600;
  }
  .slot-btn {
    all: unset;
    box-sizing: border-box;
    position: relative;
    width: 100%;
    cursor: pointer;
    padding: 0.78rem 1rem 0.82rem;
    border-bottom: 1px solid ${t.rule};
    display: grid;
    gap: 0.14rem;
    transition: background 140ms;
  }
  .slot-btn::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--vc);
    opacity: 0.45;
    transition: opacity 140ms, height 140ms;
  }
  .slot-btn:hover { background: ${t.tile}; }
  .slot-btn:hover::after { opacity: 0.8; }
  .slot-btn[aria-selected="true"] { background: ${t.hover}; }
  .slot-btn[aria-selected="true"]::after { opacity: 1; height: 3px; }
  .slot-btn:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }
  .slot-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.7rem;
    font-variant-numeric: tabular-nums;
  }
  .slot-id {
    display: inline-flex;
    align-items: center;
    gap: 0.38rem;
    color: var(--vc);
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .slot-pip {
    width: 6px;
    height: 6px;
    transform: rotate(45deg);
    background: ${t.ruleStrong};
  }
  .slot-btn[aria-selected="true"] .slot-pip {
    background: var(--vc);
    box-shadow: 0 0 8px var(--vc);
  }
  .slot-state { color: ${t.good}; font-weight: 600; font-size: 0.66rem; letter-spacing: 0.06em; }
  .slot-name {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1.14rem;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: ${t.ink};
  }
  .slot-disc { font-size: 0.75rem; color: ${t.muted}; font-variant-numeric: tabular-nums; }

  .slots-note {
    margin-top: auto;
    padding: 0.85rem 1rem;
    border-top: 1px solid ${t.rule};
    font-size: 0.77rem;
    line-height: 1.48;
    color: ${t.muted};
  }

  /* Right Volume Dossier — compact so all 4 volumes fit cleanly without scroll */
  .pane {
    overflow: auto;
    padding: 0.95rem 1.4rem 1.05rem;
    scrollbar-width: thin;
    scrollbar-color: ${t.ruleStrong} transparent;
  }
  .dossier-head {
    display: grid;
    grid-template-columns: 7.6rem minmax(0, 1fr);
    gap: 1.1rem;
    align-items: center;
    padding-bottom: 0.78rem;
    border-bottom: 1px solid ${t.rule};
  }
  .art {
    color: var(--tint);
    padding: 0.55rem;
    border: 1px solid ${t.rule};
    background: ${t.column};
  }
  .mark { width: 100%; height: auto; overflow: visible; display: block; }
  .mark .stroke { stroke-dasharray: none; }
  @media (prefers-reduced-motion: no-preference) {
    .mark .stroke { stroke-dasharray: 1; stroke-dashoffset: 0; animation: draw 0.45s cubic-bezier(0.4, 0, 0.2, 1) both; }
    .mark .dot { animation: show 0.22s 0.3s ease-out both; }
  }
  @keyframes draw { from { stroke-dashoffset: 1; } }
  @keyframes show { from { opacity: 0; } }

  .eyebrow {
    margin: 0;
    color: var(--tint);
    font-weight: 600;
    font-size: 0.76rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  h2 {
    margin: 0.08rem 0 0.12rem;
    font-family: ${t.display};
    font-weight: 900;
    font-size: clamp(1.6rem, 4cqi, 2.15rem);
    line-height: 1.02;
    text-transform: uppercase;
    word-break: keep-all;
    overflow-wrap: normal;
  }
  .prefix { color: ${t.muted}; }
  .serial { margin: 0; color: ${t.muted}; font-size: 0.83rem; font-variant-numeric: tabular-nums; }

  dl { margin: 0; font-size: 0.85rem; line-height: 1.44; }
  .row {
    display: grid;
    grid-template-columns: 6rem minmax(0, 1fr);
    gap: 0.25rem 1rem;
    padding: 0.48rem 0;
    border-bottom: 1px solid ${t.rule};
  }
  dt { color: ${t.muted}; font-weight: 600; }
  dd { margin: 0; color: ${t.text}; }

  .doc-links {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem 0.45rem;
  }
  .doc-pill {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.1rem 0.45rem;
    font-size: 0.75rem;
    background: ${t.column};
    border: 1px solid ${t.rule};
    color: ${t.ink};
    text-decoration: none;
  }
  .doc-pill:hover { border-color: var(--tint); background: ${t.hover}; }
  .doc-pill .pip {
    width: 5px;
    height: 5px;
    transform: rotate(45deg);
    background: ${t.out};
  }
  .doc-pill.solid .pip { background: ${t.good}; }
  .doc-more {
    font-size: 0.74rem;
    color: ${t.glass};
    text-decoration: none;
  }
  .doc-more:hover { text-decoration: underline; }

  /* Carry-over Strip */
  .chain {
    margin-top: 0.78rem;
    display: grid;
    gap: 0.38rem;
  }
  .chain-label {
    font-size: 0.75rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: ${t.muted};
  }
  .nodes {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.38rem;
    font-size: 0.82rem;
  }
  .node {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.24rem 0.6rem;
    background: ${t.column};
    border: 1px solid ${t.rule};
    color: ${t.text};
    font-size: 0.8rem;
  }
  .node::before {
    content: "";
    width: 6px;
    height: 6px;
    background: var(--vc);
    transform: rotate(45deg);
    flex-shrink: 0;
  }
  .node.active {
    background: ${t.hover};
    border-color: var(--vc);
    color: ${t.ink};
    font-weight: 600;
  }
  .arrow { color: ${t.muted}; }

  .inf { --tint: ${t.inf}; }
  .mut { --tint: ${t.mut}; }
  .out { --tint: ${t.out}; }
  .qua { --tint: ${t.qua}; }

  @container (max-width: 700px) {
    .layout { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
    .slots { border-right: 0; border-bottom: 1px solid ${t.rule}; }
    .slots-head, .slots-note, .slot-disc, .slot-state { display: none; }
    .slot-list { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); }
    .slot-btn { border-right: 1px solid ${t.rule}; border-bottom: 0; padding: 0.45rem 0.35rem; }
    .slot-name { font-size: 0.76rem; letter-spacing: 0.02em; }
    .pane { padding: 1rem 1rem 1.4rem; }
    .dossier-head { grid-template-columns: minmax(0, 1fr); gap: 0.9rem; }
    .art { max-width: 9rem; }
    .row { grid-template-columns: minmax(0, 1fr); }
  }
`;

@route("/data")
@route("/data/:vol")
@component("pa-data")
@styles(dataStyles)
export class DataApp extends LoomElement {
  @inject(Cairns) accessor cairns!: Cairns;
  @prop accessor vol = "inf";

  @watch(Cairns, "data")
  onCairns() {}

  private currentIndex(): number {
    const key = (this.vol || "inf").toLowerCase();
    const idx = VOLUMES.findIndex((v) => v.key === key);
    return idx >= 0 ? idx : 0;
  }

  @mount
  boot() {
    chosen.set(this.currentIndex());
    this.cairns.ensureLoaded();
  }

  private select(key: string, idx: number) {
    this.vol = key;
    chosen.set(idx);
    playTone("move");
    void app.get(LoomRouter).go(`/data/${key}`);
  }

  private volumeDocs(volKey: string, docs: CairnsDoc[]): { featured: CairnsDoc[]; total: number } {
    const code = volKey.toUpperCase();
    const matching = docs.filter((d) => d.volumes.includes(code));
    const sorted = [...matching].sort((a, b) => {
      const aDisc = a.section === "disc" ? 0 : 1;
      const bDisc = b.section === "disc" ? 0 : 1;
      if (aDisc !== bDisc) return aDisc - bDisc;
      const aSolo = a.volumes.length === 1 ? 0 : 1;
      const bSolo = b.volumes.length === 1 ? 0 : 1;
      if (aSolo !== bSolo) return aSolo - bSolo;
      return b.worklogCount - a.worklogCount;
    });
    return { featured: sorted.slice(0, 3), total: matching.length };
  }

  update() {
    const idx = this.currentIndex();
    chosen.set(idx);
    const v = VOLUMES[idx];
    const snap = this.cairns.data.value;
    const { featured, total } = this.volumeDocs(v.key, snap.docs);

    return (
      <div class="layout">
        <aside class="slots" aria-label="Memory card volume slots">
          <div class="slots-head">Memory Card // 4 Volumes</div>
          <div class="slot-list" role="tablist">
            {VOLUMES.map((item, i) => (
              <button
                loom-key={item.key}
                role="tab"
                class="slot-btn"
                aria-selected={String(i === idx)}
                style={`--vc: ${item.color}`}
                onClick={() => this.select(item.key, i)}
              >
                <div class="slot-top">
                  <span class="slot-id">
                    <span class="slot-pip" aria-hidden="true" />
                    MC0 // 0{item.number}
                  </span>
                  <span class="slot-state">PLAYABLE</span>
                </div>
                <span class="slot-name">{item.name}</span>
                <span class="slot-disc">{item.disc}</span>
              </button>
            ))}
          </div>
          <div class="slots-note">
            All four parts share one native install and one virtual memory card, opening on Outbreak&apos;s four-part selector.
          </div>
        </aside>

        <article class={`pane ${v.key}`} role="tabpanel" aria-label={`.hack//${v.name}`}>
          <div class="dossier-head">
            <div class="art" loom-key={`mark-${v.key}`}>{Mark(v, `data-clip-${v.key}`)}</div>
            <div>
              <p class="eyebrow">Volume {v.number} · End-to-End Playable</p>
              <h2>
                <span class="prefix">.hack//</span>
                <wbr />
                {v.name}
              </h2>
              <p class="serial">{v.disc} · North American PS2 release</p>
            </div>
          </div>

          <dl>
            <div class="row">
              <dt>Plays</dt>
              <dd>From power-on to the ending and staff roll.</dd>
            </div>
            <div class="row">
              <dt>Coverage</dt>
              <dd>{v.status}</dd>
            </div>
            <div class="row">
              <dt>Save data</dt>
              <dd>
                {v.carries
                  ? `Carries ${v.carries}'s clear data forward on the shared memory card, matching the PS2 game.`
                  : "Opening volume: its clear data carries straight into Mutation."}
              </dd>
            </div>
            <div class="row">
              <dt>Build</dt>
              <dd>{v.carries ? "Built alongside Infection's disc into one shared native install." : "Builds on its own into the shared native install."}</dd>
            </div>
            <div class="row">
              <dt>Reference</dt>
              <dd>
                {featured.length ? (
                  <div class="doc-links">
                    {featured.map((d) => (
                      <a
                        class={`doc-pill ${d.status}`}
                        href={d.url}
                        target="_blank"
                        rel="noopener"
                        title={`${d.slug} (${d.status})`}
                      >
                        <span class="pip" aria-hidden="true" />
                        <span>{d.title}</span>
                      </a>
                    ))}
                    <a class="doc-more" href={CAIRNS_DOCS} target="_blank" rel="noopener">
                      +{Math.max(0, total - featured.length)} {v.key.toUpperCase()} docs ↗
                    </a>
                  </div>
                ) : (
                  <a class="doc-more" href={CAIRNS_DOCS} target="_blank" rel="noopener">
                    Browse cairns reference docs ↗
                  </a>
                )}
              </dd>
            </div>
          </dl>

          <div class="chain">
            <span class="chain-label">Clear-data transfer chain</span>
            <div class="nodes">
              {VOLUMES.map((item, i) => (
                <>
                  <span class={i === idx ? "node active" : "node"} style={`--vc: ${item.color}`}>
                    {item.roman}. {item.name}
                  </span>
                  {i < VOLUMES.length - 1 ? <span class="arrow" aria-hidden="true">→</span> : null}
                </>
              ))}
            </div>
          </div>
        </article>
      </div>
    );
  }
}
