import { test, expect } from "@playwright/test";
import path from "node:path";
import { fileURLToPath } from "node:url";

const mockPath = path.join(
  path.dirname(fileURLToPath(import.meta.url)),
  "tauri-mock.js",
);

async function openCmdk(page: import("@playwright/test").Page) {
  await page.locator("body").click({ position: { x: 8, y: 8 } });
  await page.evaluate(() => {
    document.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "k",
        code: "KeyK",
        ctrlKey: true,
        bubbles: true,
        cancelable: true,
      }),
    );
  });
  await expect(page.getByTestId("cmdk-input")).toBeVisible();
}

async function openSettingsFromCmdk(page: import("@playwright/test").Page) {
  await openCmdk(page);
  await page
    .getByTestId("cmdk-list")
    .locator(".cmdk-title", { hasText: /^设置$/ })
    .click();
  await expect(page.getByTestId("settings-hub")).toBeVisible();
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript({ path: mockPath });
});

test("cmdk 打开设置中心并保存天气城市", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("cmdk-root")).toBeAttached({ timeout: 15_000 });
  await openSettingsFromCmdk(page);

  await page.getByTestId("settings-nav-weather-brief").click();
  const city = page.getByTestId("settings-input-city");
  await expect(city).toBeVisible();
  await city.evaluate((el, value) => {
    const input = el as HTMLInputElement;
    const proto = Object.getPrototypeOf(input);
    const desc = Object.getOwnPropertyDescriptor(proto, "value");
    desc?.set?.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  }, "Beijing");
  await page.getByTestId("settings-save-strings").click();
  await expect(page.getByText("已保存")).toBeVisible();

  await page.getByTestId("settings-hub-close").click();
  await expect(page.getByTestId("settings-hub")).toHaveCount(0);
});

test("设置中心可写入 GitHub token", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("cmdk-root")).toBeAttached({ timeout: 15_000 });
  await openSettingsFromCmdk(page);

  await page.getByTestId("settings-nav-github").click();
  const token = page.getByTestId("settings-input-token");
  await token.evaluate((el, value) => {
    const input = el as HTMLInputElement;
    const proto = Object.getPrototypeOf(input);
    const desc = Object.getOwnPropertyDescriptor(proto, "value");
    desc?.set?.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  }, "ghp_mock_token_for_e2e");
  await page.getByTestId("settings-save-token").click();
  await expect(page.getByText("已保存")).toBeVisible();
  await expect(page.getByText("状态：已配置")).toBeVisible();
});

test("股票设置是三个独立 input", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("cmdk-root")).toBeAttached({ timeout: 15_000 });
  await openSettingsFromCmdk(page);
  await page.getByTestId("settings-nav-stock").click();
  await expect(page.getByTestId("settings-input-code1")).toBeVisible();
  await expect(page.getByTestId("settings-input-code2")).toBeVisible();
  await expect(page.getByTestId("settings-input-code3")).toBeVisible();
  await expect(page.getByTestId("settings-save-strings")).toBeVisible();
});
