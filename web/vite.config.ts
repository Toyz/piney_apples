import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { defineConfig, type Plugin } from "vite";
import { guide } from "./guide";

/** The repository's worklog, read when the site is built. */
const WORKLOG = resolve(__dirname, "../worklog");
const ID = "virtual:worklog";

/** Strip front matter, leading `# N. Title`, and trailing `**Still unknown:**` block. */
function splitBody(text: string): { body: string; stillUnknown: string } {
  const withoutFront = text.replace(/^---[\s\S]*?---\s*/, "").replace(/^# .*\n+/, "");
  const m = /\n*\*\*Still unknown:\*\*\s*([\s\S]*)$/i.exec(withoutFront);
  if (!m) return { body: withoutFront.trim(), stillUnknown: "" };
  const body = withoutFront.slice(0, m.index).trim();
  const rawUnknown = m[1].trim();
  const stillUnknown = /^nothing\.?$/i.test(rawUnknown) ? "" : rawUnknown;
  return { body, stillUnknown };
}

/** An entry's opening paragraph as plain text, for fallback previews. */
function excerpt(body: string): string {
  const para =
    body
      .split(/\n{2,}/)
      .map((p) => p.trim())
      .find((p) => p && !p.startsWith("#") && !p.startsWith("```")) ?? "";
  const plain = para
    .replace(/\[\[(\d+)\|([^\]]+)\]\]/g, "$2")
    .replace(/\[\[([^\]]+)\]\]/g, "$1")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/[`*]/g, "")
    .replace(/\s+/g, " ");
  return plain.length > 420 ? plain.slice(0, 420).replace(/\s\S*$/, "") + "..." : plain;
}

/** "4h 26m", "13m", "2h" as minutes. */
function minutes(took: string | undefined): number {
  if (!took) return 0;
  const h = /(\d+)\s*h/.exec(took);
  const m = /(\d+)\s*m/.exec(took);
  return (h ? Number(h[1]) * 60 : 0) + (m ? Number(m[1]) : 0);
}

/**
 * `virtual:worklog`: reads the local `worklog/` directory at build time so News
 * renders complete, rich articles instantly on load before live cairns `log.json`
 * hydrates the full 679+ entry archive.
 */
function worklog(): Plugin {
  return {
    name: "worklog",
    resolveId: (id) => (id === ID ? "\0" + ID : undefined),
    load(id) {
      if (id !== "\0" + ID) return;
      const files = readdirSync(WORKLOG)
        .filter((f) => /^\d{4}-.*\.md$/.test(f))
        .sort();
      let total = 0;
      const areaStats = new Map<string, { count: number; minutes: number }>();

      const entries = files.map((file) => {
        const text = readFileSync(resolve(WORKLOG, file), "utf8");
        const front = /^---\n([\s\S]*?)\n---/.exec(text)?.[1] ?? "";
        const field = (k: string) => new RegExp(`^${k}:\\s*(.*)$`, "m").exec(front)?.[1]?.trim();
        const took = minutes(field("took"));
        total += took;
        const areas = (field("area") ?? "")
          .split(",")
          .map((a) => a.trim())
          .filter(Boolean);
        for (const a of areas) {
          const cur = areaStats.get(a) ?? { count: 0, minutes: 0 };
          cur.count += 1;
          cur.minutes += took;
          areaStats.set(a, cur);
        }
        const number = Number(field("number") ?? file.slice(0, 4));
        const touched = (field("files") ?? "")
          .split(",")
          .map((f) => f.trim())
          .filter(Boolean)
          .slice(0, 8);
        return {
          number,
          title: field("title") ?? file,
          date: field("date") ?? "",
          area: areas,
          took,
          slug: `${number}-${file.slice(5, -3)}`,
          files: touched,
          text,
        };
      });

      const areas = [...areaStats.entries()]
        .sort((a, b) => b[1].count - a[1].count)
        .map(([name, s]) => ({ name, count: s.count, minutes: s.minutes }));

      const latest = entries
        .slice(-30)
        .reverse()
        .map(({ text, ...e }) => {
          const { body, stillUnknown } = splitBody(text);
          return { ...e, excerpt: excerpt(body), body, stillUnknown };
        });

      const data = { count: entries.length, minutes: total, areas, latest };
      return `export default ${JSON.stringify(data)};`;
    },
  };
}

export default defineConfig({
  plugins: [worklog(), guide()],
  esbuild: {
    jsx: "automatic",
    jsxImportSource: "@toyz/loom",
    target: "es2022",
    keepNames: true,
  },
  build: { target: "es2022" },
});
