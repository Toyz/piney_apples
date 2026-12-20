import { service } from "@toyz/loom";
import { Reactive } from "@toyz/loom/store";
import worklog from "virtual:worklog";
import { DOCS } from "./data";

/**
 * Live cairns `log.json` client (`https://toyz.github.io/piney_apples/log.json`).
 *
 * Starts immediately from the build-time `virtual:worklog` snapshot (which includes
 * full markdown bodies for the newest 30 local entries so News renders complete
 * articles instantaneously), then lazily hydrates all 679+ entries, reference docs,
 * open unknowns, and full markdown bodies from `log.json`.
 */

export const CAIRNS_API = `${DOCS}log.json`;
export const CAIRNS_FEED = `${DOCS}feed.xml`;
export const CAIRNS_OPEN = `${DOCS}open/`;
export const CAIRNS_DOCS = `${DOCS}docs/`;
export const entryUrl = (num: number) => `${DOCS}${num}/`;

const CACHE_KEY = "piney:cairns:v3";
const CACHE_TTL_MS = 15 * 60 * 1000;

export interface CairnsEntry {
  number: number;
  title: string;
  date: string;
  areas: string[];
  took: number;
  summary: string;
  files: string[];
  supersedes: number[];
  supersededBy: number[];
  resolves: number[];
  stillUnknown: string;
  mentionsCount: number;
  url: string;
}

export interface CairnsArea {
  name: string;
  about: string;
  count: number;
  minutes: number;
}

export interface CairnsDoc {
  slug: string;
  title: string;
  section: string;
  status: string;
  volumes: string[];
  worklogCount: number;
  coversCount: number;
  changed: string;
  url: string;
}

export interface CairnsOpenQuestion {
  entry: number;
  date: string;
  title: string;
  itemsCount: number;
  preview: string;
  url: string;
}

export interface CairnsActivityDay {
  date: string;
  count: number;
}

export interface CairnsSnapshot {
  source: "build" | "live";
  generated?: string;
  count: number;
  minutes: number;
  activeDays: number;
  docsCount: number;
  solidDocs: number;
  partialDocs: number;
  openQuestionsCount: number;
  openItemsCount: number;
  areas: CairnsArea[];
  /** All entries newest-first (30 local at build time; all 679+ once live `log.json` loads). */
  latest: CairnsEntry[];
  docs: CairnsDoc[];
  openQuestions: CairnsOpenQuestion[];
  activity: CairnsActivityDay[];
}

interface RawCairnsEntry {
  number: number;
  title: string;
  date: string;
  areas?: string[];
  took_minutes?: number;
  summary?: string;
  body?: string;
  files?: string[];
  supersedes?: number[];
  superseded_by?: number[];
  resolves?: number[];
  resolves_questions?: string[];
  resolved_by?: number[];
  still_unknown?: string;
  url?: string;
  slug?: string;
}

interface RawCairnsDoc {
  slug: string;
  title: string;
  section?: string;
  status?: string;
  is_index?: boolean;
  worklog?: number[];
  covers?: unknown[][];
  changed?: string;
  url?: string;
  extra?: { volumes?: string };
}

interface RawCairnsOpenQuestion {
  entry: number;
  text?: string;
  items?: { number: number; text: string }[];
}

interface RawCairnsLog {
  generated?: string;
  areas?: { name: string; about?: string; count: number }[];
  entries?: RawCairnsEntry[];
  docs?: RawCairnsDoc[];
  open_questions?: RawCairnsOpenQuestion[];
  mentions?: Record<string, unknown[]>;
}

export function formatDuration(mins: number): string {
  if (!mins || mins <= 0) return "";
  const h = Math.floor(mins / 60);
  const m = Math.round(mins % 60);
  if (h && m) return `${h}h ${m}m`;
  if (h) return `${h}h`;
  return `${m}m`;
}

function cleanPlain(text: string, maxLen = 420): string {
  const plain = text
    .replace(/\[\[(\d+)\|([^\]]+)\]\]/g, "$2")
    .replace(/\[\[([^\]]+)\]\]/g, "$1")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/[`*]/g, "")
    .replace(/^[-•]\s+/gm, "")
    .replace(/\s+/g, " ")
    .trim();
  if (plain.length <= maxLen) return plain;
  return plain.slice(0, maxLen).replace(/\s\S*$/, "") + "...";
}

function parseVolumes(raw: string | undefined): string[] {
  if (!raw) return [];
  const trimmed = raw.trim();
  if (!trimmed) return [];
  if (trimmed.toLowerCase() === "all") return ["ALL"];
  return trimmed
    .split(",")
    .map((s) => s.trim().toUpperCase())
    .filter(Boolean);
}

function buildActivity(entries: { date: string }[]): { activeDays: number; activity: CairnsActivityDay[] } {
  const counts = new Map<string, number>();
  for (const e of entries) {
    if (!e.date) continue;
    counts.set(e.date, (counts.get(e.date) ?? 0) + 1);
  }
  const dates = [...counts.keys()].sort();
  if (!dates.length) return { activeDays: 0, activity: [] };
  const last = new Date(`${dates[dates.length - 1]}T00:00:00Z`);
  const activity: CairnsActivityDay[] = [];
  for (let i = 29; i >= 0; i--) {
    const d = new Date(last.getTime() - i * 86_400_000);
    const iso = d.toISOString().slice(0, 10);
    activity.push({ date: iso, count: counts.get(iso) ?? 0 });
  }
  return { activeDays: counts.size, activity };
}

function buildLocalBodies(): Map<number, string> {
  const map = new Map<number, string>();
  for (const e of worklog.latest) {
    if (e.body) map.set(e.number, e.body);
  }
  return map;
}

function buildSnapshot(): CairnsSnapshot {
  const areas: CairnsArea[] = worklog.areas.map((a) => ({
    name: a.name,
    about: "",
    count: a.count,
    minutes: a.minutes,
  }));
  const { activeDays, activity } = buildActivity(worklog.latest);
  return {
    source: "build",
    count: worklog.count,
    minutes: worklog.minutes,
    activeDays,
    docsCount: 68,
    solidDocs: 18,
    partialDocs: 50,
    openQuestionsCount: 0,
    openItemsCount: 0,
    areas,
    latest: worklog.latest.map((e) => ({
      number: e.number,
      title: e.title,
      date: e.date,
      areas: e.area,
      took: e.took,
      summary: e.excerpt,
      files: e.files,
      supersedes: [],
      supersededBy: [],
      resolves: [],
      stillUnknown: e.stillUnknown ? cleanPlain(e.stillUnknown, 240) : "",
      mentionsCount: 0,
      url: `${DOCS}${e.slug}/`,
    })),
    docs: [],
    openQuestions: [],
    activity,
  };
}

function loadCache(): CairnsSnapshot | null {
  try {
    const raw = sessionStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as { at: number; data: CairnsSnapshot };
    if (!parsed?.data?.latest?.length) return null;
    if (Date.now() - parsed.at > CACHE_TTL_MS) return null;
    return parsed.data;
  } catch {
    return null;
  }
}

function saveCache(data: CairnsSnapshot) {
  try {
    // Store slimmed metadata (never raw markdown bodies) to stay well within sessionStorage limits.
    sessionStorage.setItem(CACHE_KEY, JSON.stringify({ at: Date.now(), data }));
  } catch {
    // Ignore storage quota / private mode errors.
  }
}

@service
export class Cairns {
  readonly data = new Reactive<CairnsSnapshot>(loadCache() ?? buildSnapshot());
  readonly loading = new Reactive<boolean>(false);
  /** Bumped whenever full markdown bodies hydrate in memory so News re-renders cleanly. */
  readonly bodiesVersion = new Reactive<number>(0);

  private bodies = buildLocalBodies();
  private fetchedLive = false;

  /** Return full markdown body for an entry if available in memory (local or live). */
  bodyOf(num: number): string | undefined {
    return this.bodies.get(num);
  }

  /** Lazily hydrate metadata & full markdown bodies from live cairns `log.json`. */
  ensureLoaded() {
    if (this.fetchedLive || this.loading.peek()) return;
    this.loading.set(true);
    fetch(CAIRNS_API)
      .then((r) => (r.ok ? r.json() : null))
      .then((raw: RawCairnsLog | null) => {
        if (!raw || !Array.isArray(raw.entries) || !raw.entries.length) return;
        const entries = raw.entries;
        const byNum = new Map<number, RawCairnsEntry>();
        const areaMinutes = new Map<string, number>();
        let minutes = 0;

        for (const e of entries) {
          byNum.set(e.number, e);
          if (e.body) this.bodies.set(e.number, e.body);
          const m = Number(e.took_minutes) || 0;
          minutes += m;
          if (Array.isArray(e.areas)) {
            for (const a of e.areas) {
              areaMinutes.set(a, (areaMinutes.get(a) ?? 0) + m);
            }
          }
        }

        const mentions = raw.mentions ?? {};
        const latest: CairnsEntry[] = [...entries]
          .reverse()
          .map((e) => {
            const isResolved = Array.isArray(e.resolved_by) && e.resolved_by.length > 0;
            const resolvesSet = new Set<number>(Array.isArray(e.resolves) ? e.resolves : []);
            if (Array.isArray(e.resolves_questions)) {
              for (const rq of e.resolves_questions) {
                const n = Number(String(rq).split(".")[0]);
                if (Number.isFinite(n) && n > 0) resolvesSet.add(n);
              }
            }
            const mentionList = mentions[String(e.number)];
            return {
              number: e.number,
              title: e.title,
              date: e.date,
              areas: Array.isArray(e.areas) ? e.areas : [],
              took: Number(e.took_minutes) || 0,
              summary: cleanPlain(e.summary ?? "", 260),
              files: Array.isArray(e.files) ? e.files.slice(0, 8) : [],
              supersedes: Array.isArray(e.supersedes) ? e.supersedes : [],
              supersededBy: Array.isArray(e.superseded_by) ? e.superseded_by : [],
              resolves: [...resolvesSet],
              stillUnknown: !isResolved && e.still_unknown ? cleanPlain(e.still_unknown, 260) : "",
              mentionsCount: Array.isArray(mentionList) ? mentionList.length : 0,
              url: e.url ?? `${DOCS}${e.number}/`,
            };
          });

        const areas: CairnsArea[] = Array.isArray(raw.areas)
          ? raw.areas
              .map((a) => ({
                name: a.name,
                about: a.about ?? "",
                count: a.count,
                minutes: areaMinutes.get(a.name) ?? 0,
              }))
              .sort((a, b) => b.count - a.count)
          : this.data.peek().areas;

        const rawDocs = Array.isArray(raw.docs) ? raw.docs.filter((d) => !d.is_index) : [];
        const docs: CairnsDoc[] = rawDocs
          .map((d) => ({
            slug: d.slug,
            title: d.title,
            section: d.section ?? "other",
            status: d.status ?? "draft",
            volumes: parseVolumes(d.extra?.volumes),
            worklogCount: Array.isArray(d.worklog) ? d.worklog.length : 0,
            coversCount: Array.isArray(d.covers)
              ? d.covers.reduce((sum, g) => sum + (Array.isArray(g) ? g.length : 0), 0)
              : 0,
            changed: d.changed ?? "",
            url: d.url ?? `${CAIRNS_DOCS}${d.slug}`,
          }))
          .sort((a, b) => {
            if (a.status !== b.status) return a.status === "solid" ? -1 : 1;
            return b.worklogCount - a.worklogCount || a.title.localeCompare(b.title);
          });

        const solidDocs = docs.filter((d) => d.status === "solid").length;
        const partialDocs = docs.length - solidDocs;

        const rawOpen = Array.isArray(raw.open_questions) ? raw.open_questions : [];
        const openItemsCount = rawOpen.reduce(
          (sum, q) => sum + (Array.isArray(q.items) && q.items.length ? q.items.length : 1),
          0,
        );
        const openQuestions: CairnsOpenQuestion[] = rawOpen
          .slice(-40)
          .reverse()
          .map((q) => {
            const src = byNum.get(q.entry);
            const items = Array.isArray(q.items) && q.items.length ? q.items : null;
            const firstText = items ? items[0].text : (q.text ?? "");
            return {
              entry: q.entry,
              date: src?.date ?? "",
              title: src?.title ?? `Entry #${q.entry}`,
              itemsCount: items ? items.length : 1,
              preview: cleanPlain(firstText, 220),
              url: src?.url ?? entryUrl(q.entry),
            };
          });

        const { activeDays, activity } = buildActivity(entries);

        const snap: CairnsSnapshot = {
          source: "live",
          generated: raw.generated,
          count: entries.length,
          minutes,
          activeDays,
          docsCount: docs.length,
          solidDocs,
          partialDocs,
          openQuestionsCount: rawOpen.length,
          openItemsCount,
          areas,
          latest,
          docs,
          openQuestions,
          activity,
        };
        this.fetchedLive = true;
        saveCache(snap);
        this.data.set(snap);
        this.bodiesVersion.set((v) => v + 1);
      })
      .catch(() => {
        // Silently keep the build-time local snapshot when offline.
      })
      .finally(() => this.loading.set(false));
  }
}
