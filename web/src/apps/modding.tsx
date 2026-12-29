import { LoomElement, component, styles, css, prop, reactive, app, inject, watch, mount, on } from "@toyz/loom";
import { route, LoomRouter } from "@toyz/loom/router";
import { groups, examples, pages, names, type Found, type GuidePage } from "virtual:guide";
import { t } from "../tokens";
import { DOCS, REPO } from "../data";
import { Releases, asset } from "../releases";
import { anchors } from "../sections";
import { markdown, type LinkTo } from "../md";
import { playTone } from "../sound";

/**
 * 07. Modding (`/modding` and `/modding/:page`): the guide for people who make
 * mods. Its pages are those of `docs/port/`, read when the site is built
 * (`web/guide.ts`); the left column finds any name of the scripts' in them.
 */

const ALL = new Map<string, GuidePage>(groups.flatMap((g) => g.pages.map((p) => [p.file, p])));
/** How many things found are shown. */
const MOST = 40;

const moddingStyles = css`
  :host { display: block; height: 100%; font-family: ${t.font}; color: ${t.ink}; }
  .layout {
    display: grid;
    grid-template-columns: 14.5rem minmax(0, 1fr);
    height: 100%;
  }
  a { color: ${t.glass}; text-underline-offset: 2px; }
  :focus-visible { outline: 2px solid ${t.focus}; outline-offset: 1px; }

  .side {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: ${t.column};
    border-right: 1px solid ${t.rule};
  }
  .find { padding: 0.7rem 0.8rem; border-bottom: 1px solid ${t.rule}; }
  .find input {
    box-sizing: border-box;
    width: 100%;
    padding: 0.4rem 0.6rem;
    font: inherit;
    font-size: 0.84rem;
    color: ${t.ink};
    background: ${t.page};
    border: 1px solid ${t.rule};
  }
  .find input::placeholder { color: ${t.muted}; }
  .find input:focus { outline: 2px solid ${t.focus}; outline-offset: -1px; }
  .index, .hits { overflow: auto; scrollbar-width: thin; padding: 0.35rem 0 1rem; }
  .index h2 {
    margin: 0.8rem 0.95rem 0.2rem calc(0.95rem + 3px);
    font-size: 0.76rem;
    font-weight: 600;
    color: ${t.muted};
  }
  .index a, .hits a {
    display: block;
    padding: 0.26rem 0.95rem;
    font-size: 0.88rem;
    line-height: 1.35;
    color: ${t.text};
    text-decoration: none;
    border-left: 3px solid transparent;
  }
  .index a:hover, .hits a:hover { background: ${t.tile}; color: ${t.ink}; }
  .index a[aria-current="page"] {
    background: ${t.hover};
    border-left-color: ${t.mut};
    color: ${t.ink};
    font-weight: 600;
  }
  :is(.index, .hits) a:focus-visible { outline-offset: -2px; }
  .hits a { padding-block: 0.42rem; border-bottom: 1px solid ${t.rule}; }
  .hits .name { display: block; font-weight: 600; color: ${t.ink}; overflow-wrap: anywhere; }
  .hits .term { font-family: ${"ui-monospace, SFMono-Regular, Menlo, Consolas, monospace"}; font-size: 0.82rem; }
  .hits .where { display: block; font-size: 0.75rem; color: ${t.muted}; }
  .none { margin: 0.8rem 0.95rem; font-size: 0.84rem; line-height: 1.5; color: ${t.muted}; }

  .main { overflow: auto; scrollbar-width: thin; scrollbar-color: ${t.ruleStrong} transparent; }
  .sheet {
    display: grid;
    grid-template-columns: minmax(0, 46rem);
    gap: 0 2.5rem;
    padding: 1.5rem 2rem 3rem;
  }
  .sheet > header { padding-bottom: 1.1rem; }
  h1 {
    margin: 0;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1.7rem;
    line-height: 1.12;
    text-wrap: balance;
  }
  .says { margin: 0.45rem 0 0; font-size: 1rem; line-height: 1.5; color: ${t.text}; max-width: 38rem; }
  .foot {
    margin-top: 2rem;
    padding-top: 0.8rem;
    border-top: 1px solid ${t.rule};
    font-size: 0.84rem;
    color: ${t.muted};
    line-height: 1.6;
  }
  .turn { display: flex; justify-content: space-between; gap: 1rem; margin: 0 0 0.8rem; font-size: 0.95rem; }
  .turn a { font-weight: 600; }
  .turn a:only-child { margin-left: auto; }

  /* The headings of a long page, beside it where there is room */
  .toc { display: none; }
  @container (min-width: 1120px) {
    .sheet.long { grid-template-columns: minmax(0, 46rem) 12.5rem; }
    .sheet.long > header, .sheet.long > .foot { grid-column: 1; }
    .toc {
      display: block;
      grid-column: 2;
      grid-row: 1 / span 3;
      position: sticky;
      top: 1.5rem;
      align-self: start;
      max-height: calc(100vh - 14rem);
      overflow: auto;
      scrollbar-width: thin;
    }
  }
  .toc h2 { margin: 0 0 0.35rem; font-size: 0.8rem; font-weight: 600; color: ${t.muted}; }
  .toc a {
    display: block;
    padding: 0.2rem 0 0.2rem 0.7rem;
    border-left: 1px solid ${t.rule};
    font-size: 0.82rem;
    line-height: 1.35;
    color: ${t.muted};
    text-decoration: none;
  }
  .toc a.sub { padding-left: 1.4rem; }
  .toc a:hover { color: ${t.ink}; border-left-color: ${t.mut}; }

  /* The text of a page */
  .md { font-size: 0.97rem; line-height: 1.62; color: ${t.text}; }
  .md p { margin: 0 0 0.85rem; }
  .md strong { color: ${t.ink}; font-weight: 600; }
  .md h2, .md h3, .md h4 { color: ${t.ink}; line-height: 1.2; scroll-margin-top: 1rem; text-wrap: balance; }
  .md h2 {
    margin: 2rem 0 0.7rem;
    padding-top: 1.1rem;
    border-top: 1px solid ${t.rule};
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1.3rem;
  }
  .md h3 { margin: 1.5rem 0 0.5rem; font-size: 1.05rem; font-weight: 600; }
  .md h4 { margin: 1.2rem 0 0.4rem; font-size: 0.97rem; font-weight: 600; }
  .md > :first-child { margin-top: 0; }
  .md :is(h2, h3, h4).met { color: ${t.mut}; }
  .md ul, .md ol { margin: 0 0 0.9rem; padding-left: 1.35rem; }
  .md li { margin: 0 0 0.4rem; }
  .md li > :last-child { margin-bottom: 0; }
  .md li::marker { color: ${t.mut}; font-variant-numeric: tabular-nums; }
  .md code, .steps code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 0.86em;
    padding: 0.08em 0.3em;
    background: ${t.column};
    border: 1px solid ${t.rule};
    color: ${t.ink};
    overflow-wrap: break-word;
  }
  .steps code { white-space: nowrap; }
  .md a code { color: inherit; }
  .code { position: relative; margin: 0.8rem 0 1rem; }
  .code pre {
    margin: 0;
    padding: 0.8rem 1rem;
    overflow-x: auto;
    background: ${t.deep};
    border: 1px solid ${t.rule};
    border-left: 3px solid ${t.mut};
    scrollbar-width: thin;
    tab-size: 4;
  }
  .code pre code { padding: 0; border: 0; background: none; font-size: 0.85rem; line-height: 1.55; overflow-wrap: normal; }
  .code .note { color: ${t.muted}; }
  .code .said { color: ${t.good}; }
  .code .head { color: ${t.mut}; }
  .code .word { color: ${t.glass}; }
  .code .number { color: ${t.out}; }
  .copy {
    position: absolute;
    top: 0.4rem;
    right: 0.4rem;
    padding: 0.18rem 0.55rem;
    font: inherit;
    font-size: 0.74rem;
    font-weight: 600;
    color: ${t.text};
    background: ${t.tile};
    border: 1px solid ${t.rule};
    cursor: pointer;
  }
  .copy:hover { color: ${t.ink}; background: ${t.hover}; }
  .md .tbl-wrap { margin: 0.8rem 0 1rem; overflow-x: auto; border: 1px solid ${t.rule}; }
  .md table { width: 100%; border-collapse: collapse; font-size: 0.88rem; line-height: 1.45; }
  .md th, .md td { text-align: left; vertical-align: top; padding: 0.42rem 0.7rem; border-bottom: 1px solid ${t.rule}; }
  .md tbody tr:last-child td { border-bottom: 0; }
  .md th { background: ${t.column}; font-weight: 600; color: ${t.ink}; }
  .md td:first-child { min-width: 7.5rem; }

  /* The first page */
  .steps { margin: 0 0 0.4rem; padding-left: 1.35rem; font-size: 0.97rem; line-height: 1.6; color: ${t.text}; }
  .steps li { margin-bottom: 0.45rem; }
  .steps li::marker { color: ${t.mut}; font-weight: 600; }
  .begin h2 {
    margin: 2rem 0 0.8rem;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1.3rem;
    line-height: 1.2;
  }
  .begin div > p { margin: 0 0 0.85rem; font-size: 0.97rem; line-height: 1.6; color: ${t.text}; }
  .topic { display: grid; grid-template-columns: 9rem minmax(0, 1fr); gap: 0.2rem 1.2rem; padding: 0.7rem 0; border-top: 1px solid ${t.rule}; }
  .topic h3 { margin: 0; font-size: 0.95rem; font-weight: 600; line-height: 1.5; }
  .topic ul { margin: 0; padding: 0; list-style: none; }
  .topic li { padding-bottom: 0.32rem; font-size: 0.92rem; line-height: 1.5; color: ${t.muted}; }
  .topic li a { font-weight: 600; }
  .mods { margin: 0; padding: 0; list-style: none; border-top: 1px solid ${t.rule}; }
  .mods li { padding: 0.6rem 0; border-bottom: 1px solid ${t.rule}; }
  .mods a { font-weight: 600; font-size: 0.97rem; }
  .mods .has { margin-left: 0.6rem; font-size: 0.8rem; color: ${t.mut}; }
  .mods p { margin: 0.12rem 0 0; font-size: 0.9rem; line-height: 1.5; color: ${t.muted}; }

  @container (max-width: 720px) {
    .layout { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
    .side { border-right: 0; border-bottom: 1px solid ${t.rule}; max-height: 46vh; }
    .find { display: flex; gap: 0.5rem; padding: 0.55rem 0.7rem; border-bottom: 0; }
    .side:not(.open) .index { display: none; }
    .index, .hits { border-top: 1px solid ${t.rule}; }
    .sheet { padding: 1.1rem 1rem 2.5rem; }
    h1 { font-size: 1.42rem; }
    .code pre { padding-top: 2.3rem; }
    .topic { grid-template-columns: minmax(0, 1fr); }
  }
  .all {
    display: none;
    flex-shrink: 0;
    padding: 0.4rem 0.7rem;
    font: inherit;
    font-size: 0.84rem;
    font-weight: 600;
    color: ${t.ink};
    background: ${t.tile};
    border: 1px solid ${t.rule};
    cursor: pointer;
  }
  @container (max-width: 720px) { .all { display: block; } }
`;

/** `/modding/models#how-it-moves`. */
function address(page: string, anchor = ""): string {
  return `/modding${page ? `/${page}` : ""}${anchor ? `#${anchor}` : ""}`;
}

@route("/modding")
@route("/modding/:page")
@component("pa-modding")
@styles(moddingStyles)
export class ModdingApp extends LoomElement {
  @prop({ param: "page" }) accessor page = "";
  @inject(Releases) accessor releases!: Releases;
  /** The page that is shown and its text; the last one until the next has come. */
  @reactive accessor text: { page: string; text: string } | null = null;
  @reactive accessor query = "";
  @reactive accessor found: Found[] | null = null;
  /** The list of pages is open, where the window is too narrow to have it beside them. */
  @reactive accessor open = false;
  private asked = "";

  @watch(Releases, "list")
  onReleases() {}

  @mount
  boot() {
    this.read();
  }

  /** Back and forward between two places of one page. */
  @on(window, "popstate")
  onBack() {
    requestAnimationFrame(() => this.show());
  }

  /** Has the text of the page that is asked for read, once. */
  private read() {
    const page = this.page;
    if (this.asked === page) return;
    this.asked = page;
    const load = pages[page];
    if (!load) {
      this.text = null;
      return;
    }
    load().then(
      (m) => {
        if (this.asked !== page) return;
        this.text = { page, text: m.default };
        requestAnimationFrame(() => this.show());
      },
      () => {
        if (this.asked === page) this.asked = "";
      },
    );
  }

  /** Brings the heading of the address into view, or the page's beginning. */
  private show() {
    const main = this.shadow.querySelector(".main");
    this.shadow.querySelector(".met")?.classList.remove("met");
    const at = location.hash ? this.shadow.getElementById(decodeURIComponent(location.hash.slice(1))) : null;
    if (!at) {
      main?.scrollTo({ top: 0 });
      return;
    }
    at.scrollIntoView();
    at.classList.add("met");
  }

  private async go(page: string, anchor = "") {
    playTone("move");
    this.open = false;
    if (page !== this.page) await app.get(LoomRouter).go(address(page));
    history[page === this.page && location.hash ? "pushState" : "replaceState"](null, "", address(page, anchor));
    if (this.text?.page === page || !page) requestAnimationFrame(() => this.show());
  }

  /** A link to a place of the guide, which stays in this window. */
  private to(page: string, anchor: string, text: string | Node, more: Record<string, string | undefined> = {}) {
    const click = (e: MouseEvent) => {
      if (e.button || e.metaKey || e.ctrlKey || e.shiftKey) return;
      e.preventDefault();
      void this.go(page, anchor);
    };
    return <a href={address(page, anchor)} onClick={click} {...more}>{text}</a>;
  }

  /** Where a link in the text of the page `from` goes: here, to the reference or to the repository. */
  private link(from: string, raw: string): LinkTo {
    if (/^https?:/.test(raw)) return { href: raw };
    const [, path, anchor = ""] = /^([^#]*)(?:#(.*))?$/.exec(raw)!;
    const page = path ? path.replace(/\.md$/, "") : from;
    if (ALL.has(page) && (!path || path.endsWith(".md"))) {
      return { href: address(page, anchor), go: () => void this.go(page, anchor), name: ALL.get(page)!.name };
    }
    const at = new URL(path, "https://x/docs/port/").pathname.slice(1);
    if (!at.endsWith(".md")) return { href: `${REPO}/tree/main/${at}` };
    return { href: `${DOCS}${at.replace(/\.md$/, "/")}${anchor && `#${anchor}`}` };
  }

  private async find(query: string) {
    this.query = query;
    if (!query.trim() || this.found) return;
    const all = (await names()).default;
    this.found = [...[...ALL.values()].map((p): Found => [p.name, p.file, "", p.says]), ...all];
  }

  /** What is called as `query`, or begins or goes on so, then what is said to be of it. */
  private hits(query: string): Found[] {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    const last = words[words.length - 1];
    const far = ([name, page, anchor, says]: Found) => {
      const own = name.toLowerCase();
      const all = `${own} ${ALL.get(page)?.name.toLowerCase()} ${says.toLowerCase()}`;
      if (!words.every((w) => all.includes(w))) return 9;
      const by = own === last ? 0 : own.startsWith(last) ? 1 : own.includes(last) ? 2 : 6;
      return by + (!anchor ? 0 : says ? 0.2 : 0.5);
    };
    const seen = new Set<string>();
    return (this.found ?? [])
      .map((f): [number, Found] => [far(f), f])
      .filter(([by]) => by < 9)
      .sort(([a], [b]) => a - b)
      .map(([, f]) => f)
      .filter((f) => !seen.has(`${f[0]} ${f[1]}`) && seen.add(`${f[0]} ${f[1]}`))
      .slice(0, MOST);
  }

  update() {
    this.read();
    const page = ALL.get(this.page);
    const query = this.query.trim();
    const hits = query ? this.hits(query) : [];
    return (
      <div class="layout">
        <div class={this.open ? "side open" : "side"}>
          <div class="find">
            <input
              type="search"
              placeholder="Find put_person, fog, tables"
              aria-label="Find a function, a hook or a page"
              value={this.query}
              onInput={(e: Event) => void this.find((e.target as HTMLInputElement).value)}
            />
            <button class="all" type="button" aria-expanded={String(this.open)} onClick={() => (this.open = !this.open)}>
              Pages
            </button>
          </div>
          {query ? (
            <nav class="hits" aria-label="What was found">
              {hits.length
                ? hits.map(([name, file, anchor, says]) =>
                    this.to(file, anchor, (
                      <>
                        <span class={says && anchor ? "name term" : "name"}>{name.replace(/`/g, "")}</span>
                        <span class="where">{anchor ? `${ALL.get(file)?.name}${says && ": "}` : ""}{says}</span>
                      </>
                    ) as Node))
                : <p class="none">{this.found ? `Nothing in the guide is called "${query}".` : "Looking."}</p>}
            </nav>
          ) : (
            <nav class="index" aria-label="The guide's pages">
              {this.to("", "", "Start here", { "aria-current": this.page ? undefined : "page" })}
              {groups.map((g) => (
                <section>
                  <h2>{g.name}</h2>
                  {g.pages.map((p) => this.to(p.file, "", p.name, { "aria-current": p.file === this.page ? "page" : undefined }))}
                </section>
              ))}
            </nav>
          )}
        </div>
        <div class="main" tabIndex={-1}>
          {!this.page ? this.begin() : page ? this.read_page(page) : this.nothing()}
        </div>
      </div>
    );
  }

  private nothing() {
    return (
      <article class="sheet">
        <header>
          <h1>No page is called {this.page}</h1>
          <p class="says">{this.to("", "", "The guide begins here")}, and the list beside it has every page.</p>
        </header>
      </article>
    );
  }

  private read_page(page: GuidePage) {
    const shown = this.text;
    if (shown?.page !== page.file) {
      return <article class="sheet"><header><h1>{page.name}</h1><p class="says">{page.says}</p></header></article>;
    }
    const order = [...ALL.values()];
    const at = order.indexOf(page);
    const [before, after] = [order[at - 1], order[at + 1]];
    const heads = anchors(shown.text).filter((s) => s.level === 2 || s.level === 3);
    return (
      <article class={heads.length > 2 ? "sheet long" : "sheet"} loom-key={page.file}>
        <header>
          <h1>{page.name}</h1>
          <p class="says">{page.says}</p>
        </header>
        {heads.length > 2 ? (
          <nav class="toc" aria-label="On this page">
            <h2>On this page</h2>
            {heads.map((s) => this.to(page.file, s.anchor, s.title.replace(/`/g, ""), { class: s.level === 3 ? "sub" : undefined }))}
          </nav>
        ) : null}
        {markdown(shown.text, { page: true, link: (href) => this.link(page.file, href) })}
        <footer class="foot">
          <nav class="turn" aria-label="Next pages">
            {before ? this.to(before.file, "", `Back: ${before.name}`) : null}
            {after ? this.to(after.file, "", `Next: ${after.name}`) : null}
          </nav>
          This page is{" "}
          <a href={`${REPO}/blob/main/docs/port/${page.file}.md`} target="_blank" rel="noopener">docs/port/{page.file}.md</a>{" "}
          in the repository.
          {page.port ? (
            <>
              {" "}How the engine does it is{" "}
              <a href={`${DOCS}docs/port/${page.file}/#for-the-port`} target="_blank" rel="noopener">in the reference</a>.
            </>
          ) : null}
        </footer>
      </article>
    );
  }

  /** The first page: what a mod is, where to begin, all there is and what others have made of it. */
  private begin() {
    const newest = this.releases.list.value?.find((r) => asset(r, ".zip") && r.assets.some((a) => a.name.includes("-mods-")));
    const zip = newest?.assets.find((a) => a.name.includes("-mods-"));
    return (
      <article class="sheet begin">
        <header>
          <h1>Make a mod</h1>
          <p class="says">
            A mod is a folder with a few text files in it. It can bring new people, places, foes, models,
            movements, music and menus into all four volumes, and scripts in Lua or Rhai that say what happens.
          </p>
        </header>
        <div>
          <ol class="steps">
            <li>In the launcher, open <strong>Mods</strong> and press <strong>New mod</strong>. A folder opens with a manifest and a short script in it, every line explained.</li>
            <li>Change the script and save it. Type <code>mods reload</code> in the game's console, or <code>mods watch</code> once, and the running game has it.</li>
            <li>Pack the folder as a <code>.zip</code> to hand it on. It goes into the mods folder as it is.</li>
          </ol>
          <p>
            {this.to("mods", "a-first-mod", "A first mod")} takes you through one that saves Kite from trapped chests, in ten lines.
            These pages follow the code on main: a release can be a little behind them, a beta less so.
          </p>

          <h2>What do you want to change?</h2>
          {groups.map((g) => (
            <section class="topic">
              <h3>{g.name}</h3>
              <ul>
                {g.pages.map((p) => <li>{this.to(p.file, "", p.name)}. {p.says}</li>)}
              </ul>
            </section>
          ))}

          <h2>{examples.length} mods to take apart</h2>
          <p>
            Each is small and does one thing.{" "}
            {zip ? (
              <>
                <a href={zip.browser_download_url}>Download the example mods</a> ({newest!.tag_name}, {Math.max(1, Math.round(zip.size / 1e6))} MB)
                and put any of the folders into yours, or read them here. Three come with the program.
              </>
            ) : "Read them in the repository. Three come with the program."}
          </p>
          <ul class="mods">
            {examples.map((m) => (
              <li>
                <a href={`${REPO}/tree/main/mods/${m.folder}`} target="_blank" rel="noopener">{m.name}</a>
                <span class="has">{m.has.join(", ")}</span>
                <p>{m.about}</p>
              </li>
            ))}
          </ul>
        </div>
      </article>
    );
  }
}
