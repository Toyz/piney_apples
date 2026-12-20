/**
 * Cleanroom DOM-only Markdown renderer (never innerHTML) for both GitHub release notes
 * in Mailer and full cairns worklog entries in Web News.
 *
 * Supports:
 * - Fenced code blocks (```lang ... ```)
 * - Headings (`##`, `###`, `####`, or standalone `**Heading**` lines)
 * - Multi-line wrapped bullet lists (`- ` / `* `) and ordered lists (`1. `)
 * - Blockquotes (`> `)
 * - Inline `**bold**`, `*italic*`, `` `code` ``, `[text](url)` (including relative
 *   `../docs/...md` cairns doc links), bare URLs, and clickable cairns `[[N]]` /
 *   `[[N|label]]` cross-references.
 */

type Part = globalThis.Node | string;

export interface MarkdownOptions {
  /** Base URL of the cairns site for resolving relative `docs/` links and fallback entry links. */
  docsBase?: string;
  /** Optional in-app handler when the visitor clicks a `[[N]]` worklog reference. */
  onEntry?: (num: number) => void;
  /** Strip leading `# N. Title` and trailing `**Still unknown:**` block (handled by News header/footer). */
  stripBoilerplate?: boolean;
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
      out.push(<strong>{m[3]}</strong>);
    } else if (m[4] !== undefined) {
      out.push(<code>{m[4]}</code>);
    } else if (m[5] !== undefined) {
      const href = resolveHref(m[6], opts.docsBase);
      out.push(
        <a href={href} target="_blank" rel="noopener">
          {m[5]}
        </a>,
      );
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

  const lines = clean.split("\n");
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
      i++;
      while (i < lines.length && !/^\s*```/.test(lines[i])) {
        codeLines.push(lines[i]);
        i++;
      }
      if (i < lines.length) i++;
      out.push(
        <pre>
          <code>{codeLines.join("\n")}</code>
        </pre>,
      );
      continue;
    }

    // Heading (# .. ####)
    const hMatch = /^#{1,4}\s+(.+)$/.exec(line.trim());
    if (hMatch) {
      out.push(<h4>{inline(hMatch[1], opts)}</h4>);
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
          .split("|")
          .map((c) => c.trim());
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

    // Unordered list (supports multi-line wrapped items!)
    if (/^\s*[-*]\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && lines[i].trim()) {
        if (/^\s*[-*]\s+/.test(lines[i])) {
          items.push(lines[i].replace(/^\s*[-*]\s+/, "").trim());
        } else if (items.length) {
          items[items.length - 1] += " " + lines[i].trim();
        } else {
          break;
        }
        i++;
      }
      out.push(<ul>{items.map((it) => <li>{inline(it, opts)}</li>)}</ul>);
      continue;
    }

    // Ordered list (supports multi-line wrapped items!)
    if (/^\s*\d+\.\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && lines[i].trim()) {
        if (/^\s*\d+\.\s+/.test(lines[i])) {
          items.push(lines[i].replace(/^\s*\d+\.\s+/, "").trim());
        } else if (items.length) {
          items[items.length - 1] += " " + lines[i].trim();
        } else {
          break;
        }
        i++;
      }
      out.push(<ol>{items.map((it) => <li>{inline(it, opts)}</li>)}</ol>);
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

  return <div class="md">{out}</div>;
}
