/** The parts of a Markdown page by its headings, for the page itself and for what is built from it. */
export interface Section {
  /** 0 for what comes before the first heading. */
  level: number;
  title: string;
  /** Its heading's line and all below it, up to the next one's. */
  text: string;
}

/** Where a heading is linked to, as GitHub has it. */
export function slug(title: string): string {
  return title
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .trim()
    .replace(/\s/g, "-");
}

/**
 * The parts `text` has at its headings of the first two levels, `##` and
 * `###`; a `#` in a block of code is no heading.
 */
function parts(text: string, deepest: number): Section[] {
  const out: Section[] = [{ level: 0, title: "", text: "" }];
  const lines: string[][] = [[]];
  let code = false;
  for (const line of text.split("\n")) {
    if (/^\s*```/.test(line)) code = !code;
    const head = code ? null : /^(#{2,4})\s+(.+)$/.exec(line);
    if (head && head[1].length <= deepest) {
      out.push({ level: head[1].length, title: head[2].trim(), text: "" });
      lines.push([]);
    }
    lines[lines.length - 1].push(line);
  }
  return out.map((s, i) => ({ ...s, text: lines[i].join("\n") }));
}

/** The chapters of a page: what is before the first `##`, and each of those. */
export function sections(text: string): Section[] {
  return parts(text, 2);
}

/** Every heading of a page with where it is linked to. */
export function anchors(text: string): (Section & { anchor: string })[] {
  const seen = new Map<string, number>();
  return parts(text, 4).map((s) => {
    const own = slug(s.title);
    const before = seen.get(own) ?? 0;
    seen.set(own, before + 1);
    return { ...s, anchor: before ? `${own}-${before}` : own };
  });
}
