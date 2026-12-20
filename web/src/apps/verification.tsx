import { LoomElement, component, styles, css, reactive, inject, watch, mount } from "@toyz/loom";
import { route } from "@toyz/loom/router";
import { t } from "../tokens";
import { ENGINE_SPECS, REPO, DOCS } from "../data";
import { Cairns, CAIRNS_DOCS, CAIRNS_OPEN } from "../cairns";
import { playTone } from "../sound";

/**
 * 05. Verification (`/verification`, alias `/audio`):
 * Live parity & engine verification console backed by cairns `log.json`:
 *   - Overview: parity metrics, engine spec, per-area hours, 30-day cadence sparkline
 *   - Reference: all 68 cairns reference docs with section/status (`solid`/`partial`) filter
 *   - Open Unknowns: cairns's auto-derived unresolved questions across the log
 */

const fmt = new Intl.NumberFormat("en");

type TabId = "overview" | "docs" | "open";
const DOC_SECTIONS = ["engine", "formats", "port", "disc", "content"] as const;

const METRICS = [
  {
    value: "1,200+",
    label: "Automated tests",
    detail: "Unit, format, state and regression coverage across all 25 Rust crates.",
    accent: "#3fb97a",
  },
  {
    value: "85",
    label: "EE parity harnesses",
    detail: "Run the original PS2 functions in an EE interpreter beside the native Rust port.",
    accent: "#3cc8dc",
  },
  {
    value: "Frame-exact",
    label: "Movies & replays",
    detail: "MPEG-2 frames verified against ffmpeg; deterministic pad_log input replay.",
    accent: "#e8a848",
  },
];

const verifyStyles = css`
  :host { display: block; height: 100%; font-family: ${t.font}; color: ${t.ink}; }
  .console {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    height: 100%;
  }

  /* Sub-header Tab Strip */
  .tabs-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.45rem 1rem;
    padding: 0 1.25rem;
    background: ${t.column};
    border-bottom: 1px solid ${t.rule};
  }
  .tabs {
    display: flex;
    gap: 0.15rem;
  }
  .tab {
    all: unset;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 0.42rem;
    padding: 0.56rem 0.78rem;
    font-size: 0.8rem;
    font-weight: 600;
    color: ${t.muted};
    border-bottom: 2px solid transparent;
    margin-bottom: -1px;
  }
  .tab:hover { color: ${t.ink}; }
  .tab[aria-selected="true"] {
    color: ${t.ink};
    border-bottom-color: ${t.good};
  }
  .tab:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }
  .tab-count {
    font-size: 0.7rem;
    font-variant-numeric: tabular-nums;
    padding: 0.04rem 0.34rem;
    background: ${t.page};
    border: 1px solid ${t.rule};
    color: ${t.muted};
  }
  .tab[aria-selected="true"] .tab-count {
    border-color: ${t.good};
    color: ${t.good};
  }

  .ext-links {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    font-size: 0.75rem;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
  }
  .ext-links strong { color: ${t.ink}; }
  .ext-links a { color: ${t.glass}; text-decoration: none; }
  .ext-links a:hover { text-decoration: underline; }

  /* Tab 1: Overview */
  .sheet {
    padding: 0.85rem 1.25rem 0.95rem;
    display: grid;
    gap: 0.75rem;
    align-content: start;
    overflow: auto;
    scrollbar-width: thin;
    scrollbar-color: ${t.ruleStrong} transparent;
  }
  .metrics {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    border: 1px solid ${t.rule};
    background: ${t.column};
  }
  .metric {
    padding: 0.58rem 0.8rem;
    border-right: 1px solid ${t.rule};
    border-top: 3px solid var(--mc);
    display: grid;
    gap: 0.12rem;
    align-content: start;
  }
  .metric:last-child { border-right: 0; }
  .metric-val {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1.32rem;
    line-height: 1;
    color: var(--mc);
    font-variant-numeric: tabular-nums;
  }
  .metric-label { font-size: 0.81rem; font-weight: 600; color: ${t.ink}; }
  .metric-detail { font-size: 0.74rem; line-height: 1.38; color: ${t.muted}; }

  .spec-head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.25rem 1rem;
    margin-bottom: 0.4rem;
  }
  h2 { margin: 0; font-size: 0.96rem; font-weight: 600; color: ${t.ink}; }
  .spec-meta {
    margin: 0;
    font-size: 0.75rem;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
  }
  .spec-meta strong { color: ${t.ink}; }

  dl {
    margin: 0;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    border-top: 1px solid ${t.rule};
    border-left: 1px solid ${t.rule};
    font-size: 0.81rem;
    line-height: 1.38;
  }
  .spec-row {
    display: grid;
    grid-template-columns: 6rem minmax(0, 1fr);
    gap: 0.2rem 0.68rem;
    padding: 0.42rem 0.68rem;
    border-right: 1px solid ${t.rule};
    border-bottom: 1px solid ${t.rule};
  }
  .spec-row.wide { grid-column: 1 / -1; }
  dt { color: ${t.muted}; font-weight: 600; }
  dd { margin: 0; color: ${t.text}; }
  dd.first { color: ${t.ink}; font-weight: 600; }

  /* Live Cairns Telemetry Bar (Areas + Hours + 30-day Sparkline) */
  .telemetry {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 0.6rem 1rem;
    padding: 0.5rem 0.75rem;
    background: ${t.column};
    border: 1px solid ${t.rule};
  }
  .areas-wrap {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem 0.42rem;
    font-size: 0.73rem;
    color: ${t.muted};
  }
  .areas-title {
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    font-size: 0.66rem;
    color: ${t.ink};
    margin-right: 0.2rem;
  }
  .area-chip {
    display: inline-flex;
    align-items: center;
    gap: 0.28rem;
    padding: 0.08rem 0.42rem;
    background: ${t.page};
    border: 1px solid ${t.rule};
    font-variant-numeric: tabular-nums;
  }
  .area-chip strong { color: ${t.ink}; font-weight: 600; }
  .area-hrs { color: ${t.glass}; font-size: 0.69rem; }

  .spark-box {
    display: grid;
    gap: 0.16rem;
    justify-items: end;
    padding-left: 0.85rem;
    border-left: 1px solid ${t.rule};
  }
  .spark-label {
    font-size: 0.64rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
  }
  .spark {
    display: grid;
    grid-template-columns: repeat(30, 4px);
    gap: 2px;
    align-items: end;
    height: 1.35rem;
  }
  .spark i {
    display: block;
    background: ${t.rule};
    min-height: 2px;
  }
  .spark i.hot { background: ${t.out}; }

  /* Tab 2 & 3: Reference Docs & Open Unknowns */
  .sub-view {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
  }
  .filter-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.45rem 0.75rem;
    padding: 0.5rem 1.25rem;
    background: ${t.page};
    border-bottom: 1px solid ${t.rule};
  }
  .pill-group {
    display: inline-flex;
    flex-wrap: wrap;
    border: 1px solid ${t.rule};
    background: ${t.column};
  }
  .pill-group button {
    all: unset;
    cursor: pointer;
    padding: 0.2rem 0.52rem;
    font-size: 0.72rem;
    font-weight: 600;
    color: ${t.muted};
    border-right: 1px solid ${t.rule};
    transition: background 120ms, color 120ms;
  }
  .pill-group button:last-child { border-right: 0; }
  .pill-group button:hover { color: ${t.ink}; background: ${t.tile}; }
  .pill-group button[aria-pressed="true"] {
    background: ${t.out};
    color: #0b1320;
  }
  .pill-group button.solid[aria-pressed="true"] {
    background: ${t.good};
    color: #061710;
  }
  .pill-group button.partial[aria-pressed="true"] {
    background: ${t.out};
    color: #160d02;
  }
  .pill-group button:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }
  .filter-right {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .search-wrap {
    position: relative;
    display: flex;
    align-items: center;
  }
  .search-ico {
    position: absolute;
    left: 0.48rem;
    width: 0.74rem;
    height: 0.74rem;
    color: ${t.muted};
    pointer-events: none;
  }
  .search {
    box-sizing: border-box;
    width: 11.5rem;
    padding: 0.22rem 1.5rem 0.22rem 1.55rem;
    font: inherit;
    font-size: 0.74rem;
    color: ${t.ink};
    background: ${t.column};
    border: 1px solid ${t.rule};
  }
  .search::placeholder { color: ${t.faint}; }
  .search:focus { outline: 2px solid ${t.focus}; outline-offset: -1px; border-color: ${t.ruleStrong}; }
  .clear-btn {
    all: unset;
    position: absolute;
    right: 0.28rem;
    width: 1.1rem;
    height: 1.1rem;
    display: grid;
    place-items: center;
    cursor: pointer;
    font-size: 0.82rem;
    color: ${t.muted};
  }
  .clear-btn:hover { color: ${t.ink}; }
  .reset-link {
    all: unset;
    cursor: pointer;
    font-size: 0.72rem;
    font-weight: 600;
    color: ${t.out};
  }
  .reset-link:hover { text-decoration: underline; }

  .list-scroll {
    overflow: auto;
    scrollbar-width: thin;
    scrollbar-color: ${t.ruleStrong} transparent;
  }
  .doc-row {
    display: grid;
    grid-template-columns: 4.5rem minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 0.45rem 0.85rem;
    padding: 0.52rem 1.25rem;
    border-bottom: 1px solid ${t.rule};
    text-decoration: none;
    color: ${t.ink};
  }
  .doc-row:hover { background: ${t.tile}; }
  .status-tag {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0.08rem 0.36rem;
    font-size: 0.64rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    border: 1px solid ${t.rule};
    background: ${t.column};
  }
  .status-tag.solid { color: ${t.good}; border-color: ${t.good}; }
  .status-tag.partial { color: ${t.out}; border-color: ${t.out}; }

  .doc-main { display: grid; gap: 0.08rem; min-width: 0; }
  .doc-title { font-size: 0.86rem; font-weight: 600; color: ${t.ink}; }
  .doc-slug { font-size: 0.72rem; color: ${t.muted}; }
  .doc-vols {
    display: flex;
    gap: 0.2rem;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  .vol-tag {
    font-size: 0.64rem;
    font-weight: 600;
    letter-spacing: 0.06em;
    padding: 0.04rem 0.3rem;
    background: ${t.column};
    border: 1px solid ${t.rule};
    color: ${t.muted};
  }
  .doc-meta {
    font-size: 0.72rem;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  /* Open unknowns rows */
  .open-row {
    display: grid;
    gap: 0.2rem;
    padding: 0.62rem 1.25rem;
    border-bottom: 1px solid ${t.rule};
    text-decoration: none;
    color: ${t.ink};
  }
  .open-row:hover { background: ${t.tile}; }
  .open-top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.6rem;
    font-size: 0.74rem;
    font-variant-numeric: tabular-nums;
  }
  .open-id { color: ${t.out}; font-weight: 600; }
  .open-title { font-weight: 600; color: ${t.ink}; margin-left: 0.45rem; }
  .open-right { color: ${t.muted}; white-space: nowrap; }
  .open-preview {
    margin: 0;
    font-size: 0.8rem;
    line-height: 1.44;
    color: ${t.text};
  }
  .empty-state {
    padding: 1.5rem 1.25rem;
    font-size: 0.84rem;
    color: ${t.muted};
  }

  @container (max-width: 720px) {
    .tabs-bar, .filter-bar { padding-inline: 0.85rem; }
    .ext-links { display: none; }
    .sheet { padding: 0.8rem 0.9rem 1.15rem; }
    .metrics { grid-template-columns: minmax(0, 1fr); }
    .metric { border-right: 0; border-bottom: 1px solid ${t.rule}; }
    .metric:last-child { border-bottom: 0; }
    dl { grid-template-columns: minmax(0, 1fr); }
    .telemetry { grid-template-columns: minmax(0, 1fr); }
    .spark-box { border-left: 0; padding-left: 0; justify-items: start; border-top: 1px solid ${t.rule}; padding-top: 0.45rem; }
    .doc-row { grid-template-columns: 4.2rem minmax(0, 1fr); padding-inline: 0.85rem; }
    .doc-vols, .doc-meta { display: none; }
    .open-row { padding-inline: 0.85rem; }
  }
`;

@route("/verification")
@route("/audio")
@component("pa-verification")
@styles(verifyStyles)
export class VerificationApp extends LoomElement {
  @inject(Cairns) accessor cairns!: Cairns;
  @reactive accessor tab: TabId = "overview";
  @reactive accessor docSection = "";
  @reactive accessor docStatus = "";
  @reactive accessor query = "";

  @watch(Cairns, "data")
  onCairns() {}

  @watch(Cairns, "loading")
  onLoading() {}

  @mount
  boot() {
    this.cairns.ensureLoaded();
  }

  private setTab(next: TabId) {
    this.tab = next;
    this.query = "";
    playTone("move");
  }

  update() {
    const snap = this.cairns.data.value;
    const loading = this.cairns.loading.value;
    const topAreas = snap.areas.slice(0, 6);
    const maxDay = Math.max(1, ...snap.activity.map((d) => d.count));
    const q = this.query.trim().toLowerCase();

    const filteredDocs = snap.docs.filter((d) => {
      if (this.docSection && d.section !== this.docSection) return false;
      if (this.docStatus && d.status !== this.docStatus) return false;
      if (!q) return true;
      return (
        d.title.toLowerCase().includes(q) ||
        d.slug.toLowerCase().includes(q) ||
        d.volumes.some((v) => v.toLowerCase().includes(q))
      );
    });

    const filteredOpen = snap.openQuestions.filter((item) => {
      if (!q) return true;
      return (
        String(item.entry).includes(q) ||
        item.title.toLowerCase().includes(q) ||
        item.preview.toLowerCase().includes(q)
      );
    });

    return (
      <div class="console">
        <div class="tabs-bar">
          <div class="tabs" role="tablist" aria-label="Verification views">
            <button
              class="tab"
              role="tab"
              aria-selected={String(this.tab === "overview")}
              onClick={() => this.setTab("overview")}
            >
              Overview
            </button>
            <button
              class="tab"
              role="tab"
              aria-selected={String(this.tab === "docs")}
              onClick={() => this.setTab("docs")}
            >
              Reference
              <span class="tab-count">{fmt.format(snap.docsCount)}</span>
            </button>
            <button
              class="tab"
              role="tab"
              aria-selected={String(this.tab === "open")}
              onClick={() => this.setTab("open")}
            >
              Open Unknowns
              <span class="tab-count">
                {snap.openQuestionsCount ? fmt.format(snap.openQuestionsCount) : "…"}
              </span>
            </button>
          </div>
          <div class="ext-links">
            <span>
              <strong>{fmt.format(snap.solidDocs)}</strong> solid · <strong>{fmt.format(snap.partialDocs)}</strong> partial
            </span>
            <a href={REPO} target="_blank" rel="noopener">GitHub</a>
            <a href={DOCS} target="_blank" rel="noopener">Cairns site</a>
          </div>
        </div>

        {this.tab === "overview" ? (
          <div class="sheet" role="tabpanel" aria-label="Parity overview">
            <section class="metrics" aria-label="Verification highlights">
              {METRICS.map((m) => (
                <div class="metric" style={`--mc: ${m.accent}`}>
                  <span class="metric-val">{m.value}</span>
                  <span class="metric-label">{m.label}</span>
                  <span class="metric-detail">{m.detail}</span>
                </div>
              ))}
            </section>

            <section aria-label="Engine architecture and verification">
              <div class="spec-head">
                <h2>Engine &amp; parity specification</h2>
                <p class="spec-meta">
                  <strong>{fmt.format(snap.count)}</strong> entries ·{" "}
                  <strong>{fmt.format(Math.round(snap.minutes / 60))}</strong> hours ·{" "}
                  <strong>{fmt.format(snap.activeDays)}</strong> active days
                </p>
              </div>
              <dl>
                {ENGINE_SPECS.map(([k, v], i) => (
                  <div class={i === 0 ? "spec-row wide" : "spec-row"}>
                    <dt>{k}</dt>
                    <dd class={i === 0 ? "first" : ""}>{v}</dd>
                  </div>
                ))}
              </dl>
            </section>

            {topAreas.length ? (
              <div class="telemetry" aria-label="Cairns worklog telemetry">
                <div class="areas-wrap">
                  <span class="areas-title">Cairns areas</span>
                  {topAreas.map((a) => (
                    <span class="area-chip" title={a.about || a.name}>
                      <span>{a.name}</span>
                      <strong>{a.count}</strong>
                      {a.minutes >= 60 ? <span class="area-hrs">{Math.round(a.minutes / 60)}h</span> : null}
                    </span>
                  ))}
                </div>
                {snap.activity.length ? (
                  <div class="spark-box" title="Worklog entries per day over the last 30 days">
                    <span class="spark-label">30-day cadence</span>
                    <div class="spark" aria-hidden="true">
                      {snap.activity.map((d) => {
                        const pct = d.count ? Math.max(18, Math.round((d.count / maxDay) * 100)) : 8;
                        return (
                          <i
                            class={d.count ? "hot" : ""}
                            style={`height: ${pct}%`}
                            title={`${d.date}: ${d.count} ${d.count === 1 ? "entry" : "entries"}`}
                          />
                        );
                      })}
                    </div>
                  </div>
                ) : null}
              </div>
            ) : null}
          </div>
        ) : this.tab === "docs" ? (
          <div class="sub-view" role="tabpanel" aria-label="Cairns reference documentation">
            <div class="filter-bar">
              <div class="pill-group" role="group" aria-label="Filter by section">
                <button
                  aria-pressed={String(this.docSection === "")}
                  onClick={() => {
                    this.docSection = "";
                    playTone("move");
                  }}
                >
                  All ({snap.docs.length || snap.docsCount})
                </button>
                {DOC_SECTIONS.map((sec) => (
                  <button
                    aria-pressed={String(this.docSection === sec)}
                    onClick={() => {
                      this.docSection = this.docSection === sec ? "" : sec;
                      playTone("move");
                    }}
                  >
                    {sec}
                  </button>
                ))}
              </div>
              <div class="filter-right">
                <div class="pill-group" role="group" aria-label="Filter by status">
                  <button
                    class="solid"
                    aria-pressed={String(this.docStatus === "solid")}
                    onClick={() => {
                      this.docStatus = this.docStatus === "solid" ? "" : "solid";
                      playTone("move");
                    }}
                  >
                    Solid ({snap.solidDocs})
                  </button>
                  <button
                    class="partial"
                    aria-pressed={String(this.docStatus === "partial")}
                    onClick={() => {
                      this.docStatus = this.docStatus === "partial" ? "" : "partial";
                      playTone("move");
                    }}
                  >
                    Partial ({snap.partialDocs})
                  </button>
                </div>
                <div class="search-wrap">
                  <svg class="search-ico" viewBox="0 0 16 16" aria-hidden="true">
                    <circle cx={7} cy={7} r={4.5} fill="none" stroke="currentColor" stroke-width="1.5" />
                    <line x1={10.4} y1={10.4} x2={14} y2={14} stroke="currentColor" stroke-width="1.6" stroke-linecap="square" />
                  </svg>
                  <input
                    class="search"
                    type="text"
                    placeholder="Filter docs or volume..."
                    aria-label="Filter reference docs"
                    value={this.query}
                    onInput={(ev: Event) => {
                      this.query = (ev.target as HTMLInputElement).value;
                    }}
                  />
                  {this.query ? (
                    <button class="clear-btn" aria-label="Clear search" onClick={() => (this.query = "")}>×</button>
                  ) : null}
                </div>
                {this.docSection || this.docStatus || this.query ? (
                  <button
                    class="reset-link"
                    onClick={() => {
                      this.docSection = "";
                      this.docStatus = "";
                      this.query = "";
                      playTone("move");
                    }}
                  >
                    Reset
                  </button>
                ) : null}
              </div>
            </div>
            <div class="list-scroll">
              {filteredDocs.length ? (
                filteredDocs.map((d) => (
                  <a class="doc-row" loom-key={d.slug} href={d.url} target="_blank" rel="noopener">
                    <span class={`status-tag ${d.status}`}>{d.status}</span>
                    <div class="doc-main">
                      <span class="doc-title">{d.title}</span>
                      <span class="doc-slug">{d.slug}</span>
                    </div>
                    <div class="doc-vols">
                      {d.volumes.map((v) => <span class="vol-tag">{v}</span>)}
                    </div>
                    <span class="doc-meta">
                      {d.worklogCount} logs{d.coversCount ? ` · ${d.coversCount} sym` : ""} ↗
                    </span>
                  </a>
                ))
              ) : (
                <div class="empty-state">
                  {loading
                    ? "Loading live cairns reference index..."
                    : snap.docs.length
                      ? "No reference docs match that filter."
                      : (
                        <span>
                          Browse all reference docs directly on{" "}
                          <a href={CAIRNS_DOCS} target="_blank" rel="noopener">cairns docs →</a>
                        </span>
                      )}
                </div>
              )}
            </div>
          </div>
        ) : (
          <div class="sub-view" role="tabpanel" aria-label="Cairns open unknowns">
            <div class="filter-bar">
              <span class="spec-meta">
                <strong>{fmt.format(snap.openQuestionsCount)}</strong> open entries ·{" "}
                <strong>{fmt.format(snap.openItemsCount)}</strong> items — auto-closed when a later worklog resolves them
              </span>
              <div class="filter-right">
                <div class="search-wrap">
                  <svg class="search-ico" viewBox="0 0 16 16" aria-hidden="true">
                    <circle cx={7} cy={7} r={4.5} fill="none" stroke="currentColor" stroke-width="1.5" />
                    <line x1={10.4} y1={10.4} x2={14} y2={14} stroke="currentColor" stroke-width="1.6" stroke-linecap="square" />
                  </svg>
                  <input
                    class="search"
                    type="text"
                    placeholder="Search open unknowns..."
                    aria-label="Filter open unknowns"
                    value={this.query}
                    onInput={(ev: Event) => {
                      this.query = (ev.target as HTMLInputElement).value;
                    }}
                  />
                  {this.query ? (
                    <button class="clear-btn" aria-label="Clear search" onClick={() => (this.query = "")}>×</button>
                  ) : null}
                </div>
                <a class="ext-links" href={CAIRNS_OPEN} target="_blank" rel="noopener">
                  All on cairns ↗
                </a>
              </div>
            </div>
            <div class="list-scroll">
              {filteredOpen.length ? (
                filteredOpen.map((item) => (
                  <a class="open-row" loom-key={String(item.entry)} href={item.url} target="_blank" rel="noopener">
                    <div class="open-top">
                      <span>
                        <span class="open-id">#{item.entry}</span>
                        <span class="open-title">{item.title}</span>
                      </span>
                      <span class="open-right">
                        {item.itemsCount > 1 ? `${item.itemsCount} items · ` : ""}
                        {item.date} ↗
                      </span>
                    </div>
                    <p class="open-preview">{item.preview}</p>
                  </a>
                ))
              ) : (
                <div class="empty-state">
                  {loading
                    ? "Loading live cairns open questions..."
                    : snap.openQuestions.length
                      ? "No open unknowns match that search."
                      : (
                        <span>
                          View all open questions on{" "}
                          <a href={CAIRNS_OPEN} target="_blank" rel="noopener">cairns open →</a>
                        </span>
                      )}
                </div>
              )}
            </div>
          </div>
        )}
      </div>
    );
  }
}
