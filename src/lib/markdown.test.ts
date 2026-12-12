import { describe, expect, it } from "vitest";
import { isRoundTripSafe, normalizeMd, roundTrip } from "./markdown";

const BT = "\u0060\u0060\u0060";
// Pages the rich editor must round-trip exactly (after harmless normalisation).
const SAFE: Record<string, string> = {
  headings: "# Title\n\n## Section\n\n### Sub",
  marks: "Some **bold**, _italic_, ~~strike~~ and \u0060code\u0060 text.",
  link: "Visit [overseer.ae](https://overseer.ae) today.",
  bullets: "- one\n- two\n  - nested\n    - deeper\n- three",
  ordered: "1. first\n2. second\n3. third",
  checklist: "- [ ] feed dodos\n- [x] build the ARK\n- [ ] tame raptor",
  table: "| Name | Level |\n| --- | --- |\n| Rex | 150 |\n| Ptera | 45 |",
  code: BT + "rust\nfn main() {\n    println!(\"[[not a link]] #not-a-tag\");\n}\n" + BT,
  quote: "> wisdom\n> continues",
  rule: "above\n\n---\n\nbelow",
  image: "![chart](attachments/3fa1c9d2-chart.png)",
  wikilinks: "See [[Stat calculator]], [[Stat calculator#Mutations|mutations]] and ![[diagram.png]].",
  unicode: "Ākāśa ॐ — ünïcødé 🜂",
  tags: "Inline #ark and #project/tektribe tags stay as text.",
  // prosemirror-markdown 1.14.1 dropped the first 2 letters of list items with bold text; we pin 1.14.0.
  "list items with marks": "- bullet step **two**\n\nmiddle\n\n- [x] step **two**\n\nend\n\n1. first _one_",
  mixed: "# Plan\n\n- [ ] step one with [[Link]]\n- [x] step **two**\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n> done",
};

describe("TipTap Markdown round trip", () => {
  for (const [name, md] of Object.entries(SAFE)) {
    it(name, () => {
      const out = roundTrip(md);
      expect(normalizeMd(out)).toBe(normalizeMd(md));
      expect(isRoundTripSafe(md)).toBe(true);
      // Stable: a second pass changes nothing.
      expect(roundTrip(out)).toBe(out);
    });
  }

  it("wikilinks are not escaped", () => {
    expect(roundTrip("[[A page]]")).toBe("[[A page]]");
    expect(roundTrip("![[pic.png]]")).toBe("![[pic.png]]");
  });

  it("flags Markdown the editor cannot show exactly (so it opens as source)", () => {
    expect(isRoundTripSafe("<details><summary>More</summary>hidden</details>")).toBe(false);
    expect(isRoundTripSafe("| a | b |\n| :-- | --: |\n| 1 | 2 |")).toBe(false);
  });

  it("empty pages are fine", () => {
    expect(isRoundTripSafe("")).toBe(true);
  });
});
