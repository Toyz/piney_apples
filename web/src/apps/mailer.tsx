import { LoomElement, component, styles, css, reactive, inject, watch, mount } from "@toyz/loom";
import { route } from "@toyz/loom/router";
import { t } from "../tokens";
import { REPO, VOLUMES, readMail as read } from "../data";
import { Releases, day, type Asset, type Release } from "../releases";
import { markdown } from "../md";
import { playTone } from "../sound";
import "./get";

/**
 * 02. Mailer (`/mailer`): ALTIMIT OS Mailer.
 * - Left column: compact inbox masthead, folder filter (`All | Guides | Releases`),
 *   instant search, and structured dispatch list with color-coded tags & unread diamond pips.
 * - Right column: dispatch toolbar (`← Prev / Next →`, unread toggle), chamfered sender
 *   emblem + telemetry header, structured guide pages, and GitHub release emails with live
 *   downloadable `Attachments` chips.
 */

type Folder = "all" | "guides" | "releases";

interface Mail {
  id: string;
  folder: "guides" | "releases";
  from: string;
  tag: string;
  channel: string;
  subject: string;
  date: string;
  accent: string;
  attachments?: Asset[];
  action?: { label: string; href: string };
  body: () => Node;
}

const START_STEPS = [
  {
    num: "01",
    title: "Download and run it",
    text: "Unzip anywhere writable on Windows, or mark the AppImage executable on Linux. Nothing installs.",
  },
  {
    num: "02",
    title: "Add your disc images",
    text: "Drop the North American .iso files onto the window, or scan a folder. Each disc is verified by its own data.",
  },
  {
    num: "03",
    title: "Let it build",
    text: "One shared copy of the game for all four parts (~2 GB each, a few minutes per disc). Afterwards the ISOs can move or go.",
  },
  {
    num: "04",
    title: "Press Play",
    text: "With two or more parts built, the four-part selector carried on Outbreak's disc opens automatically.",
  },
];

const DECK_STEPS = [
  {
    num: "01",
    title: "Desktop Mode setup",
    text: "Download the AppImage into a folder of its own, mark it executable, run it once, and add your discs.",
  },
  {
    num: "02",
    title: "Add to Steam",
    text: "Add the AppImage as a Non-Steam Game so both launcher and game run fullscreen in Game Mode on Deck controls.",
  },
  {
    num: "03",
    title: "Automatic disc scan",
    text: "Find discs searches beside the AppImage, in Downloads and Games, and across SD/USB storage without needing a file picker.",
  },
];

const STANDING: Mail[] = [
  {
    id: "welcome",
    folder: "guides",
    from: "piney apples",
    tag: "SYS",
    channel: "SYSTEM BRIEFING",
    accent: "#3cc8dc",
    subject: "Welcome: what this is",
    date: "Pinned",
    body: () => (
      <div class="welcome-body">
        <p class="brief-lead">
          <strong>piney apples</strong> is a cleanroom Rust engine rebuild of <strong>.hack//IMOQ</strong> —
          Infection, Mutation, Outbreak and Quarantine — built locally from your own PlayStation 2 discs.
        </p>
        <div class="pillars" aria-label="Core architecture principles">
          <div class="pillar">
            <span class="pillar-k">01 // ENGINE</span>
            <strong>Not an emulator</strong>
            <span>Every subsystem — game loop, battle AI, fields, desktop, audio &amp; MPEG-2 — rewritten natively in Rust.</span>
          </div>
          <div class="pillar">
            <span class="pillar-k">02 // PARITY</span>
            <strong>EE-verified</strong>
            <span>85 parity harnesses run the original PS2 code in an EE interpreter beside the port until outputs match.</span>
          </div>
          <div class="pillar">
            <span class="pillar-k">03 // CLEANROOM</span>
            <strong>Zero disc data</strong>
            <span>Nothing from the PlayStation 2 games ships in the download — your build is generated locally from your ISOs.</span>
          </div>
        </div>
        <pa-get compact={true}></pa-get>
      </div>
    ),
  },
  {
    id: "start",
    folder: "guides",
    from: "piney apples",
    tag: "DOC",
    channel: "SETUP GUIDE",
    accent: "#3fb97a",
    subject: "Getting started in four steps",
    date: "Guide",
    body: () => (
      <div class="guide-body">
        <ol class="step-grid">
          {START_STEPS.map((s) => (
            <li>
              <span class="step-num">{s.num}</span>
              <div class="step-body">
                <strong>{s.title}</strong>
                <p>{s.text}</p>
              </div>
            </li>
          ))}
        </ol>
        <div class="req-bar">
          <span><strong>OS</strong> 64-bit Windows 10/11 or Linux</span>
          <span><strong>GPU</strong> Vulkan or DirectX 12</span>
          <span><strong>Input</strong> Gamepad, keyboard, mouse &amp; touch</span>
        </div>
      </div>
    ),
  },
  {
    id: "deck",
    folder: "guides",
    from: "piney apples",
    tag: "DECK",
    channel: "HANDHELD GUIDE",
    accent: "#a88af5",
    subject: "On the Steam Deck",
    date: "Guide",
    action: { label: "Read Steam Deck README guide →", href: `${REPO}#steam-deck` },
    body: () => (
      <div class="guide-body">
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
        <div class="flags-block">
          <div class="block-head">Direct boot Steam launch options</div>
          <div class="flags-bar">
            {VOLUMES.map((v) => (
              <div class="flag-cell" style={`--vc: ${v.color}`}>
                <span class="flag-cmd">--start {v.number}</span>
                <span class="flag-vol">{v.name}</span>
              </div>
            ))}
          </div>
        </div>
      </div>
    ),
  },
];

function shortAssetLabel(name: string): string {
  if (name.endsWith("windows-x86_64.zip")) return "Windows (.zip)";
  if (name.endsWith(".AppImage")) return "Linux / Deck (.AppImage)";
  if (name.endsWith(".tar.gz")) return "Linux (.tar.gz)";
  return name;
}

function formatSize(bytes: number): string {
  if (!bytes) return "";
  if (bytes >= 1e6) return `${Math.round(bytes / 1e6)} MB`;
  return `${Math.max(1, Math.round(bytes / 1e3))} KB`;
}

function releaseMail(r: Release): Mail {
  const cleanAssets = (r.assets ?? []).filter((a) => !a.name.endsWith(".sha256") && !a.name.endsWith(".sig"));
  return {
    id: r.tag_name,
    folder: "releases",
    from: "Releases",
    tag: "REL",
    channel: `RELEASE // ${r.tag_name}`,
    accent: "#e8a848",
    subject: `${r.name || r.tag_name} is out`,
    date: day(r.published_at),
    attachments: cleanAssets,
    action: { label: `View ${r.tag_name} on GitHub →`, href: r.html_url },
    body: () => markdown(r.body ?? ""),
  };
}

function senderBadge(tag: string, accent: string) {
  return (
    <div class="avatar" style={`--ac: ${accent}`} aria-hidden="true">
      <svg viewBox="0 0 48 48">
        <polygon points="8,4 40,4 44,8 44,40 40,44 8,44 4,40 4,8" fill="none" stroke="currentColor" stroke-width="1.5" stroke-opacity="0.68" />
        <path d="M24 10 L38 24 L24 38 L10 24 Z" fill="currentColor" fill-opacity="0.16" stroke="currentColor" stroke-width="1.5" />
      </svg>
      <span>{tag}</span>
    </div>
  );
}

const mailerStyles = css`
  :host { display: block; height: 100%; font-family: ${t.font}; color: ${t.ink}; }
  a { color: ${t.glass}; text-underline-offset: 0.2em; }
  code { font: inherit; font-size: 0.88em; padding: 0.05em 0.34em; background: ${t.tile}; border: 1px solid ${t.rule}; }

  .split {
    display: grid;
    grid-template-columns: 19.5rem minmax(0, 1fr);
    height: 100%;
  }

  /* ── Left Inbox Column ── */
  .pane-left {
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr);
    min-height: 0;
    background: ${t.column};
    border-right: 1px solid ${t.rule};
  }

  .inbox-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 0.56rem 0.9rem;
    border-bottom: 1px solid ${t.rule};
    background: ${t.page};
  }
  .inbox-title-wrap {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .inbox-name {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.92rem;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: ${t.cyan};
  }
  .unread-pill {
    display: inline-flex;
    align-items: center;
    gap: 0.26rem;
    padding: 0.05rem 0.36rem;
    font-size: 0.61rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: ${t.out};
    background: ${t.column};
    border: 1px solid ${t.out};
    font-variant-numeric: tabular-nums;
  }
  .unread-pill::before {
    content: "";
    width: 5px;
    height: 5px;
    transform: rotate(45deg);
    background: ${t.out};
  }
  .inbox-right {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.7rem;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
  }
  .mark-all {
    all: unset;
    cursor: pointer;
    font-size: 0.7rem;
    font-weight: 600;
    color: ${t.glass};
  }
  .mark-all:hover { text-decoration: underline; }
  .mark-all:focus-visible { outline: 2px solid ${t.focus}; outline-offset: 2px; }

  /* Inbox Filter Deck */
  .filter-deck {
    padding: 0.52rem 0.85rem 0.56rem;
    border-bottom: 1px solid ${t.rule};
    display: grid;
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
    width: 0.76rem;
    height: 0.76rem;
    color: ${t.muted};
    pointer-events: none;
  }
  .search {
    box-sizing: border-box;
    width: 100%;
    padding: 0.28rem 1.6rem 0.28rem 1.6rem;
    font: inherit;
    font-size: 0.75rem;
    color: ${t.ink};
    background: ${t.page};
    border: 1px solid ${t.rule};
  }
  .search::placeholder { color: ${t.faint}; }
  .search:focus { outline: 2px solid ${t.focus}; outline-offset: -1px; border-color: ${t.ruleStrong}; }
  .clear-btn {
    all: unset;
    position: absolute;
    right: 0.3rem;
    width: 1.15rem;
    height: 1.15rem;
    display: grid;
    place-items: center;
    cursor: pointer;
    font-size: 0.84rem;
    color: ${t.muted};
  }
  .clear-btn:hover { color: ${t.ink}; }

  .folder-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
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
    padding: 0.16rem 0.5rem;
    font-size: 0.7rem;
    font-weight: 600;
    color: ${t.muted};
    border-right: 1px solid ${t.rule};
    font-variant-numeric: tabular-nums;
    transition: background 120ms, color 120ms;
  }
  .seg button:last-child { border-right: 0; }
  .seg button:hover { color: ${t.ink}; background: ${t.tile}; }
  .seg button[aria-pressed="true"] {
    background: ${t.cyan};
    color: #06141a;
  }
  .seg button:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }

  /* Inbox List */
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow: auto;
    scrollbar-width: thin;
    scrollbar-color: ${t.ruleStrong} transparent;
  }
  .list li {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 0.16rem 0.5rem;
    padding: 0.58rem 0.88rem 0.62rem;
    border-bottom: 1px solid ${t.rule};
    cursor: pointer;
    transition: background 130ms;
  }
  .list li:hover { background: ${t.tile}; }
  .list li:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }
  .list li[aria-selected="true"] { background: ${t.hover}; }
  .list li[aria-selected="true"]::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--mc, ${t.cyan});
  }
  .list li.empty, .list li.wait {
    cursor: default;
    color: ${t.muted};
    font-size: 0.8rem;
    padding: 0.9rem;
  }

  .from-wrap {
    display: inline-flex;
    align-items: center;
    gap: 0.34rem;
    min-width: 0;
  }
  .row-pip {
    width: 5px;
    height: 5px;
    transform: rotate(45deg);
    background: ${t.ruleStrong};
    flex-shrink: 0;
  }
  .list li.unread .row-pip {
    background: ${t.out};
    box-shadow: 0 0 6px ${t.out};
  }
  .list li[aria-selected="true"] .row-pip {
    background: var(--mc, ${t.cyan});
    box-shadow: 0 0 6px var(--mc, ${t.cyan});
  }
  .mail-tag {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.6rem;
    letter-spacing: 0.07em;
    padding: 0.02rem 0.28rem;
    color: var(--mc, ${t.cyan});
    background: ${t.page};
    border: 1px solid ${t.rule};
  }
  .from { font-size: 0.72rem; color: ${t.muted}; }
  .date { font-size: 0.7rem; color: ${t.faint}; font-variant-numeric: tabular-nums; }
  .subject {
    grid-column: 1 / -1;
    font-size: 0.84rem;
    color: ${t.text};
    line-height: 1.32;
    padding-left: 0.68rem;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .list li.unread .subject { font-weight: 600; color: ${t.ink}; }
  .list li[aria-selected="true"] .subject { color: ${t.ink}; }

  /* ── Right Message Reader Column ── */
  .reader-col {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
    background: ${t.page};
  }
  .reader-bar {
    padding: 0.52rem 1.25rem;
    border-bottom: 1px solid ${t.rule};
    background: ${t.column};
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }
  .chan-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.45rem;
    font-size: 0.72rem;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
  }
  .chan-code {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.8rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ac, ${t.cyan});
  }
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
    padding: 0.16rem 0.52rem;
    font-size: 0.72rem;
    font-weight: 600;
    color: ${t.ink};
    border-right: 1px solid ${t.rule};
  }
  .step-group button:last-child { border-right: 0; }
  .step-group button:hover:not(:disabled) { background: ${t.hover}; color: ${t.cyan}; }
  .step-group button:disabled { opacity: 0.35; cursor: default; }
  .step-group button:focus-visible { outline: 2px solid ${t.focus}; outline-offset: -2px; }

  .read {
    overflow: auto;
    padding: 1rem 1.4rem 1.2rem;
    display: flex;
    flex-direction: column;
    gap: 0.85rem;
    scrollbar-width: thin;
    scrollbar-color: ${t.ruleStrong} transparent;
  }
  .read-head {
    display: grid;
    grid-template-columns: 3.1rem minmax(0, 1fr);
    gap: 0.85rem;
    align-items: center;
    padding-bottom: 0.75rem;
    border-bottom: 1px solid ${t.rule};
  }
  .avatar {
    position: relative;
    width: 3.1rem;
    height: 3.1rem;
    display: grid;
    place-items: center;
    color: var(--ac, ${t.cyan});
    background: ${t.column};
    clip-path: polygon(7px 0, 100% 0, 100% calc(100% - 7px), calc(100% - 7px) 100%, 0 100%, 0 7px);
  }
  .avatar svg { position: absolute; inset: 0; width: 100%; height: 100%; }
  .avatar span {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.72rem;
    letter-spacing: 0.08em;
    color: ${t.ink};
  }
  .read-head h2 {
    margin: 0 0 0.22rem;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1.46rem;
    line-height: 1.06;
    color: ${t.ink};
  }
  .meta-line {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 0.9rem;
    font-size: 0.76rem;
    color: ${t.muted};
    font-variant-numeric: tabular-nums;
  }
  .meta-line strong {
    color: ${t.text};
    font-weight: 600;
    margin-right: 0.28rem;
    text-transform: uppercase;
    font-size: 0.68rem;
    letter-spacing: 0.06em;
  }

  /* Release Attachments Strip (authentic ALTIMIT Mailer attachment bar) */
  .attach-box {
    padding: 0.52rem 0.72rem;
    background: ${t.column};
    border: 1px solid ${t.rule};
    border-top: 2px solid ${t.out};
    display: grid;
    gap: 0.38rem;
  }
  .block-head {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.72rem;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: ${t.muted};
  }
  .attach-box .block-head { color: ${t.out}; }
  .attach-list {
    display: flex;
    flex-wrap: wrap;
    gap: 0.34rem;
  }
  .attach-pill {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.24rem 0.58rem;
    background: ${t.page};
    border: 1px solid ${t.rule};
    color: ${t.ink};
    text-decoration: none;
    font-size: 0.75rem;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .attach-pill:hover { border-color: ${t.out}; background: ${t.hover}; }
  .attach-size { color: ${t.muted}; font-weight: 400; font-size: 0.7rem; }

  /* Editorial Markdown Body */
  .md {
    line-height: 1.54;
    max-width: 62ch;
    font-size: 0.88rem;
  }
  .md p { margin: 0 0 0.6rem; color: ${t.text}; }
  .md p.lead { font-size: 0.94rem; color: ${t.ink}; line-height: 1.5; }
  .md h4 {
    margin: 0.95rem 0 0.4rem;
    padding-bottom: 0.25rem;
    border-bottom: 1px solid ${t.rule};
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.92rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: ${t.ink};
  }
  .md h4:first-child { margin-top: 0; }
  .md ul {
    margin: 0 0 0.8rem;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 0.35rem;
    color: ${t.text};
  }
  .md li {
    position: relative;
    padding-left: 0.95rem;
  }
  .md li::before {
    content: "";
    position: absolute;
    left: 0.12rem;
    top: 0.55em;
    width: 5px;
    height: 5px;
    transform: rotate(45deg);
    background: ${t.cyan};
  }
  .md strong { color: ${t.ink}; font-weight: 600; }
  pa-get { margin-top: 0.65rem; }

  /* Structured Welcome Briefing */
  .welcome-body {
    display: grid;
    gap: 0.78rem;
  }
  .brief-lead {
    margin: 0;
    padding: 0.58rem 0.8rem;
    background: ${t.column};
    border: 1px solid ${t.rule};
    border-top: 2px solid ${t.cyan};
    font-size: 0.88rem;
    line-height: 1.5;
    color: ${t.text};
  }
  .brief-lead strong { color: ${t.ink}; font-weight: 600; }
  .pillars {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    border-top: 1px solid ${t.rule};
    border-left: 1px solid ${t.rule};
    background: ${t.column};
  }
  .pillar {
    padding: 0.56rem 0.72rem;
    border-right: 1px solid ${t.rule};
    border-bottom: 1px solid ${t.rule};
    display: grid;
    gap: 0.14rem;
    align-content: start;
  }
  .pillar-k {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.68rem;
    letter-spacing: 0.08em;
    color: ${t.cyan};
  }
  .pillar strong { font-size: 0.84rem; color: ${t.ink}; }
  .pillar span:last-child { font-size: 0.76rem; line-height: 1.4; color: ${t.muted}; }

  /* Structured Guide Layouts (Getting Started + Steam Deck) */
  .guide-body {
    display: grid;
    gap: 0.85rem;
  }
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
    padding: 0.62rem 0.8rem;
    border-right: 1px solid ${t.rule};
    border-bottom: 1px solid ${t.rule};
    display: grid;
    grid-template-columns: 1.8rem minmax(0, 1fr);
    gap: 0.1rem 0.55rem;
    align-items: start;
  }
  .step-num {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1rem;
    line-height: 1.1;
    color: ${t.out};
    font-variant-numeric: tabular-nums;
  }
  .step-body strong { display: block; font-size: 0.84rem; color: ${t.ink}; margin-bottom: 0.12rem; }
  .step-body p { margin: 0; font-size: 0.79rem; line-height: 1.44; color: ${t.text}; }

  .req-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1.2rem;
    padding: 0.52rem 0.78rem;
    background: ${t.column};
    border: 1px solid ${t.rule};
    font-size: 0.77rem;
    color: ${t.text};
  }
  .req-bar strong {
    color: ${t.good};
    font-family: ${t.display};
    font-weight: 900;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    margin-right: 0.35rem;
  }

  .flags-block {
    display: grid;
    gap: 0.42rem;
  }
  .flags-bar {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    border: 1px solid ${t.rule};
    background: ${t.column};
  }
  .flag-cell {
    padding: 0.48rem 0.6rem;
    border-right: 1px solid ${t.rule};
    display: grid;
    gap: 0.08rem;
  }
  .flag-cell:last-child { border-right: 0; }
  .flag-cmd {
    display: inline-flex;
    align-items: center;
    gap: 0.34rem;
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

  /* Chamfered Dispatch Action Footer */
  .mail-actions {
    margin-top: auto;
    padding-top: 0.4rem;
  }
  .action-plate {
    display: inline-flex;
    padding: 1px;
    background: var(--ac, ${t.cyan});
    clip-path: polygon(9px 0, 100% 0, 100% calc(100% - 9px), calc(100% - 9px) 100%, 0 100%, 0 9px);
    text-decoration: none;
  }
  .action-plate span {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.44rem 0.92rem;
    background: ${t.column};
    color: ${t.ink};
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.84rem;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    clip-path: polygon(8.5px 0, 100% 0, 100% calc(100% - 8.5px), calc(100% - 8.5px) 100%, 0 100%, 0 8.5px);
    transition: background 140ms, color 140ms;
  }
  .action-plate:hover span { background: var(--ac, ${t.cyan}); color: #06141a; }
  .action-plate:focus-visible { outline: 2px solid ${t.focus}; outline-offset: 2px; }

  @container (max-width: 700px) {
    .split { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(11rem, 40%) minmax(0, 1fr); }
    .pane-left { border-right: 0; border-bottom: 1px solid ${t.rule}; }
    .reader-bar { padding: 0.45rem 0.9rem; }
    .read { padding: 0.9rem 0.95rem 1.25rem; }
    .step-grid, .pillars { grid-template-columns: minmax(0, 1fr); }
    .flags-bar { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .flag-cell { border-bottom: 1px solid ${t.rule}; }
  }
`;

@route("/mailer")
@component("pa-mailer")
@styles(mailerStyles)
export class Mailer extends LoomElement {
  @inject(Releases) accessor releases!: Releases;
  @reactive accessor at = "welcome";
  @reactive accessor folder: Folder = "all";
  @reactive accessor query = "";

  @watch(Releases, "list")
  onList() {}

  @watch(read)
  onRead() {}

  @mount
  markInitialRead() {
    this.markSeen(this.at);
  }

  private markSeen(id: string) {
    if (!read.peek().includes(id)) read.set((r) => [...r, id]);
  }

  private open(id: string) {
    this.at = id;
    this.markSeen(id);
    playTone("move");
  }

  private onItemKey(e: KeyboardEvent, mails: Mail[], index: number) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      this.open(mails[index].id);
      return;
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const next = (index + step + mails.length) % mails.length;
    this.open(mails[next].id);
    this.shadow.querySelectorAll<HTMLLIElement>('.list li[role="option"]')[next]?.focus();
  }

  update() {
    const rels = (this.releases.list.value ?? []).map(releaseMail);
    const allMails = [...STANDING, ...rels];
    const q = this.query.trim().toLowerCase();

    const visible = allMails.filter((m) => {
      if (this.folder !== "all" && m.folder !== this.folder) return false;
      if (!q) return true;
      return (
        m.subject.toLowerCase().includes(q) ||
        m.from.toLowerCase().includes(q) ||
        m.tag.toLowerCase().includes(q) ||
        m.id.toLowerCase().includes(q)
      );
    });

    const mail = visible.find((m) => m.id === this.at) ?? visible[0] ?? allMails[0];
    const idx = visible.findIndex((m) => m.id === mail.id);
    const seen = new Set(read.value);
    const unread = allMails.filter((m) => !seen.has(m.id)).length;

    return (
      <div class="split">
        <aside class="pane-left" aria-label="Mailer inbox and filters">
          <div class="inbox-head">
            <div class="inbox-title-wrap">
              <span class="inbox-name">Inbox</span>
              {unread > 0 ? <span class="unread-pill">{unread} new</span> : null}
            </div>
            <div class="inbox-right">
              {unread > 0 ? (
                <button
                  class="mark-all"
                  onClick={() => {
                    read.set(Array.from(new Set([...read.peek(), ...allMails.map((m) => m.id)])));
                    playTone("confirm");
                  }}
                >
                  Mark all read
                </button>
              ) : (
                <span>{allMails.length} dispatches</span>
              )}
            </div>
          </div>

          <div class="filter-deck">
            <div class="search-wrap">
              <svg class="search-ico" viewBox="0 0 16 16" aria-hidden="true">
                <circle cx={7} cy={7} r={4.5} fill="none" stroke="currentColor" stroke-width="1.5" />
                <line x1={10.4} y1={10.4} x2={14} y2={14} stroke="currentColor" stroke-width="1.6" stroke-linecap="square" />
              </svg>
              <input
                class="search"
                type="text"
                placeholder="Filter guides or releases..."
                aria-label="Filter mail messages"
                value={this.query}
                onInput={(ev: Event) => {
                  this.query = (ev.target as HTMLInputElement).value;
                }}
              />
              {this.query ? (
                <button class="clear-btn" aria-label="Clear search" onClick={() => (this.query = "")}>×</button>
              ) : null}
            </div>

            <div class="folder-row">
              <div class="seg" role="group" aria-label="Filter mail by folder">
                <button
                  aria-pressed={String(this.folder === "all")}
                  onClick={() => {
                    this.folder = "all";
                    playTone("move");
                  }}
                >
                  All ({allMails.length})
                </button>
                <button
                  aria-pressed={String(this.folder === "guides")}
                  onClick={() => {
                    this.folder = "guides";
                    playTone("move");
                  }}
                >
                  Guides ({STANDING.length})
                </button>
                <button
                  aria-pressed={String(this.folder === "releases")}
                  onClick={() => {
                    this.folder = "releases";
                    playTone("move");
                  }}
                >
                  Releases ({rels.length})
                </button>
              </div>
            </div>
          </div>

          <ul class="list" role="listbox" aria-label="Mail">
            {visible.length ? (
              visible.map((m, i) => (
                <li
                  loom-key={m.id}
                  role="option"
                  aria-selected={String(m.id === mail.id)}
                  tabIndex={m.id === mail.id ? 0 : -1}
                  class={seen.has(m.id) ? "" : "unread"}
                  style={`--mc: ${m.accent}`}
                  onClick={() => this.open(m.id)}
                  onKeyDown={(e: KeyboardEvent) => this.onItemKey(e, visible, i)}
                >
                  <span class="from-wrap">
                    <span class="row-pip" aria-hidden="true" />
                    <span class="mail-tag">{m.tag}</span>
                    <span class="from">{m.from}</span>
                  </span>
                  <span class="date">{m.date}</span>
                  <span class="subject">{m.subject}</span>
                </li>
              ))
            ) : (
              <li class="empty">No dispatches match that filter.</li>
            )}
            {this.releases.list.value === null ? <li class="wait">Checking GitHub for releases...</li> : null}
          </ul>
        </aside>

        <section class="reader-col" aria-label="Selected dispatch">
          <div class="reader-bar" style={`--ac: ${mail.accent}`}>
            <div class="chan-meta">
              <span class="chan-code">{mail.channel}</span>
              <span>·</span>
              <span>{mail.date}</span>
            </div>
            <div class="stepper">
              {idx >= 0 ? <span class="step-pos">{idx + 1} / {visible.length}</span> : null}
              <div class="step-group">
                <button
                  disabled={idx <= 0}
                  aria-label="Previous message"
                  onClick={() => {
                    if (idx > 0) this.open(visible[idx - 1].id);
                  }}
                >
                  ← Prev
                </button>
                <button
                  disabled={idx < 0 || idx >= visible.length - 1}
                  aria-label="Next message"
                  onClick={() => {
                    if (idx >= 0 && idx < visible.length - 1) this.open(visible[idx + 1].id);
                  }}
                >
                  Next →
                </button>
              </div>
            </div>
          </div>

          <article class="read" style={`--ac: ${mail.accent}`}>
            <header class="read-head">
              {senderBadge(mail.tag, mail.accent)}
              <div>
                <h2>{mail.subject}</h2>
                <div class="meta-line">
                  <span><strong>From</strong>{mail.from}</span>
                  <span><strong>Tag</strong>{mail.tag}</span>
                  <span><strong>Date</strong>{mail.date}</span>
                </div>
              </div>
            </header>

            {mail.attachments?.length ? (
              <div class="attach-box" aria-label="Release attachments">
                <span class="block-head">Attachments ({mail.attachments.length})</span>
                <div class="attach-list">
                  {mail.attachments.map((a) => (
                    <a class="attach-pill" href={a.browser_download_url} target="_blank" rel="noopener">
                      <span>{shortAssetLabel(a.name)}</span>
                      {a.size ? <span class="attach-size">{formatSize(a.size)}</span> : null}
                      <span aria-hidden="true">↓</span>
                    </a>
                  ))}
                </div>
              </div>
            ) : null}

            {mail.body()}

            {mail.action ? (
              <div class="mail-actions">
                <a class="action-plate" href={mail.action.href} target="_blank" rel="noopener">
                  <span>{mail.action.label}</span>
                </a>
              </div>
            ) : null}
          </article>
        </section>
      </div>
    );
  }
}
