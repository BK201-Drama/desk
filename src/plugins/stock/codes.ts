import { DEFAULT_CODES } from "./model";
import {
  notifySettingsChanged,
  pluginStorageGet,
  pluginStorageSet,
} from "../../host/settings/io";

export const STOCK_CODES_KEY = "codes";
export const STOCK_SLOT_COUNT = 3;

export type StockCodesConfig = { codes: string[] };

export function normalizeCodes(raw: unknown): string[] {
  if (!raw || typeof raw !== "object") return [];
  const codes = (raw as StockCodesConfig).codes;
  if (!Array.isArray(codes)) return [];
  return codes.map((c) => String(c).trim()).filter((c) => c.length > 0);
}

/** 固定 3 格：有存储用存储，否则出厂默认；不足补空串，超出截断。 */
export function padStockCodes(codes: string[]): string[] {
  const next = codes.map((c) => c.trim());
  while (next.length < STOCK_SLOT_COUNT) next.push("");
  return next.slice(0, STOCK_SLOT_COUNT);
}

export async function loadStockCodes(): Promise<string[]> {
  const stored = await pluginStorageGet<StockCodesConfig>(
    "stock",
    STOCK_CODES_KEY,
  );
  const codes = normalizeCodes(stored);
  if (codes.length > 0) return padStockCodes(codes);
  return padStockCodes([...DEFAULT_CODES]);
}

/** 报价用：去掉空槽 */
export async function loadStockCodesForQuotes(): Promise<string[]> {
  return (await loadStockCodes()).filter((c) => c.length > 0);
}

export async function loadStockCodeSlot(index: number): Promise<string> {
  const codes = await loadStockCodes();
  return codes[index] ?? "";
}

export async function saveStockCodes(codes: string[]): Promise<void> {
  const next = padStockCodes(codes);
  await pluginStorageSet("stock", STOCK_CODES_KEY, { codes: next });
  notifySettingsChanged("stock");
}

export async function saveStockCodeSlot(
  index: number,
  value: string,
): Promise<void> {
  if (index < 0 || index >= STOCK_SLOT_COUNT) {
    throw new Error(`股票槽位越界: ${index}`);
  }
  const codes = await loadStockCodes();
  codes[index] = value.trim();
  await saveStockCodes(codes);
}
