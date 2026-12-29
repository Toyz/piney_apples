import { highlighted } from "./code";
import { slug } from "./sections";

/**
 * DOM-only Markdown renderer (never innerHTML) for GitHub release notes in
 * Mailer, full cairns worklog entries in Web News and the pages of the guide
 * in Modding.
 *
 * Supports:
 * - Fenced code blocks (```lang ... ```)
 * - Headings (`##`, `###`, `####`, or standalone `**Heading**` lines)
 * - Multi-line wrapped bullet lists (`- ` / `* `) and ordered lists (`1. `),
 *   with paragraphs, lists and code in an item where they are indented
 * - Blockquotes (`> `)
 * - Inline `**bold**`, `*italic*`, `` `code` ``, `[text](url)` (including relative
 *   `../docs/...md` cairns doc links), bare URLs, and clickable cairns `[[N]]` /
 *   `[[N|label]]` cross-references.
 */

type Part = globalThis.Node | string;

export interface LinkTo {
  href: string;
  /** What a click does, where it stays in the app. */
  go?: () => void;
  /** What the page is called, to be read where the text has only its file. */
  name?: string;
}

export interface MarkdownOptions {
  /** Base URL of the cairns site for resolving relative `docs/` links and fallback entry links. */
  docsBase?: string;
  /** Optional in-app handler when the visitor clicks a `[[N]]` worklog reference. */
  onEntry?: (num: number) => void;
  /** Strip leading `# N. Title` and trailing `**Still unknown:**` block (handled by News header/footer). */
  stripBoilerplate?: boolean;
  /** Where a link of the text goes instead. */
  link?: (href: string) => LinkTo;
  /** For a page to read: headings of three sizes that can be linked to, and code to copy. */
  page?: boolean;
}

/** A link, in a tab of its own unless it stays in the app. */
function anchor(raw: string, own: string, opts: MarkdownOptions): globalThis.Node {
  const to = opts.link?.(raw);
  const go = to?.go;
  const text = to?.name && /^[\w-]+\.md$/.test(own) ? to.name : inline(own, opts);
  if (!go) {
    return (
      <a href={to?.href ?? resolveHref(raw, opts.docsBase)} target="_blank" rel="noopener">
        {text}
      </a>
    );
  }
  const click = (e: MouseEvent) => {
    if (e.button || e.metaKey || e.ctrlKey || e.shiftKey) return;
    e.preventDefault();
    go();
  };
  return (
    <a href={to.href} onClick={click}>
      {text}
    </a>
  );
}

function resolveHref(raw: string, docsBase?: string): string {
  if (/^https?:\/\//i.test(raw)) return raw;
  if (!docsBase) return raw;
  const cleaned = raw.replace(/^(\.\.\/)+/, "").replace(/^\.\//, "").replace(/\.md(#.*)?$/i, "$1");
  return `${docsBase}${cleaned}`;
}

function inline(text: string, opts: MarkdownOptions): Part[] {
  const out: Part[] = [];
  const re =
    /\[\[(\d+)(?:\|([^\]]+))?\]\]|\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\(([^)\s]+)\)|(https?:\/\/[^\s)]+)/g;
  let at = 0;
  for (let m = re.exec(text); m; m = re.exec(text)) {
    if (m.index > at) out.push(text.slice(at, m.index));
    if (m[1] !== undefined) {
      const num = Number(m[1]);
      const label = m[2] ? m[2] : `#${num}`;
      if (opts.onEntry && Number.isFinite(num)) {
        const jump = opts.onEntry;
        out.push(
          <button
            class="wl-ref"
            type="button"
            title={`Jump to worklog entry #${num}`}
            onClick={() => jump(num)}
          >
            {label}
          </button>,
        );
      } else {
        const href = opts.docsBase ? `${opts.docsBase}${num}/` : `#${num}`;
        out.push(
          <a class="wl-ref" href={href} target="_blank" rel="noopener">
            {label}
          </a>,
        );
      }
    } else if (m[3] !== undefined) {
      out.push(<strong>{inline(m[3], opts)}</strong>);
    } else if (m[4] !== undefined) {
      out.push(<code>{m[4]}</code>);
    } else if (m[5] !== undefined) {
      out.push(anchor(m[6], m[5], opts));
    } else {
      out.push(
        <a href={m[7]} target="_blank" rel="noopener">
          {m[7]}
        </a>,
      );
    }
    at = re.lastIndex;
  }
  if (at < text.length) out.push(text.slice(at));
  return out;
}

export function markdown(src: string, opts: MarkdownOptions = {}): globalThis.Node {
  let clean = src.replace(/\r/g, "");
  if (opts.stripBoilerplate) {
    clean = clean
      .replace(/^---[\s\S]*?---\s*/, "")
      .replace(/^# .*\n+/, "")
      .replace(/\n*\*\*Still unknown:\*\*[\s\S]*$/i, "")
      .trim();
  }

  return <div class="md">{blocks(clean.split("\n"), opts, new Map())}</div>;
}

const ITEM = { ul: /^(\s*)[-*]\s+/, ol: /^(\s*)(\d+)\.\s+/ };

/**
 * The list at line `i`, and the line after it. What is indented below an item
 * is the item's, past empty lines too.
 */
function list(lines: string[], i: number, kind: "ul" | "ol", opts: MarkdownOptions, seen: Seen) {
  const mark = ITEM[kind];
  const first = mark.exec(lines[i])!;
  const depth = first[1].length;
  const items: { own: string[]; by: number }[] = [];
  for (; i < lines.length; i++) {
    const line = lines[i];
    const indent = /^\s*/.exec(line)![0].length;
    const m = mark.exec(line);
    if (m && m[1].length === depth) {
      items.push({ own: [line.slice(m[0].length)], by: m[0].length });
      continue;
    }
    const item = items[items.length - 1];
    if (line.trim()) {
      const other = depth === 0 && indent === 0 && /^(#{1,4}\s|```|\|)/.test(line);
      if (other || (!item.own[item.own.length - 1].trim() && indent <= depth)) break;
      item.own.push(line.slice(Math.min(indent, item.by)));
      continue;
    }
    const next = lines.slice(i).find((l) => l.trim());
    if (next === undefined) break;
    const more = mark.exec(next);
    if (/^\s*/.exec(next)![0].length <= depth && more?.[1].length !== depth) break;
    item.own.push("");
  }
  const shown = items.map(({ own }) => {
    const simple = own.every((l, n) => (n === own.length - 1 || l.trim()) && !/^\s*([-*]|\d+\.|```)(\s|\w|$)/.test(n ? l : ""));
    return simple ? <li>{inline(own.map((l) => l.trim()).join(" ").trim(), opts)}</li> : <li>{blocks(own, opts, seen)}</li>;
  });
  const node = kind === "ul" ? <ul>{shown}</ul> : <ol {...{ start: first[2] }}>{shown}</ol>;
  return { node, i };
}

/** How often each heading's address has been used. */
type Seen = Map<string, number>;

function heading(level: number, text: string, opts: MarkdownOptions, seen: Seen): globalThis.Node {
  if (!opts.page) return <h4>{inline(text, opts)}</h4>;
  const own = slug(text);
  const before = seen.get(own) ?? 0;
  seen.set(own, before + 1);
  const id = before ? `${own}-${before}` : own;
  const head = inline(text, opts);
  return level <= 2 ? <h2 id={id}>{head}</h2> : level === 3 ? <h3 id={id}>{head}</h3> : <h4 id={id}>{head}</h4>;
}

function blocks(lines: string[], opts: MarkdownOptions, seen: Seen): globalThis.Node[] {
  const out: globalThis.Node[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];
    if (!line.trim()) {
      i++;
      continue;
    }

    // Fenced code block
    if (/^\s*```/.test(line)) {
      const codeLines: string[] = [];
      const language = /^\s*```(\w*)/.exec(line)![1];
      i++;
      while (i < lines.length && !/^\s*```/.test(lines[i])) {
        codeLines.push(lines[i]);
        i++;
      }
      if (i < lines.length) i++;
      const text = codeLines.join("\n");
      out.push(opts.page ? code(text, language) : <pre><code>{text}</code></pre>);
      continue;
    }

    // Heading (# .. ####)
    const hMatch = /^(#{1,4})\s+(.+)$/.exec(line.trim());
    if (hMatch) {
      out.push(heading(hMatch[1].length, hMatch[2], opts, seen));
      i++;
      continue;
    }

    // Standalone bold heading line (common in GitHub release notes)
    if (
      /^\*\*[^*]+\*\*$/.test(line.trim()) &&
      (i + 1 >= lines.length || !lines[i + 1].trim() || /^\s*[-*] /.test(lines[i + 1]))
    ) {
      out.push(<h4>{line.trim().slice(2, -2)}</h4>);
      i++;
      continue;
    }

    // Horizontal rule
    if (/^---+$/.test(line.trim())) {
      out.push(<hr />);
      i++;
      continue;
    }

    // Markdown pipe table (header | header \n | --- | --- | \n | cell | cell |)
    if (
      line.includes("|") &&
      i + 1 < lines.length &&
      /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)+\|?\s*$/.test(lines[i + 1])
    ) {
      const splitRow = (row: string) =>
        row
          .trim()
          .replace(/^\|/, "")
          .replace(/\|$/, "")
          .split(/(?<!\\)\|/)
          .map((c) => c.trim().replace(/\\\|/g, "|"));
      const headers = splitRow(line);
      i += 2;
      const bodyRows: string[][] = [];
      while (i < lines.length && lines[i].trim() && lines[i].includes("|")) {
        bodyRows.push(splitRow(lines[i]));
        i++;
      }
      out.push(
        <div class="tbl-wrap">
          <table>
            <thead>
              <tr>
                {headers.map((h) => <th>{inline(h, opts)}</th>)}
              </tr>
            </thead>
            <tbody>
              {bodyRows.map((cells) => (
                <tr>
                  {cells.map((c) => <td>{inline(c, opts)}</td>)}
                </tr>
              ))}
            </tbody>
          </table>
        </div>,
      );
      continue;
    }

    // Blockquote
    if (/^>\s?/.test(line)) {
      const quoteLines: string[] = [];
      while (i < lines.length && /^>\s?/.test(lines[i])) {
        quoteLines.push(lines[i].replace(/^>\s?/, ""));
        i++;
      }
      out.push(<blockquote>{inline(quoteLines.join(" "), opts)}</blockquote>);
      continue;
    }

    // Lists, their items wrapped over lines or with blocks of their own
    const kind = ITEM.ul.test(line) ? "ul" : ITEM.ol.test(line) ? "ol" : null;
    if (kind) {
      const { node, i: after } = list(lines, i, kind, opts, seen);
      out.push(node);
      i = after;
      continue;
    }

    // Paragraph (collect until blank line or block starter)
    const para: string[] = [];
    while (
      i < lines.length &&
      lines[i].trim() &&
      !/^\s*```/.test(lines[i]) &&
      !/^#{1,4}\s+/.test(lines[i].trim()) &&
      !/^\s*[-*]\s+/.test(lines[i]) &&
      !/^\s*\d+\.\s+/.test(lines[i]) &&
      !/^>\s?/.test(lines[i]) &&
      !/^---+$/.test(lines[i].trim())
    ) {
      para.push(lines[i].trim());
      i++;
    }
    if (para.length) {
      out.push(<p>{inline(para.join(" "), opts)}</p>);
    }
  }

  return out;
}

/** A block of code in its language's colours, with a button that copies it. */
function code(text: string, language: string): globalThis.Node {
  const copy = async (e: Event) => {
    const button = e.currentTarget as HTMLButtonElement;
    const said = await navigator.clipboard.writeText(text).then(() => "Copied", () => "Select it and press Ctrl+C");
    button.textContent = said;
    setTimeout(() => (button.textContent = "Copy"), 1600);
  };
  return (
    <div class="code">
      <pre tabIndex={0}><code>{highlighted(text, language)}</code></pre>
      <button type="button" class="copy" onClick={copy}>Copy</button>
    </div>
  );
}
