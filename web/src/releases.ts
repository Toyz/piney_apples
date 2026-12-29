import { service } from "@toyz/loom";
import { Reactive } from "@toyz/loom/store";

export interface Asset { name: string; size: number; browser_download_url: string }
export interface Release { tag_name: string; name: string; body: string; published_at: string; html_url: string; prerelease?: boolean; assets: Asset[] }

const CACHE_KEY = "piney:releases:v1";
const CACHE_TTL_MS = 15 * 60 * 1000;

interface CachedReleases {
  at: number;
  items: Release[];
}

function loadCache(): Release[] | null {
  try {
    const raw = sessionStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as CachedReleases;
    if (!Array.isArray(parsed.items)) return null;
    if (Date.now() - parsed.at > CACHE_TTL_MS) return null;
    return parsed.items;
  } catch {
    return null;
  }
}

function saveCache(items: Release[]) {
  try {
    sessionStorage.setItem(CACHE_KEY, JSON.stringify({ at: Date.now(), items }));
  } catch {
    // Ignore storage quota or private-mode errors.
  }
}

/**
 * GitHub releases for piney apples, cached in sessionStorage for 15 minutes
 * so reloads don't burn GitHub's unauthenticated rate limit or flash a loading state.
 * Falls back cleanly to the releases page if offline or rate-limited.
 */
@service
export class Releases {
  readonly list = new Reactive<Release[] | null>(loadCache());

  constructor() {
    if (this.list.peek() !== null) return;
    fetch("https://api.github.com/repos/Toyz/piney_apples/releases?per_page=12", {
      headers: { Accept: "application/vnd.github+json" },
    })
      .then((r) => (r.ok ? r.json() : []))
      .then((all: Release[]) => {
        const filtered = Array.isArray(all) ? all.filter((r) => r.assets?.length) : [];
        if (filtered.length) saveCache(filtered);
        this.list.set(filtered);
      })
      .catch(() => this.list.set([]));
  }

  /** The newest that is finished, or the newest there is. */
  get latest(): Release | undefined {
    const all = this.list.value;
    return all?.find((r) => !r.prerelease) ?? all?.[0];
  }

  /** A beta newer than that. */
  get beta(): Release | undefined {
    const newest = this.list.value?.[0];
    return newest?.prerelease && newest !== this.latest ? newest : undefined;
  }
}

export function asset(r: Release | undefined, ending: string): Asset | undefined {
  return r?.assets.find((a) => a.name.endsWith(ending));
}

export function day(iso: string) {
  return new Date(iso).toLocaleDateString("en", { day: "numeric", month: "short", year: "numeric" });
}
