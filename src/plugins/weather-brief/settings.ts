import type { SettingsContribution } from "../../host/settings/types";
import {
  notifySettingsChanged,
  pluginStorageGet,
  pluginStorageSet,
} from "../../host/settings/io";

export const WEATHER_CONFIG_KEY = "config";
export const DEFAULT_CITY = "Shanghai";

type WeatherConfig = { city: string };

export async function loadWeatherCity(): Promise<string> {
  const stored = await pluginStorageGet<WeatherConfig>(
    "weather-brief",
    WEATHER_CONFIG_KEY,
  );
  return stored?.city?.trim() || DEFAULT_CITY;
}

export async function saveWeatherCity(city: string): Promise<void> {
  const next = city.trim() || DEFAULT_CITY;
  await pluginStorageSet("weather-brief", WEATHER_CONFIG_KEY, { city: next });
  notifySettingsChanged("weather-brief");
}

export const settingsContribution: SettingsContribution = {
  pluginId: "weather-brief",
  title: "天气",
  fields: [
    {
      type: "string",
      id: "city",
      label: "城市",
      placeholder: DEFAULT_CITY,
      get: () => loadWeatherCity(),
      set: (value) => saveWeatherCity(value),
    },
  ],
};
