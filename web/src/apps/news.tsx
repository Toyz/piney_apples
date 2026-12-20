import { LoomElement, component, styles, css, reactive, inject, watch, mount, on } from "@toyz/loom";
import { route } from "@toyz/loom/router";
import { t } from "../tokens";
import { DOCS, seenNews } from "../data";
import { Cairns, CAIRNS_FEED, formatDuration } from "../cairns";
import { markdown } from "../md";
import { playTone } from "../sound";

/**
 * 03. News (`/news`): Full-article ALTIMIT Web News reader.
 * - Single-row full-width control ribbon: search across all 679+ entries, full 18-area
 *   selector dropdown, `All | Resolved | Superseded` mode toggle, and Atom feed link.
 * - Full-height 2-column editorial split: 8-9 scannable headlines on the left, and the
 *   COMPLETE rendered worklog article on the right (local build-time bodies for the latest
 *   30 entries + all 679+ bodies hydrated live from cairns `log.json`), with clickable
 *   in-app `[[N]]` / `Supersedes #N` / `Resolves #N` cross-links and history Back button.
 */

const fmt = new Intl.NumberFormat("en");
const PAGE_SIZE = 60;

type ModeFilter = "all" | "resolved" | "updated";

const newsStyles = css`
  :host { display: block; height: 100%; font-family: ${t.font}; color: ${t.ink}; }
  .portal {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    height: 100%;
  }

  /* ── Single-Row Full-Width Control Ribbon ── */
  .ribbon {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.45rem 0.75rem;
    padding: 0.48rem 1.05rem;
    background: ${t.column};
    border-bottom: 1px solid ${t.rule};
  }
  .rib-left {
    display: flex;
    align-items: center;
    gap: 0.48rem;
    flex-shrink: 0;
  }
  .mast-name {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.92rem;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: ${t.good};
  }
  .live-pip {
    display: inline-flex;
    align-items: center;
    gap: 0.24rem;
    padding: 0.05rem 0.36rem;
    font-size: 0.6rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: ${t.good};
    background: ${t.page};
    border: 1px solid ${t.rule};
  }
  .live-pip::before {
    content: "";
    width: 5px;
    height: 5px;
    background: ${t.good};
    transform: rotate(45deg);
  }
  .mast-stat {
    font-size: 0.72rem;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
  }
  .mast-stat strong { color: ${t.ink}; }

  .rib-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.42rem;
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
    width: 12.8rem;
    padding: 0.22rem 1.5rem 0.22rem 1.55rem;
    font: inherit;
    font-size: 0.74rem;
    color: ${t.ink};
    background: ${t.page};
    border: 1px solid ${t.rule};
  }
  .search::placeholder { color: ${t.faint}; }
  .search:focus { outline: 2px solid ${t.focus}; outline-offset: -1px; border-color: ${t.ruleStrong}; }
  .clear-btn {
    all: unset;
    position: absolute;
    right: 0.26rem;
    width: 1.1rem;
    height: 1.1rem;
    display: grid;
    place-items: center;
    cursor: pointer;
    font-size: 0.82rem;
    color: ${t.muted};
  }
  .clear-btn:hover { color: ${t.ink}; }

  .area-dd {
    position: relative;
  }
  .area-trigger {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 0.42rem;
    padding: 0.22rem 0.56rem;
    font-size: 0.74rem;
    font-weight: 600;
    color: ${t.ink};
    background: ${t.page};
    border: 1px solid ${t.rule};
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    transition: border-color 120ms, background 120ms;
  }
  .area-trigger:hover { border-color: ${t.ruleStrong}; background: ${t.tile}; }
  .area-trigger[aria-expanded="true"],
  .area-trigger.active {
    border-color: ${t.good};
  }
  .area-trigger:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -1px; }
  .dd-pip {
    width: 5px;
    height: 5px;
    transform: rotate(45deg);
    background: ${t.ruleStrong};
    flex-shrink: 0;
  }
  .area-trigger.active .dd-pip,
  .area-trigger[aria-expanded="true"] .dd-pip {
    background: ${t.good};
    box-shadow: 0 0 6px ${t.good};
  }
  .dd-cnt {
    color: ${t.muted};
    font-weight: 400;
    font-size: 0.69rem;
  }
  .dd-caret {
    width: 0.62rem;
    height: 0.62rem;
    color: ${t.muted};
    transition: transform 140ms;
  }
  .area-trigger[aria-expanded="true"] .dd-caret {
    transform: rotate(180deg);
    color: ${t.good};
  }

  /* Custom Chamfered ALTIMIT 2-Column Area Menu */
  .area-menu-wrap {
    position: absolute;
    top: calc(100% + 5px);
    right: 0;
    z-index: 30;
    width: 21.5rem;
    padding: 1px;
    background: ${t.good};
    clip-path: polygon(10px 0, 100% 0, 100% calc(100% - 10px), calc(100% - 10px) 100%, 0 100%, 0 10px);
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.62);
  }
  .area-menu {
    background: ${t.column};
    clip-path: polygon(9.5px 0, 100% 0, 100% calc(100% - 9.5px), calc(100% - 9.5px) 100%, 0 100%, 0 9.5px);
    overflow: hidden;
  }
  .area-menu-head {
    padding: 0.42rem 0.72rem;
    background: ${t.page};
    border-bottom: 1px solid ${t.rule};
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.7rem;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: ${t.good};
  }
  .area-menu-head span:last-child { color: ${t.muted}; font-family: ${t.font}; font-weight: 600; font-size: 0.66rem; }
  .area-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .area-opt {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.4rem;
    padding: 0.36rem 0.68rem;
    border-right: 1px solid ${t.rule};
    border-bottom: 1px solid ${t.rule};
    font-size: 0.74rem;
    color: ${t.text};
    font-variant-numeric: tabular-nums;
    transition: background 110ms, color 110ms;
  }
  .area-opt:not(.span-all):nth-child(odd) { border-right: 0; }
  .area-opt.span-all {
    grid-column: 1 / -1;
    border-right: 0;
    background: ${t.page};
    font-weight: 600;
  }
  .area-opt:hover { background: ${t.tile}; color: ${t.ink}; }
  .area-opt[aria-selected="true"] {
    background: ${t.hover};
    color: ${t.ink};
    font-weight: 600;
  }
  .area-opt:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }
  .opt-left {
    display: inline-flex;
    align-items: center;
    gap: 0.36rem;
    min-width: 0;
  }
  .opt-pip {
    width: 5px;
    height: 5px;
    transform: rotate(45deg);
    background: ${t.ruleStrong};
    flex-shrink: 0;
  }
  .area-opt[aria-selected="true"] .opt-pip {
    background: ${t.good};
    box-shadow: 0 0 6px ${t.good};
  }
  .opt-cnt {
    font-size: 0.68rem;
    color: ${t.muted};
  }
  .area-opt[aria-selected="true"] .opt-cnt { color: ${t.good}; }

  .seg {
    display: inline-flex;
    border: 1px solid ${t.rule};
    background: ${t.page};
  }
  .seg button {
    all: unset;
    cursor: pointer;
    padding: 0.2rem 0.5rem;
    font-size: 0.71rem;
    font-weight: 600;
    color: ${t.muted};
    border-right: 1px solid ${t.rule};
    transition: background 120ms, color 120ms;
  }
  .seg button:last-child { border-right: 0; }
  .seg button:hover { color: ${t.ink}; background: ${t.tile}; }
  .seg button[aria-pressed="true"] {
    background: ${t.good};
    color: #061710;
  }
  .seg button:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }

  .reset-link {
    all: unset;
    cursor: pointer;
    font-size: 0.72rem;
    font-weight: 600;
    color: ${t.out};
  }
  .reset-link:hover { text-decoration: underline; }

  .atom-link {
    padding: 0.16rem 0.42rem;
    font-size: 0.64rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: ${t.glass};
    background: ${t.page};
    border: 1px solid ${t.rule};
    text-decoration: none;
  }
  .atom-link:hover { border-color: ${t.glass}; color: ${t.ink}; }

  /* ── Full-Height Two-Column Editorial Split ── */
  .body {
    display: grid;
    grid-template-columns: 18rem minmax(0, 1fr);
    min-height: 0;
  }

  /* Left Headlines Stream */
  .feed-col {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: ${t.column};
    border-right: 1px solid ${t.rule};
  }
  .headlines {
    flex: 1;
    min-height: 0;
    list-style: none;
    margin: 0;
    padding: 0;
    overflow: auto;
    scrollbar-width: thin;
    scrollbar-color: ${t.ruleStrong} transparent;
  }
  .headlines li {
    position: relative;
    padding: 0.52rem 0.85rem 0.56rem;
    border-bottom: 1px solid ${t.rule};
    cursor: pointer;
    display: grid;
    gap: 0.15rem;
    transition: background 120ms;
  }
  .headlines li:hover { background: ${t.tile}; }
  .headlines li[aria-selected="true"] { background: ${t.hover}; }
  .headlines li[aria-selected="true"]::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: ${t.good};
  }
  .headlines li:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }
  .headlines li.empty { cursor: default; color: ${t.muted}; font-size: 0.8rem; padding: 1.1rem 0.9rem; }

  .hl-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.4rem;
    font-size: 0.68rem;
    font-variant-numeric: tabular-nums;
  }
  .hl-left { display: inline-flex; align-items: center; gap: 0.3rem; }
  .hl-pip {
    width: 5px;
    height: 5px;
    transform: rotate(45deg);
    background: ${t.ruleStrong};
  }
  .headlines li[aria-selected="true"] .hl-pip {
    background: ${t.good};
    box-shadow: 0 0 6px ${t.good};
  }
  .hl-num { color: ${t.good}; font-weight: 600; }
  .hl-flag {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.56rem;
    letter-spacing: 0.06em;
    padding: 0.01rem 0.24rem;
    border: 1px solid ${t.rule};
    background: ${t.page};
  }
  .hl-flag.res { color: ${t.good}; }
  .hl-flag.sup { color: ${t.out}; }
  .hl-date { color: ${t.faint}; }
  .hl-title {
    font-size: 0.81rem;
    color: ${t.ink};
    line-height: 1.28;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .more-btn {
    all: unset;
    box-sizing: border-box;
    width: 100%;
    cursor: pointer;
    text-align: center;
    padding: 0.55rem 0.8rem;
    font-size: 0.74rem;
    font-weight: 600;
    color: ${t.glass};
    background: ${t.page};
    border-bottom: 1px solid ${t.rule};
  }
  .more-btn:hover { background: ${t.hover}; color: ${t.ink}; }

  /* ── Right Full-Article Reader ── */
  .reader-col {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
    background: ${t.page};
  }
  .reader-bar {
    padding: 0.45rem 1.25rem;
    border-bottom: 1px solid ${t.rule};
    background: ${t.column};
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }
  .dispatch-id {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.45rem;
    font-size: 0.72rem;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
  }
  .back-btn {
    all: unset;
    cursor: pointer;
    padding: 0.12rem 0.42rem;
    font-size: 0.7rem;
    font-weight: 600;
    color: ${t.out};
    background: ${t.page};
    border: 1px solid ${t.out};
  }
  .back-btn:hover { background: ${t.out}; color: #0b1320; }
  .dispatch-code {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.82rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: ${t.good};
  }
  .dispatch-dot { color: ${t.faint}; }
  .ext-cairns {
    font-size: 0.72rem;
    color: ${t.glass};
    text-decoration: none;
  }
  .ext-cairns:hover { text-decoration: underline; }

  .stepper {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    flex-shrink: 0;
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
    padding: 0.14rem 0.48rem;
    font-size: 0.72rem;
    font-weight: 600;
    color: ${t.ink};
    border-right: 1px solid ${t.rule};
  }
  .step-group button:last-child { border-right: 0; }
  .step-group button:hover:not(:disabled) { background: ${t.hover}; color: ${t.good}; }
  .step-group button:disabled { opacity: 0.35; cursor: default; }
  .step-group button:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }

  /* Full Editorial Article Sheet */
  .article {
    overflow: auto;
    padding: 1rem 1.45rem 1.35rem;
    display: flex;
    flex-direction: column;
    gap: 0.78rem;
    scrollbar-width: thin;
    scrollbar-color: ${t.ruleStrong} transparent;
  }
  .art-head {
    padding-bottom: 0.68rem;
    border-bottom: 1px solid ${t.rule};
    display: grid;
    gap: 0.48rem;
  }
  .article h2 {
    margin: 0;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1.46rem;
    line-height: 1.08;
    color: ${t.ink};
    max-width: 40ch;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 0.28rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .tags button {
    all: unset;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 0.28rem;
    font-size: 0.7rem;
    padding: 0.08rem 0.44rem;
    background: ${t.column};
    border: 1px solid ${t.rule};
    color: ${t.text};
  }
  .tags button::before {
    content: "";
    width: 4px;
    height: 4px;
    transform: rotate(45deg);
    background: ${t.good};
  }
  .tags button:hover { border-color: ${t.good}; color: ${t.ink}; }

  /* In-app clickable cairns cross-references */
  .relations {
    display: flex;
    flex-wrap: wrap;
    gap: 0.34rem;
  }
  .rel-chip {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.16rem 0.5rem;
    font-size: 0.72rem;
    font-weight: 600;
    background: ${t.column};
    border: 1px solid ${t.rule};
    color: ${t.text};
    font-variant-numeric: tabular-nums;
  }
  .rel-chip.warn { border-color: ${t.out}; color: ${t.out}; }
  .rel-chip.res { border-color: ${t.good}; color: ${t.good}; }
  .rel-chip.sup { border-color: ${t.glass}; color: ${t.glass}; }
  .rel-btn {
    all: unset;
    cursor: pointer;
    color: inherit;
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .rel-btn:hover { opacity: 0.85; }

  /* Full Rendered Markdown Typography */
  .md {
    max-width: 66ch;
    font-size: 0.87rem;
    line-height: 1.58;
    color: ${t.text};
  }
  .md p { margin: 0 0 0.68rem; }
  .md p:last-child { margin-bottom: 0; }
  .md strong { color: ${t.ink}; font-weight: 600; }
  .md a { color: ${t.glass}; text-underline-offset: 2px; }
  .md code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 0.82em;
    padding: 0.06em 0.32em;
    background: ${t.column};
    border: 1px solid ${t.rule};
    color: ${t.ink};
  }
  .md pre {
    margin: 0.65rem 0 0.78rem;
    padding: 0.65rem 0.8rem;
    background: ${t.column};
    border: 1px solid ${t.rule};
    overflow-x: auto;
    scrollbar-width: thin;
  }
  .md pre code {
    padding: 0;
    border: 0;
    background: transparent;
    font-size: 0.78rem;
    line-height: 1.48;
  }
  .md h4 {
    margin: 1rem 0 0.42rem;
    padding-bottom: 0.24rem;
    border-bottom: 1px solid ${t.rule};
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.96rem;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: ${t.ink};
  }
  .md h4:first-child { margin-top: 0; }
  .md ul {
    margin: 0 0 0.72rem;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 0.36rem;
  }
  .md ul li {
    position: relative;
    padding-left: 0.95rem;
  }
  .md ul li::before {
    content: "";
    position: absolute;
    left: 0.12rem;
    top: 0.58em;
    width: 5px;
    height: 5px;
    transform: rotate(45deg);
    background: ${t.good};
  }
  .md ol {
    margin: 0 0 0.72rem;
    padding-left: 1.25rem;
    display: grid;
    gap: 0.34rem;
  }
  .md blockquote {
    margin: 0.6rem 0 0.72rem;
    padding: 0.45rem 0.75rem;
    background: ${t.column};
    border-left: 2px solid ${t.good};
    color: ${t.muted};
  }
  .md hr { border: 0; border-top: 1px solid ${t.rule}; margin: 0.85rem 0; }
  .md .tbl-wrap {
    margin: 0.65rem 0 0.78rem;
    overflow-x: auto;
    border: 1px solid ${t.rule};
    background: ${t.column};
  }
  .md table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.78rem;
    line-height: 1.4;
    font-variant-numeric: tabular-nums;
  }
  .md th, .md td {
    text-align: left;
    padding: 0.36rem 0.58rem;
    border-bottom: 1px solid ${t.rule};
    border-right: 1px solid ${t.rule};
  }
  .md th:last-child, .md td:last-child { border-right: 0; }
  .md tbody tr:last-child td { border-bottom: 0; }
  .md th {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.72rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: ${t.ink};
    background: ${t.page};
  }
  .md .wl-ref {
    all: unset;
    display: inline;
    cursor: pointer;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 0.84em;
    font-weight: 600;
    padding: 0.02em 0.3em;
    background: ${t.column};
    border: 1px solid ${t.rule};
    color: ${t.good};
    text-decoration: none;
  }
  .md .wl-ref:hover { border-color: ${t.good}; background: ${t.hover}; }

  /* Footer Metadata Boxes */
  .meta-grid {
    display: grid;
    gap: 0.55rem;
    max-width: 66ch;
    padding-top: 0.25rem;
  }
  .meta-box {
    padding: 0.5rem 0.7rem;
    background: ${t.column};
    border: 1px solid ${t.rule};
  }
  .meta-box.unknown { border-top: 2px solid ${t.out}; }
  .meta-head {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.7rem;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: ${t.muted};
    margin-bottom: 0.3rem;
  }
  .meta-box.unknown .meta-head { color: ${t.out}; }
  .unknown-text { margin: 0; font-size: 0.8rem; line-height: 1.46; color: ${t.text}; }
  .file-list { display: flex; flex-wrap: wrap; gap: 0.26rem; }
  .file-list code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 0.71rem;
    padding: 0.06rem 0.38rem;
    background: ${t.page};
    border: 1px solid ${t.rule};
    color: ${t.text};
  }

  .art-foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    max-width: 66ch;
    padding-top: 0.65rem;
    border-top: 1px solid ${t.rule};
    font-size: 0.76rem;
    color: ${t.muted};
  }
  .art-foot a { color: ${t.glass}; text-decoration: none; font-weight: 600; }
  .art-foot a:hover { text-decoration: underline; }

  @container (max-width: 720px) {
    .ribbon { padding: 0.45rem 0.8rem; }
    .search { width: 100%; }
    .body { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(10rem, 36%) minmax(0, 1fr); }
    .feed-col { border-right: 0; border-bottom: 1px solid ${t.rule}; }
    .reader-bar { padding: 0.42rem 0.85rem; }
    .article { padding: 0.85rem 0.95rem 1.2rem; }
  }
`;

@route("/news")
@component("pa-news")
@styles(newsStyles)
export class News extends LoomElement {
  @inject(Cairns) accessor cairns!: Cairns;
  @reactive accessor filter = "";
  @reactive accessor mode: ModeFilter = "all";
  @reactive accessor query = "";
  @reactive accessor selectedNum = 0;
  @reactive accessor limit = PAGE_SIZE;
  @reactive accessor history: number[] = [];
  @reactive accessor areaMenuOpen = false;

  @on(window, "pointerdown")
  onOutsidePointer(e: PointerEvent) {
    if (!this.areaMenuOpen) return;
    const dd = this.shadow.querySelector(".area-dd");
    if (dd && e.composedPath().includes(dd)) return;
    this.areaMenuOpen = false;
  }

  @on(window, "keydown")
  onMenuKey(e: KeyboardEvent) {
    if (e.key === "Escape" && this.areaMenuOpen) {
      e.stopPropagation();
      this.areaMenuOpen = false;
    }
  }

  @watch(Cairns, "data")
  onCairns() {
    this.markSeenLatest();
  }

  @watch(Cairns, "bodiesVersion")
  onBodies() {}

  @watch(Cairns, "loading")
  onLoading() {}

  @mount
  boot() {
    this.markSeenLatest();
    this.cairns.ensureLoaded();
  }

  private markSeenLatest() {
    const latestNum = this.cairns.data.peek().latest[0]?.number ?? 0;
    if (latestNum > seenNews.peek()) seenNews.set(latestNum);
  }

  private scrollArticleTop() {
    queueMicrotask(() => {
      this.shadow.querySelector<HTMLElement>(".article")?.scrollTo(0, 0);
    });
  }

  private selectEntry(num: number, pushHistory = false) {
    if (pushHistory && this.selectedNum && this.selectedNum !== num) {
      this.history = [...this.history.slice(-12), this.selectedNum];
    }
    this.selectedNum = num;
    playTone("move");
    this.scrollArticleTop();
  }

  private jumpToEntry(num: number) {
    const snap = this.cairns.data.peek();
    const exists = snap.latest.some((e) => e.number === num);
    if (!exists) {
      window.open(`${DOCS}${num}/`, "_blank", "noopener");
      return;
    }
    // Clear active filters if the target entry is hidden by them so it appears in the stream.
    this.filter = "";
    this.mode = "all";
    this.query = "";
    const idx = snap.latest.findIndex((e) => e.number === num);
    if (idx >= this.limit) this.limit = idx + 20;
    this.selectEntry(num, true);
  }

  private goBack() {
    if (!this.history.length) return;
    const prev = this.history[this.history.length - 1];
    this.history = this.history.slice(0, -1);
    this.selectEntry(prev, false);
  }

  private clearFilters() {
    this.filter = "";
    this.mode = "all";
    this.query = "";
    this.limit = PAGE_SIZE;
    playTone("move");
  }

  private onItemKey(e: KeyboardEvent, items: { number: number }[], index: number) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      this.selectEntry(items[index].number);
      return;
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const next = (index + step + items.length) % items.length;
    this.selectEntry(items[next].number);
    this.shadow.querySelectorAll<HTMLLIElement>('.headlines li[role="option"]')[next]?.focus();
  }

  update() {
    const snap = this.cairns.data.value;
    void this.cairns.bodiesVersion.value;

    const q = this.query.trim().toLowerCase();
    const items = snap.latest.filter((w) => {
      if (this.filter && !w.areas.includes(this.filter)) return false;
      if (this.mode === "resolved" && !w.resolves.length) return false;
      if (this.mode === "updated" && !w.supersedes.length && !w.supersededBy.length) return false;
      if (!q) return true;
      return (
        String(w.number).includes(q) ||
        w.title.toLowerCase().includes(q) ||
        w.areas.some((a) => a.toLowerCase().includes(q)) ||
        w.files.some((f) => f.toLowerCase().includes(q))
      );
    });

    const filtered = Boolean(this.filter || this.mode !== "all" || q);
    const chosen =
      (this.selectedNum ? items.find((w) => w.number === this.selectedNum) : undefined) ??
      items[0] ??
      snap.latest[0];
    const idx = items.findIndex((w) => w.number === chosen.number);
    const visibleItems = items.slice(0, this.limit);
    const dur = formatDuration(chosen.took);
    const bodyMd = this.cairns.bodyOf(chosen.number);
    const hasRelations =
      chosen.supersededBy.length > 0 ||
      chosen.supersedes.length > 0 ||
      chosen.resolves.length > 0 ||
      chosen.mentionsCount > 0;

    return (
      <div class="portal">
        <div class="ribbon">
          <div class="rib-left">
            <span class="mast-name">Web News</span>
            {snap.source === "live" ? (
              <span class="live-pip" title="Full archive hydrated live from cairns log.json">Live</span>
            ) : null}
            <span class="mast-stat">
              <strong>{fmt.format(snap.count)}</strong> entries · <strong>{fmt.format(Math.round(snap.minutes / 60))}h</strong>
            </span>
          </div>

          <div class="rib-controls">
            <div class="search-wrap">
              <svg class="search-ico" viewBox="0 0 16 16" aria-hidden="true">
                <circle cx={7} cy={7} r={4.5} fill="none" stroke="currentColor" stroke-width="1.5" />
                <line x1={10.4} y1={10.4} x2={14} y2={14} stroke="currentColor" stroke-width="1.6" stroke-linecap="square" />
              </svg>
              <input
                class="search"
                type="text"
                placeholder={`Search ${fmt.format(snap.latest.length)} entries, #num, files...`}
                aria-label="Filter worklog entries"
                value={this.query}
                onInput={(ev: Event) => {
                  this.query = (ev.target as HTMLInputElement).value;
                  this.limit = PAGE_SIZE;
                }}
              />
              {this.query ? (
                <button
                  class="clear-btn"
                  aria-label="Clear search"
                  onClick={() => {
                    this.query = "";
                    this.limit = PAGE_SIZE;
                  }}
                >
                  ×
                </button>
              ) : null}
            </div>

            <div class="area-dd">
              <button
                class={this.filter ? "area-trigger active" : "area-trigger"}
                type="button"
                aria-haspopup="listbox"
                aria-expanded={String(this.areaMenuOpen)}
                aria-label="Filter worklog by area"
                onClick={() => {
                  this.areaMenuOpen = !this.areaMenuOpen;
                  playTone("move");
                }}
              >
                <span class="dd-pip" aria-hidden="true" />
                <span>{this.filter || "All areas"}</span>
                <span class="dd-cnt">
                  {this.filter
                    ? fmt.format(snap.areas.find((a) => a.name === this.filter)?.count ?? items.length)
                    : fmt.format(snap.count)}
                </span>
                <svg class="dd-caret" viewBox="0 0 12 12" aria-hidden="true">
                  <polyline points="2.5,4.2 6,7.8 9.5,4.2" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square" />
                </svg>
              </button>

              {this.areaMenuOpen ? (
                <div class="area-menu-wrap" role="listbox" aria-label="Worklog areas">
                  <div class="area-menu">
                    <div class="area-menu-head">
                      <span>Cairns Areas</span>
                      <span>{snap.areas.length} categories</span>
                    </div>
                    <div class="area-grid">
                      <button
                        class="area-opt span-all"
                        role="option"
                        aria-selected={String(this.filter === "")}
                        onClick={() => {
                          this.filter = "";
                          this.limit = PAGE_SIZE;
                          this.areaMenuOpen = false;
                          playTone("move");
                        }}
                      >
                        <span class="opt-left">
                          <span class="opt-pip" aria-hidden="true" />
                          <span>All areas</span>
                        </span>
                        <span class="opt-cnt">{fmt.format(snap.count)}</span>
                      </button>
                      {snap.areas.map((a) => (
                        <button
                          class="area-opt"
                          role="option"
                          aria-selected={String(this.filter === a.name)}
                          title={a.about || a.name}
                          onClick={() => {
                            this.filter = this.filter === a.name ? "" : a.name;
                            this.limit = PAGE_SIZE;
                            this.areaMenuOpen = false;
                            playTone("move");
                          }}
                        >
                          <span class="opt-left">
                            <span class="opt-pip" aria-hidden="true" />
                            <span>{a.name}</span>
                          </span>
                          <span class="opt-cnt">{a.count}</span>
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              ) : null}
            </div>

            <div class="seg" role="group" aria-label="Filter by entry relation">
              {(
                [
                  ["all", "All"],
                  ["resolved", "Resolved"],
                  ["updated", "Superseded"],
                ] as const
              ).map(([id, label]) => (
                <button
                  aria-pressed={String(this.mode === id)}
                  onClick={() => {
                    this.mode = id;
                    this.limit = PAGE_SIZE;
                    playTone("move");
                  }}
                >
                  {label}
                </button>
              ))}
            </div>

            {filtered ? (
              <button class="reset-link" onClick={() => this.clearFilters()}>
                Reset ({items.length})
              </button>
            ) : null}

            <a class="atom-link" href={CAIRNS_FEED} target="_blank" rel="noopener" title="Subscribe via Atom feed">
              Atom ↗
            </a>
          </div>
        </div>

        <div class="body">
          <aside class="feed-col" aria-label="Worklog headlines">
            <ul class="headlines" role="listbox" aria-label="Worklog headlines">
              {visibleItems.length ? (
                visibleItems.map((w, i) => (
                  <li
                    loom-key={String(w.number)}
                    role="option"
                    aria-selected={String(w.number === chosen.number)}
                    tabIndex={w.number === chosen.number ? 0 : -1}
                    onClick={() => this.selectEntry(w.number)}
                    onKeyDown={(ev: KeyboardEvent) => this.onItemKey(ev, visibleItems, i)}
                  >
                    <div class="hl-meta">
                      <span class="hl-left">
                        <span class="hl-pip" aria-hidden="true" />
                        <span class="hl-num">#{w.number}</span>
                        {w.resolves.length ? <span class="hl-flag res">RES</span> : null}
                        {w.supersedes.length ? <span class="hl-flag sup">SUP</span> : null}
                      </span>
                      <span class="hl-date">{w.date}</span>
                    </div>
                    <span class="hl-title">{w.title}</span>
                  </li>
                ))
              ) : (
                <li class="empty">No entries match that filter.</li>
              )}
              {items.length > visibleItems.length ? (
                <button
                  class="more-btn"
                  onClick={() => {
                    this.limit += PAGE_SIZE;
                    playTone("move");
                  }}
                >
                  Load more ({fmt.format(items.length - visibleItems.length)} remaining)
                </button>
              ) : null}
            </ul>
          </aside>

          <section class="reader-col" aria-label="Selected worklog entry">
            <div class="reader-bar">
              <div class="dispatch-id">
                {this.history.length ? (
                  <button class="back-btn" onClick={() => this.goBack()}>
                    ← Back
                  </button>
                ) : null}
                <span class="dispatch-code">Entry #{chosen.number}</span>
                <span class="dispatch-dot">·</span>
                <span>{chosen.date}</span>
                {dur ? (
                  <>
                    <span class="dispatch-dot">·</span>
                    <span>{dur}</span>
                  </>
                ) : null}
                <span class="dispatch-dot">·</span>
                <a class="ext-cairns" href={chosen.url} target="_blank" rel="noopener">
                  Cairns ↗
                </a>
              </div>

              <div class="stepper">
                {idx >= 0 ? (
                  <span class="step-pos">
                    {idx + 1} / {fmt.format(items.length)}
                  </span>
                ) : null}
                <div class="step-group">
                  <button
                    disabled={idx <= 0}
                    aria-label="Newer entry"
                    onClick={() => {
                      if (idx > 0) this.selectEntry(items[idx - 1].number);
                    }}
                  >
                    ← Newer
                  </button>
                  <button
                    disabled={idx < 0 || idx >= items.length - 1}
                    aria-label="Older entry"
                    onClick={() => {
                      if (idx >= 0 && idx < items.length - 1) {
                        if (idx + 1 >= this.limit) this.limit += PAGE_SIZE;
                        this.selectEntry(items[idx + 1].number);
                      }
                    }}
                  >
                    Older →
                  </button>
                </div>
              </div>
            </div>

            <article class="article">
              <header class="art-head">
                <h2>{chosen.title}</h2>
                <ul class="tags">
                  {chosen.areas.map((a) => (
                    <li>
                      <button
                        title={`Filter News by ${a}`}
                        onClick={() => {
                          this.filter = this.filter === a ? "" : a;
                          this.limit = PAGE_SIZE;
                          playTone("move");
                        }}
                      >
                        {a}
                      </button>
                    </li>
                  ))}
                </ul>
              </header>

              {hasRelations ? (
                <div class="relations" aria-label="Cairns cross-references">
                  {chosen.supersededBy.length ? (
                    <span class="rel-chip warn">
                      Superseded by{" "}
                      {chosen.supersededBy.map((n, i) => (
                        <>
                          {i > 0 ? ", " : ""}
                          <button class="rel-btn" onClick={() => this.jumpToEntry(n)}>
                            #{n}
                          </button>
                        </>
                      ))}
                    </span>
                  ) : null}
                  {chosen.supersedes.length ? (
                    <span class="rel-chip sup">
                      Supersedes{" "}
                      {chosen.supersedes.map((n, i) => (
                        <>
                          {i > 0 ? ", " : ""}
                          <button class="rel-btn" onClick={() => this.jumpToEntry(n)}>
                            #{n}
                          </button>
                        </>
                      ))}
                    </span>
                  ) : null}
                  {chosen.resolves.length ? (
                    <span class="rel-chip res">
                      Resolves{" "}
                      {chosen.resolves.slice(0, 6).map((n, i) => (
                        <>
                          {i > 0 ? ", " : ""}
                          <button class="rel-btn" onClick={() => this.jumpToEntry(n)}>
                            #{n}
                          </button>
                        </>
                      ))}
                      {chosen.resolves.length > 6 ? ` +${chosen.resolves.length - 6}` : ""}
                    </span>
                  ) : null}
                  {chosen.mentionsCount > 0 ? (
                    <span class="rel-chip">
                      Cited in {chosen.mentionsCount} repo {chosen.mentionsCount === 1 ? "file" : "files"}
                    </span>
                  ) : null}
                </div>
              ) : null}

              {bodyMd ? (
                markdown(bodyMd, {
                  docsBase: DOCS,
                  stripBoilerplate: true,
                  onEntry: (n) => this.jumpToEntry(n),
                })
              ) : (
                <div class="md">
                  <p>{chosen.summary}</p>
                </div>
              )}

              {chosen.files.length || chosen.stillUnknown ? (
                <div class="meta-grid">
                  {chosen.files.length ? (
                    <div class="meta-box">
                      <div class="meta-head">Files touched</div>
                      <div class="file-list">
                        {chosen.files.map((f) => <code>{f}</code>)}
                      </div>
                    </div>
                  ) : null}

                  {chosen.stillUnknown ? (
                    <div class="meta-box unknown">
                      <div class="meta-head">Still unknown</div>
                      <p class="unknown-text">{chosen.stillUnknown}</p>
                    </div>
                  ) : null}
                </div>
              ) : null}

              <footer class="art-foot">
                <span>
                  Entry #{chosen.number} of {fmt.format(snap.count)}
                </span>
                <a href={chosen.url} target="_blank" rel="noopener">
                  Open entry #{chosen.number} on cairns site ↗
                </a>
              </footer>
            </article>
          </section>
        </div>
      </div>
    );
  }
}
