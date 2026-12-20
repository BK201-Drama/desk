import { describe, expect, it } from "vitest";
import {
  findSettingsContribution,
  listSettingsContributions,
} from "./registry";

describe("settings registry", () => {
  it("首批四个插件都在", () => {
    const ids = listSettingsContributions().map((c) => c.pluginId);
    expect(ids).toEqual(["github", "stock", "weather-brief", "multica"]);
  });

  it("secret 字段不声明 get（禁止回显）", () => {
    const gh = findSettingsContribution("github");
    expect(gh).toBeTruthy();
    const token = gh!.fields.find((f) => f.id === "token");
    expect(token?.type).toBe("secret");
    if (token?.type === "secret") {
      expect("get" in token).toBe(false);
      expect(typeof token.configured).toBe("function");
      expect(typeof token.set).toBe("function");
      expect(typeof token.adopt).toBe("function");
    }
  });

  it("股票是 3 个独立 string 输入", () => {
    const stock = findSettingsContribution("stock");
    expect(stock).toBeTruthy();
    const codes = stock!.fields.filter((f) => f.type === "string");
    expect(codes.map((f) => f.id)).toEqual(["code1", "code2", "code3"]);
  });

  it("Multica 有 token secret", () => {
    const m = findSettingsContribution("multica");
    expect(m?.fields.some((f) => f.type === "secret" && f.id === "token")).toBe(
      true,
    );
  });
});
