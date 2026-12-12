import { describe, expect, it } from "vitest";
import cases from "../../tests/query-cases.json";
import { describeQuery, parseQuery } from "./query";

describe("query language v1 (shared cases with Rust)", () => {
  for (const c of cases) {
    it(JSON.stringify(c.input), () => {
      expect(parseQuery(c.input)).toEqual(c.expect);
    });
  }
  it("describes chips", () => {
    expect(describeQuery(parseQuery('tag:ark -draft "quick idea" is:sticky'))).toEqual(['"quick idea"', "not draft", "tag ark", "stickies"]);
  });
});
