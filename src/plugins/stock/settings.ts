import type { SettingsContribution } from "../../host/settings/types";
import {
  STOCK_SLOT_COUNT,
  loadStockCodeSlot,
  saveStockCodeSlot,
} from "./codes";

const SLOT_LABELS = ["股票代码 1", "股票代码 2", "股票代码 3"] as const;
const SLOT_HINTS = [
  "例：1.518880（沪市）",
  "例：0.000066（深市）",
  "例：1.605378",
] as const;

export const settingsContribution: SettingsContribution = {
  pluginId: "stock",
  title: "股票",
  fields: Array.from({ length: STOCK_SLOT_COUNT }, (_, i) => ({
    type: "string" as const,
    id: `code${i + 1}`,
    label: SLOT_LABELS[i] ?? `股票代码 ${i + 1}`,
    placeholder: SLOT_HINTS[i],
    get: () => loadStockCodeSlot(i),
    set: (value: string) => saveStockCodeSlot(i, value),
  })),
};
