// TipTap setup with a clean Markdown round trip, plus [[wikilinks]] and vault images.
import { Editor, InputRule, mergeAttributes, Node, type AnyExtension } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import { TableKit } from "@tiptap/extension-table";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import Image from "@tiptap/extension-image";
import Placeholder from "@tiptap/extension-placeholder";
import { Markdown } from "tiptap-markdown";

/* eslint-disable @typescript-eslint/no-explicit-any */
type MdState = { write: (s: string) => void };
type MarkdownIt = any;

let assetResolver: (src: string) => string = (s) => s;
/** How relative image paths (attachments/x.png) become displayable URLs for the open page. */
export function setAssetResolver(fn: (src: string) => string) {
  assetResolver = fn;
}

function escAttr(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

export function wikiToMarkdown(target: string, alias: string | null, embed: boolean): string {
  return (embed ? "!" : "") + "[[" + target + (alias ? "|" + alias : "") + "]]";
}

function wikilinkRule(state: any, silent: boolean): boolean {
  const src: string = state.src;
  let pos: number = state.pos;
  let embed = false;
  if (src.charCodeAt(pos) === 0x21) {
    if (src.charCodeAt(pos + 1) !== 0x5b || src.charCodeAt(pos + 2) !== 0x5b) return false;
    embed = true;
    pos += 1;
  }
  if (src.charCodeAt(pos) !== 0x5b || src.charCodeAt(pos + 1) !== 0x5b) return false;
  const end = src.indexOf("]]", pos + 2);
  if (end < 0) return false;
  const inner = src.slice(pos + 2, end);
  if (!inner.trim() || /[[\]\n]/.test(inner)) return false;
  if (!silent) {
    const bar = inner.indexOf("|");
    const t = state.push("wikilink", "", 0);
    t.meta = { target: (bar >= 0 ? inner.slice(0, bar) : inner).trim(), alias: bar >= 0 ? inner.slice(bar + 1).trim() : "", embed };
  }
  state.pos = end + 2;
  return true;
}

export const WikiLink = Node.create({
  name: "wikiLink",
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    return { target: { default: "" }, alias: { default: null }, embed: { default: false } };
  },
  parseHTML() {
    return [
      {
        tag: "span[data-wikilink]",
        getAttrs: (el: HTMLElement) => ({
          target: el.getAttribute("data-wikilink") ?? "",
          alias: el.getAttribute("data-alias") || null,
          embed: el.getAttribute("data-embed") === "1",
        }),
      },
    ];
  },
  renderHTML({ node }) {
    const label = (node.attrs.embed ? "⧉ " : "") + (node.attrs.alias || node.attrs.target);
    return ["span", { "data-wikilink": node.attrs.target, "data-alias": node.attrs.alias ?? "", "data-embed": node.attrs.embed ? "1" : "0", class: "wikilink", title: "Open " + node.attrs.target }, label];
  },
  renderText({ node }) {
    return wikiToMarkdown(node.attrs.target, node.attrs.alias, node.attrs.embed);
  },
  addStorage() {
    return {
      markdown: {
        serialize(state: MdState, node: any) {
          state.write(wikiToMarkdown(node.attrs.target, node.attrs.alias, node.attrs.embed));
        },
        parse: {
          setup(md: MarkdownIt) {
            md.inline.ruler.before("link", "wikilink", wikilinkRule);
            md.renderer.rules.wikilink = (tokens: any[], idx: number) => {
              const m = tokens[idx].meta;
              return '<span data-wikilink="' + escAttr(m.target) + '" data-alias="' + escAttr(m.alias) + '" data-embed="' + (m.embed ? "1" : "0") + '"></span>';
            };
          },
        },
      },
    };
  },
  addInputRules() {
    return [
      new InputRule({
        find: /(!?)\[\[([^[\]|\n]+)(?:\|([^[\]\n]+))?\]\]$/,
        handler: ({ state, range, match }) => {
          state.tr.replaceWith(range.from, range.to, this.type.create({ target: match[2].trim(), alias: match[3]?.trim() || null, embed: match[1] === "!" }));
        },
      }),
    ];
  },
});

/** GFM task items ("- [ ] x"). Our own small markdown-it rule: idempotent, never drops text. */
function taskListPlugin(md: MarkdownIt) {
  if (md.core.ruler.__rules__.some((r: any) => r.name === "teknote_tasks")) return;
  md.core.ruler.after("inline", "teknote_tasks", (state: any) => {
    const t = state.tokens;
    for (let i = 2; i < t.length; i++) {
      if (t[i].type !== "inline" || t[i - 1].type !== "paragraph_open" || t[i - 2].type !== "list_item_open") continue;
      if (t[i].meta?.teknoteTask) continue;
      const m = /^\[([ xX])\] /.exec(t[i].content);
      const first = t[i].children?.[0];
      if (!m || !first || first.type !== "text" || !first.content.startsWith(m[0])) continue;
      first.content = first.content.slice(m[0].length);
      t[i].content = t[i].content.slice(m[0].length);
      t[i].meta = { ...(t[i].meta || {}), teknoteTask: true };
      t[i - 2].attrSet("data-type", "taskItem");
      t[i - 2].attrSet("data-checked", m[1] === " " ? "false" : "true");
      for (let j = i - 3; j >= 0; j--) {
        if (t[j].type === "bullet_list_open" && t[j].level === t[i - 2].level - 1) {
          t[j].attrSet("data-type", "taskList");
          break;
        }
      }
    }
  });
}

const VaultTaskList = TaskList.extend({
  addAttributes() {
    return { ...this.parent?.(), tight: { default: true, rendered: false, parseHTML: () => true } };
  },
  addStorage() {
    return {
      markdown: {
        serialize(state: any, node: any) {
          state.renderList(node, "  ", () => "- ");
        },
        parse: { setup: taskListPlugin },
      },
    };
  },
});

const VaultImage = Image.extend({
  parseHTML() {
    return [
      {
        tag: "img[src]",
        getAttrs: (el: HTMLElement) => ({
          src: el.getAttribute("data-md-src") || el.getAttribute("src"),
          alt: el.getAttribute("alt"),
          title: el.getAttribute("title"),
        }),
      },
    ];
  },
  addStorage() {
    return {
      markdown: {
        // Block image: write it, then close the block so the next node starts on its own line.
        // (The stock serializer writes it inline, which glued a following code fence onto it in Chrome.)
        serialize(state: any, node: any) {
          const alt = state.esc(node.attrs.alt || "");
          const src = String(node.attrs.src || "").replace(/[()]/g, "\\$&");
          const title = node.attrs.title ? ' "' + String(node.attrs.title).replace(/"/g, '\\"') + '"' : "";
          state.write("![" + alt + "](" + src + title + ")");
          state.closeBlock(node);
        },
        parse: {},
      },
    };
  },
  renderHTML({ HTMLAttributes }) {
    const src = String(HTMLAttributes.src ?? "");
    return ["img", mergeAttributes(this.options.HTMLAttributes, HTMLAttributes, { src: assetResolver(src), "data-md-src": src })];
  },
});

export function buildExtensions(placeholder = "Start writing…"): AnyExtension[] {
  return [
    StarterKit.configure({ link: { openOnClick: false, autolink: true } }),
    TableKit.configure({ table: { resizable: false } }),
    VaultTaskList,
    TaskItem.configure({ nested: true }),
    VaultImage.configure({ inline: false, allowBase64: false }),
    WikiLink,
    Placeholder.configure({ placeholder }),
    Markdown.configure({ html: false, tightLists: true, bulletListMarker: "-", linkify: false, breaks: false, transformPastedText: true, transformCopiedText: true }),
  ];
}

export function getMarkdown(editor: Editor): string {
  return (editor.storage as any).markdown.getMarkdown();
}

/** Load Markdown into a headless editor and serialise it again. */
export function roundTrip(md: string): string {
  const el = typeof document !== "undefined" ? document.createElement("div") : undefined;
  const ed = new Editor({ element: el, extensions: buildExtensions(), content: md });
  try {
    return getMarkdown(ed);
  } finally {
    ed.destroy();
  }
}

const BLOCK_START = /^\s*([-*+] |\d+[.)] |#{1,6} |>|\||\u0060\u0060\u0060|~~~|<|---\s*$|\s{4})/;

/** Join soft-wrapped lines of the same paragraph (a single newline renders as a space). */
function unwrapSoftBreaks(md: string): string {
  const out: string[] = [];
  let fence = false;
  for (const line of md.split("\n")) {
    const t = line.trimStart();
    if (t.startsWith("\u0060\u0060\u0060") || t.startsWith("~~~")) fence = !fence;
    const prev = out.length ? out[out.length - 1] : "";
    const isQuote = /^\s*> ?\S/.test(line) && /^\s*> ?\S/.test(prev);
    if (!fence && isQuote) {
      out[out.length - 1] = prev + " " + line.replace(/^\s*> ?/, "");
      continue;
    }
    if (!fence && prev.trim() !== "" && line.trim() !== "" && !BLOCK_START.test(line) && !/^\s*(\u0060\u0060\u0060|~~~|\||#)/.test(prev) && !prev.endsWith("  ") && !prev.endsWith("\\")) {
      out[out.length - 1] = prev.replace(/\s+$/, "") + " " + line.trim();
      continue;
    }
    out.push(line);
  }
  return out.join("\n");
}

/** Formatting-only differences that do not change meaning. */
export function normalizeMd(md: string): string {
  return unwrapSoftBreaks(md.replace(/\r\n/g, "\n"))
    .split("\n")
    .map((l) =>
      l
        .replace(/\s+$/, "")
        .replace(/^(\s*)[*+] /, "$1- ")
        .replace(/^(\s*)(\*\*\*|___|- - -|\*\s\*\s\*)$/, "$1---")
        .replace(/__([^_]+)__/g, "**$1**")
        .replace(/(^|[^*])\*([^*\s][^*]*)\*(?!\*)/g, "$1_$2_"),
    )
    .join("\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

/**
 * True when the rich editor shows this Markdown without losing anything.
 * When false we open the page in Markdown source mode, so nothing is ever dropped.
 */
export function isRoundTripSafe(md: string): boolean {
  if (!md.trim()) return true;
  try {
    return normalizeMd(roundTrip(md)) === normalizeMd(md);
  } catch {
    return false;
  }
}
