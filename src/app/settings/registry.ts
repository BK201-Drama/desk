import { settingsContribution as github } from "../../plugins/github/settings";
import { settingsContribution as multica } from "../../plugins/multica/settings";
import { settingsContribution as stock } from "../../plugins/stock/settings";
import { settingsContribution as weather } from "../../plugins/weather-brief/settings";
import type { SettingsContribution } from "../../host/settings/types";

/** 首批贡献静态注册；新插件加一行 import + 推进数组。 */
export const SETTINGS_CONTRIBUTIONS: SettingsContribution[] = [
  github,
  stock,
  weather,
  multica,
];

export function listSettingsContributions(): SettingsContribution[] {
  return SETTINGS_CONTRIBUTIONS;
}

export function findSettingsContribution(
  pluginId: string,
): SettingsContribution | undefined {
  return SETTINGS_CONTRIBUTIONS.find((c) => c.pluginId === pluginId);
}
