/** Made by `web/guide.ts` from `docs/port/` and `mods/`. */
declare module "virtual:guide" {
  export interface GuidePage {
    /** Its file in `docs/port/`, and its address here. */
    file: string;
    name: string;
    says: string;
    /** What the page itself is called. */
    title: string;
    /** Whether the reference has more of it, for the port's own authors. */
    port: boolean;
  }
  export interface Example {
    folder: string;
    name: string;
    about: string;
    /** What is in it: a language, models, tables ... */
    has: string[];
  }
  /** Something to be found: its name, its page, the place on it and what is said of it there. */
  export type Found = [name: string, page: string, anchor: string, says: string];
  export const groups: { name: string; pages: GuidePage[] }[];
  export const examples: Example[];
  export const pages: Record<string, () => Promise<{ default: string }>>;
  export const names: () => Promise<{ default: Found[] }>;
}
