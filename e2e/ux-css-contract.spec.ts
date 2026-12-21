import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { expect, test, type Page } from "@playwright/test";

/**
 * Master CSS → native 像素契约。
 *
 * 现网 `html, body { zoom: 1.28 }` 叠在两层上（见 e2e/style-audit.spec.ts）：
 * getBoundingClientRect 是 CSS px × 1.28²。native 以前只乘一次，整板偏小。
 *
 * 本脚本在 **780×1030**（tauri.conf.json 窗体）里录每个关键盒子的
 * getBoundingClientRect + computed style，写到 `native/ux-css/layout.json`。
 * native paint / ux-pixel 读这份，不许再手估。
 *
 * 重录：UPDATE_UX_CSS=1 npx playwright test e2e/ux-css-contract.spec.ts
 */

const HERE = path.dirname(fileURLToPath(import.meta.url));
const MOCK_PATH = path.join(HERE, "tauri-mock.js");
const OUT_DIR = path.join(HERE, "..", "native", "ux-css");
const OUT_FILE = path.join(OUT_DIR, "layout.json");
const UPDATE = process.env.UPDATE_UX_CSS === "1" || !existsSync(OUT_FILE);

const HWND = { w: 780, h: 1030 } as const;

type Box = {
  id: string;
  selector: string;
  found: boolean;
  x: number;
  y: number;
  w: number;
  h: number;
  offsetW: number;
  offsetH: number;
  fontSize: string;
  fontWeight: string;
  lineHeight: string;
  padding: string;
  margin: string;
  radius: string;
  bg: string;
  color: string;
  borderWidth: string;
  borderColor: string;
  display: string;
};

type Layout = {
  source: string;
  viewport: { w: number; h: number };
  htmlZoom: string;
  bodyZoom: string;
  zoomFromFace: number | null;
  faceCssPx: number;
  tokens: Record<string, number>;
  boxes: Box[];
};

/** 从 master CSS 源文件抠数字。mock 空内容量不到 pin/环时，paint 仍用这些。 */
function cssTokens(): Record<string, number> {
  const root = path.join(HERE, "..", "src");
  const read = (p: string) => readFileSync(path.join(root, p), "utf8");
  const grab = (src: string, re: RegExp, fb: number) => {
    const m = src.match(re);
    return m ? Number.parseFloat(m[1]) : fb;
  };
  const styles = read("styles.css");
  const sys = read("plugins/sys-res/panel.css");
  const qqm = read("plugins/qq-music/panel.css");
  const tc = read("plugins/token-capsule/panel.css");
  const lc = read("plugins/leetcode-daily/panel.css");
  const fence = read("plugins/fence/panel.css");
  const clockTime = grab(styles, /\.clock-time\s*\{[^}]*font-size:\s*([\d.]+)px/, 24);
  const clockDate = grab(styles, /\.clock-date\s*\{[^}]*font-size:\s*([\d.]+)px/, 8);
  const contribCell = grab(styles, /\.cell\s*\{[^}]*width:\s*([\d.]+)px/, 5);
  const contribGap = grab(styles, /\.grid\s*\{[^}]*gap:\s*([\d.]+)px/, 1.5);
  const pinPadY = grab(styles, /\.pin\s*\{[^}]*padding:\s*([\d.]+)px/, 4);
  const pinPadX = grab(styles, /\.pin\s*\{[^}]*padding:\s*[\d.]+px\s+([\d.]+)px/, 6);
  const pinRadius = grab(styles, /\.pin\s*\{[^}]*border-radius:\s*([\d.]+)px/, 6);
  const pinGap = grab(styles, /\.pins\s*\{[^}]*gap:\s*([\d.]+)px/, 4);
  const avatar = grab(styles, /\.avatar\s*\{[^}]*width:\s*([\d.]+)px/, 28);
  const leftGap = grab(styles, /\.pane-info\s*\{[^}]*gap:\s*([\d.]+)px/, 6);
  const langBar = grab(styles, /\.lang-bar\s*\{[^}]*height:\s*([\d.]+)px/, 4);
  const sysRing = grab(sys, /\.sys-res-ring\s*\{[^}]*width:\s*([\d.]+)px/, 48);
  const sysStroke = grab(sys, /stroke-width:\s*([\d.]+)/, 6.5);
  const sysChartW = grab(sys, /\.sys-res-chart\s*\{[^}]*width:\s*([\d.]+)px/, 72);
  const sysChartH = grab(sys, /\.sys-res-chart\s*\{[^}]*height:\s*([\d.]+)px/, 36);
  const sysPadY = grab(sys, /\.sys-res\s*\{[^}]*padding:\s*([\d.]+)px/, 3);
  const sysPadX = grab(sys, /\.sys-res\s*\{[^}]*padding:\s*[\d.]+px\s+([\d.]+)px/, 6);
  const qqmArt = grab(qqm, /\.qqm-art\s*\{[^}]*width:\s*([\d.]+)px/, 44);
  const qqmPadY = grab(qqm, /\.qqm-card\s*\{[^}]*padding:\s*([\d.]+)px/, 5);
  const qqmPadX = grab(qqm, /\.qqm-card\s*\{[^}]*padding:\s*[\d.]+px\s+([\d.]+)px/, 6);
  const qqmPlay = grab(qqm, /\.qqm-play\s*\{[^}]*width:\s*([\d.]+)px/, 26);
  const qqmCtrl = grab(qqm, /\.qqm-ctrl\s*\{[^}]*width:\s*([\d.]+)px/, 24);
  const tcPadTop = grab(tc, /\.tc-card\s*\{[^}]*padding:\s*([\d.]+)px/, 5);
  const tcPadBot = grab(
    tc,
    /\.tc-card\s*\{[^}]*padding:\s*[\d.]+px\s+[\d.]+px\s+([\d.]+)px/,
    6,
  );
  const tcGap = grab(tc, /\.tc-card\s*\{[^}]*gap:\s*([\d.]+)px/, 6);
  const tcBar = grab(tc, /\.tc-bar\s*\{[^}]*height:\s*([\d.]+)px/, 3);
  const tcTitle = grab(tc, /\.tc-row-title\s*\{[^}]*font-size:\s*([\d.]+)px/, 10);
  const tcRowGap = grab(tc, /\.tc-row\s*\{[^}]*gap:\s*([\d.]+)px/, 3);
  const lcPadY = grab(lc, /\.lc-card\s*\{[^}]*padding:\s*([\d.]+)px/, 4);
  const lcTitle = grab(lc, /\.lc-title\s*\{[^}]*font-size:\s*([\d.]+)px/, 11);
  const fenceFace = grab(fence, /\.fence-app \.face\s*\{[^}]*width:\s*([\d.]+)px/, 24);
  const fenceRow = grab(fence, /--fence-row:\s*([\d.]+)px/, 42);
  const tokenH =
    tcPadTop + tcPadBot + tcGap + 2 * (tcTitle + tcRowGap + tcBar);
  const qqmH = qqmPadY * 2 + qqmArt;
  const sysH = sysPadY * 2 + sysRing;
  const pinH = pinPadY * 2 + 10 + 1 + 8 + 2 + 8;
  const lcH = lcPadY * 2 + 2 + lcTitle;
  return {
    "clock.timeFont": clockTime,
    "clock.dateFont": clockDate,
    "contrib.cell": contribCell,
    "contrib.gap": contribGap,
    "pin.padY": pinPadY,
    "pin.padX": pinPadX,
    "pin.radius": pinRadius,
    "pin.gap": pinGap,
    "pin.h": pinH,
    "avatar": avatar,
    "left.gap": leftGap,
    "lang.bar": langBar,
    "sys.ring": sysRing,
    "sys.stroke": sysStroke,
    "sys.chartW": sysChartW,
    "sys.chartH": sysChartH,
    "sys.padY": sysPadY,
    "sys.padX": sysPadX,
    "sys.h": sysH,
    "qqm.art": qqmArt,
    "qqm.padY": qqmPadY,
    "qqm.padX": qqmPadX,
    "qqm.play": qqmPlay,
    "qqm.ctrl": qqmCtrl,
    "qqm.h": qqmH,
    "token.h": tokenH,
    "token.bar": tcBar,
    "token.gap": tcGap,
    "lc.h": lcH,
    "fence.face": fenceFace,
    "fence.row": fenceRow,
  };
}

const BOARD_SELECTORS: Array<[string, string]> = [
  ["board", "[data-testid=desk-board], .board"],
  ["slot-left", "#slot-left, .pane-info"],
  ["slot-right", "#slot-right, .pane-fences"],
  ["plugin-github", '[data-plugin="github"]'],
  ["profile", ".profile"],
  ["avatar", ".avatar"],
  ["clock-time", ".clock-time"],
  ["clock-date", ".clock-date"],
  ["row-clock-wall", ".row-clock-wall"],
  ["pins", ".pins"],
  ["pin", ".pin"],
  ["langs", ".langs"],
  ["plugin-multica", '[data-plugin="multica"], .mc'],
  ["plugin-token", '[data-plugin="token-capsule"], .tc-card'],
  ["plugin-leetcode", '[data-plugin="leetcode-daily"], .lc-card'],
  ["plugin-music", '[data-plugin="qq-music"], .qqm-card'],
  ["plugin-sys", '[data-plugin="sys-res"], .sys-res'],
  ["sys-ring", ".sys-res-ring"],
  ["qqm-art", ".qqm-art"],
  ["qqm-transport", ".qqm-transport"],
  ["qqm-play", ".qqm-play"],
  ["fence-app", ".pane-fences .fence-app"],
  ["fence-face", ".pane-fences .fence-app .face"],
  ["icon-btn", ".head-actions .icon-btn"],
];

const CMDK_SELECTORS: Array<[string, string]> = [
  ["cmdk-panel", ".cmdk-panel"],
  ["cmdk-head", ".cmdk-head"],
  ["cmdk-input", "[data-testid=cmdk-input], .cmdk-input"],
  ["cmdk-esc", ".cmdk-head kbd"],
  ["cmdk-composer", "[data-testid=cmdk-composer]"],
  ["cmdk-scheme-card", ".cmdk-scheme-card"],
  ["cmdk-scheme-name", ".cmdk-scheme-name"],
  ["cmdk-save", ".cmdk-scheme-btn.primary"],
  ["cmdk-discard", ".cmdk-scheme-actions .cmdk-scheme-btn:not(.primary):not(.danger)"],
  ["cmdk-delete", ".cmdk-scheme-btn.danger"],
  ["cmdk-new", ".cmdk-scheme-new"],
  ["cmdk-chip", ".cmdk-chip"],
  ["cmdk-item", ".cmdk-item"],
  ["cmdk-switch", ".cmdk-switch"],
  ["cmdk-list", "[data-testid=cmdk-list], .cmdk-list"],
];

const SETTINGS_SELECTORS: Array<[string, string]> = [
  ["settings-hub", "[data-testid=settings-hub]"],
  ["settings-panel", "[data-testid=settings-hub-panel], .settings-hub-panel"],
  ["settings-head", ".settings-hub-head"],
  ["settings-close", "[data-testid=settings-hub-close], .settings-hub-close"],
  ["settings-nav", "[data-testid=settings-nav], .settings-nav"],
  ["settings-nav-item", ".settings-nav-item"],
  ["settings-main", "[data-testid=settings-main], .settings-main"],
  ["settings-input", ".settings-input"],
  ["settings-save", ".settings-save"],
  ["settings-secondary", ".settings-secondary"],
];

test.beforeEach(async ({ page }) => {
  await page.addInitScript({ path: MOCK_PATH });
});

async function openBoard(page: Page) {
  await page.setViewportSize({ width: HWND.w, height: HWND.h });
  await page.goto("/");
  await page.addStyleTag({
    content:
      "*,*::before,*::after{transition:none!important;animation:none!important}",
  });
  await page.waitForSelector("[data-testid=desk-board], .board", {
    timeout: 20_000,
  });
  await page.waitForFunction(() => document.fonts.status === "loaded");
}

async function openCmdk(page: Page) {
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

async function capture(
  page: Page,
  pairs: Array<[string, string]>,
): Promise<Box[]> {
  return page.evaluate((list) => {
    const round = (n: number) => Math.round(n * 100) / 100;
    return list.map(([id, selector]) => {
      const el = document.querySelector(selector) as HTMLElement | null;
      if (!el || el.getClientRects().length === 0) {
        return {
          id,
          selector,
          found: false,
          x: 0,
          y: 0,
          w: 0,
          h: 0,
          offsetW: 0,
          offsetH: 0,
          fontSize: "",
          fontWeight: "",
          lineHeight: "",
          padding: "",
          margin: "",
          radius: "",
          bg: "",
          color: "",
          borderWidth: "",
          borderColor: "",
          display: "",
        };
      }
      const r = el.getBoundingClientRect();
      const cs = getComputedStyle(el);
      return {
        id,
        selector,
        found: true,
        x: round(r.x),
        y: round(r.y),
        w: round(r.width),
        h: round(r.height),
        offsetW: el.offsetWidth,
        offsetH: el.offsetHeight,
        fontSize: cs.fontSize,
        fontWeight: cs.fontWeight,
        lineHeight: cs.lineHeight,
        padding: `${cs.paddingTop} ${cs.paddingRight} ${cs.paddingBottom} ${cs.paddingLeft}`,
        margin: `${cs.marginTop} ${cs.marginRight} ${cs.marginBottom} ${cs.marginLeft}`,
        radius: cs.borderTopLeftRadius,
        bg: cs.backgroundColor,
        color: cs.color,
        borderWidth: cs.borderTopWidth,
        borderColor: cs.borderTopColor,
        display: cs.display,
      };
    });
  }, pairs);
}

function merge(into: Box[], more: Box[]) {
  const map = new Map(into.map((b) => [b.id, b]));
  for (const b of more) map.set(b.id, b);
  return [...map.values()];
}

async function seedGeometry(page: Page) {
  await page.waitForSelector(".pane-fences .fence-app .face", {
    timeout: 15_000,
  }).catch(() => undefined);
  await page.evaluate(() => {
    const pins = document.querySelector(".pins");
    if (pins && !pins.querySelector(".pin")) {
      pins.innerHTML = `
        <div class="pin"><div class="repo">agent-farm-cli</div><div class="desc">—</div>
          <div class="meta"><i class="lang-dot"></i>TS ★ 1</div></div>
        <div class="pin"><div class="repo">Base-Boilerplate</div><div class="desc">—</div>
          <div class="meta"><i class="lang-dot"></i>TS ★ 0</div></div>`;
    }
    const grid = document.querySelector(".grid");
    if (grid && grid.children.length === 0) {
      for (let i = 0; i < 7 * 20; i += 1) {
        const c = document.createElement("div");
        c.className = `cell l${i % 5}`;
        grid.appendChild(c);
      }
    }
    if (!document.querySelector(".sys-res-ring")) {
      const host = document.querySelector(".sys-res") ?? document.body;
      const ring = document.createElement("div");
      ring.className = "sys-res-ring";
      host.prepend(ring);
    }
  });
}

test("master CSS 几何契约 → native/ux-css/layout.json", async ({ page }) => {
  await openBoard(page);
  await seedGeometry(page);
  const boardBoxes = await capture(page, BOARD_SELECTORS);

  await openCmdk(page);
  const cmdkBoxes = await capture(page, CMDK_SELECTORS);

  await page
    .getByTestId("cmdk-list")
    .locator(".cmdk-title", { hasText: /^设置$/ })
    .click();
  await expect(page.getByTestId("settings-hub")).toBeVisible();
  const settingsBoxes = await capture(page, SETTINGS_SELECTORS);

  const meta = await page.evaluate(() => {
    const htmlZ = getComputedStyle(document.documentElement).zoom;
    const bodyZ = getComputedStyle(document.body).zoom;
    const face = document.querySelector(
      ".pane-fences .fence-app .face",
    ) as HTMLElement | null;
    const faceW = face ? face.getBoundingClientRect().width : 0;
    return { htmlZ, bodyZ, faceW };
  });

  const tokens = cssTokens();
  const FACE_CSS = tokens["fence.face"] ?? 24;
  const zoomFromFace =
    meta.faceW > 0 ? Math.round((meta.faceW / FACE_CSS) * 10000) / 10000 : null;

  const pinBox = boardBoxes.find((b) => b.id === "pin" && b.found);
  if (pinBox && pinBox.offsetH > 8) tokens["pin.h"] = pinBox.offsetH;
  const sysRing = boardBoxes.find((b) => b.id === "sys-ring" && b.found);
  if (sysRing && sysRing.offsetH > 8) tokens["sys.ring"] = sysRing.offsetH;

  const layout: Layout = {
    source:
      "master desk CSS via Playwright Chromium @ 780×1030 (tauri.conf.json)",
    viewport: { w: HWND.w, h: HWND.h },
    htmlZoom: meta.htmlZ,
    bodyZoom: meta.bodyZ,
    zoomFromFace,
    faceCssPx: FACE_CSS,
    tokens,
    boxes: merge(merge(boardBoxes, cmdkBoxes), settingsBoxes),
  };

  mkdirSync(OUT_DIR, { recursive: true });
  if (UPDATE) {
    writeFileSync(OUT_FILE, JSON.stringify(layout, null, 2) + "\n");
  } else {
    const want = JSON.parse(readFileSync(OUT_FILE, "utf8")) as Layout;
    expect(layout.zoomFromFace, "zoom 从 .face 反推").toBe(want.zoomFromFace);
    const got = Object.fromEntries(layout.boxes.map((b) => [b.id, b]));
    const exp = Object.fromEntries(want.boxes.map((b) => [b.id, b]));
    const drift: string[] = [];
    for (const id of new Set([...Object.keys(got), ...Object.keys(exp)])) {
      const a = got[id];
      const b = exp[id];
      if (!a || !b) {
        drift.push(`${id}: missing`);
        continue;
      }
      for (const k of ["x", "y", "w", "h"] as const) {
        if (Math.abs((a[k] as number) - (b[k] as number)) > 1.5) {
          drift.push(`${id}.${k}: ${b[k]} → ${a[k]}`);
        }
      }
    }
    expect(drift.slice(0, 40).join("\n"), `CSS 几何漂移 ${drift.length} 处`).toBe(
      "",
    );
  }

  const found = layout.boxes.filter((b) => b.found).map((b) => b.id);
  expect(found).toEqual(expect.arrayContaining(["board", "cmdk-panel"]));
  expect(layout.zoomFromFace, "必须能量到 .face 的有效 zoom").toBeGreaterThan(
    1.2,
  );
  expect(layout.tokens["clock.timeFont"]).toBe(24);
  expect(layout.tokens["contrib.gap"]).toBe(1.5);
  expect(layout.tokens["sys.ring"]).toBeGreaterThanOrEqual(48);
  expect(layout.tokens["fence.face"]).toBe(24);
});
