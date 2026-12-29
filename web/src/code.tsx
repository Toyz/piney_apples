/**
 * Code of the guide with its comments, texts, numbers and words told apart:
 * the three languages a mod is written in, and nothing of any other.
 */
type Part = globalThis.Node | string;

const WORDS: Record<string, string> = {
  lua: "and|break|continue|do|else|elseif|end|export|false|for|function|if|in|local|nil|not|or|repeat|return|then|true|type|until|while",
  rhai: "as|break|const|continue|else|export|false|fn|for|if|import|in|let|loop|private|return|switch|this|throw|true|try|while",
  toml: "true|false",
};
const COMMENT: Record<string, string> = { lua: "--[^\\n]*", rhai: "\\/\\/[^\\n]*", toml: "#[^\\n]*" };
const KINDS = ["note", "said", "head", "word", "number"] as const;

/** `text` in parts, each that is something in a span of its kind. */
export function highlighted(text: string, language: string): Part[] {
  const words = WORDS[language];
  if (!words) return [text];
  const head = language === "toml" ? "^\\s*\\[+[^\\]\\n]*\\]+" : "(?!)";
  const said = `"(?:[^"\\\\\\n]|\\\\.)*"|'[^'\\n]*'`;
  const each = `(${COMMENT[language]})|(${said})|(${head})|\\b(${words})\\b|(?<![\\w.])(-?\\d+(?:\\.\\d+)?)\\b`;
  const out: Part[] = [];
  let at = 0;
  for (const m of text.matchAll(new RegExp(each, "gm"))) {
    const kind = KINDS[m.slice(1).findIndex((g) => g !== undefined)];
    if (m.index > at) out.push(text.slice(at, m.index));
    out.push(<span class={kind}>{m[0]}</span>);
    at = m.index + m[0].length;
  }
  if (at < text.length) out.push(text.slice(at));
  return out;
}
