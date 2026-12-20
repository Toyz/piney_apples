declare module "virtual:worklog" {
  export interface Entry {
    number: number;
    title: string;
    date: string;
    area: string[];
    /** Minutes on the entry's clock (0 when it had none). */
    took: number;
    /** The entry's folder on the worklog site. */
    slug: string;
    /** Files listed in front matter. */
    files: string[];
    /** Its opening paragraph, as plain text. */
    excerpt: string;
    /** Full markdown body (included for the newest local entries). */
    body: string;
    /** Unresolved trailer text, if not "nothing". */
    stillUnknown: string;
  }
  export interface AreaStat {
    name: string;
    count: number;
    minutes: number;
  }
  const worklog: { count: number; minutes: number; areas: AreaStat[]; latest: Entry[] };
  export default worklog;
}
