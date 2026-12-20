import { describe, expect, it } from "vitest";
import { normalizeCodes, padStockCodes, STOCK_SLOT_COUNT } from "./codes";
import { DEFAULT_CODES } from "./model";

describe("stock codes", () => {
  it("空/坏输入 → 空数组", () => {
    expect(normalizeCodes(null)).toEqual([]);
    expect(normalizeCodes({})).toEqual([]);
    expect(normalizeCodes({ codes: "x" })).toEqual([]);
  });

  it("去空白、丢空串", () => {
    expect(normalizeCodes({ codes: [" 1.518880 ", "", "0.000066"] })).toEqual([
      "1.518880",
      "0.000066",
    ]);
  });

  it("pad 固定 3 格", () => {
    expect(padStockCodes(["a"]).length).toBe(STOCK_SLOT_COUNT);
    expect(padStockCodes(["a", "b", "c", "d"])).toEqual(["a", "b", "c"]);
    expect(padStockCodes([])).toEqual(["", "", ""]);
  });

  it("DEFAULT_CODES 正好 3 个出厂值", () => {
    expect(DEFAULT_CODES.length).toBe(STOCK_SLOT_COUNT);
  });
});
