// Saved-search query language v1. Same grammar as crates/teknote-core/src/query.rs;
// both are tested against tests/query-cases.json.
export interface Filter { key: string; op: string; value: string; negate: boolean }
export interface Query { terms: string[]; phrases: string[]; exclude: string[]; filters: Filter[] }

const KEYS = ["tag", "notebook", "section", "kind", "is", "has", "created", "updated", "source"];

function tokenize(input: string): [string, boolean][] {
  const out: [string, boolean][] = [];
  let cur = "";
  let quoted = false;
  let inQ = false;
  for (const ch of input) {
    if (ch === '"') { inQ = !inQ; quoted = true; continue; }
    if (/\s/u.test(ch) && !inQ) {
      if (cur) out.push([cur, quoted]);
      cur = ""; quoted = false;
      continue;
    }
    cur += ch;
  }
  if (cur) out.push([cur, quoted]);
  return out;
}

function splitOp(key: string, v: string): [string, string] {
  if (key === "created" || key === "updated") {
    for (const op of [">=", "<=", ">", "<", "="]) if (v.startsWith(op)) return [op, v.slice(op.length)];
  }
  return ["=", v];
}

export function parseQuery(input: string): Query {
  const q: Query = { terms: [], phrases: [], exclude: [], filters: [] };
  for (const [tok, quoted] of tokenize(input)) {
    const negate = tok.startsWith("-") && tok.length > 1;
    const body = negate ? tok.slice(1) : tok;
    const colon = body.indexOf(":");
    if (colon > 0) {
      const key = body.slice(0, colon).toLowerCase();
      const v = body.slice(colon + 1);
      if (KEYS.includes(key) && v) {
        const [op, value] = splitOp(key, v);
        const lower = value.toLowerCase();
        if (key === "is" && ["sticky", "page", "canvas"].includes(lower)) q.filters.push({ key: "kind", op: "=", value: lower, negate });
        else if (key === "is" && lower === "pinned") q.filters.push({ key: "pinned", op: "=", value: "true", negate });
        else if (key === "kind" || key === "has" || key === "is") q.filters.push({ key, op, value: lower, negate });
        else q.filters.push({ key, op, value, negate });
        continue;
      }
    }
    if (negate) q.exclude.push(body);
    else if (quoted) q.phrases.push(body);
    else q.terms.push(body);
  }
  return q;
}

const KIND_PLURAL: Record<string, string> = { sticky: "stickies", page: "pages", canvas: "canvases" };

/** Short human labels for the chips under the search bar. */
export function describeQuery(q: Query): string[] {
  const out: string[] = [];
  for (const t of q.terms) out.push(t);
  for (const p of q.phrases) out.push(`"${p}"`);
  for (const e of q.exclude) out.push(`not ${e}`);
  for (const f of q.filters) {
    const label = f.key === "kind" ? (KIND_PLURAL[f.value] ?? f.value) : f.key === "pinned" ? "pinned" : f.key === "has" ? `has ${f.value}` : `${f.key} ${f.op === "=" ? "" : f.op + " "}${f.value}`;
    out.push(f.negate ? `not ${label}` : label);
  }
  return out;
}
