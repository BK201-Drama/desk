import { invoke } from "@tauri-apps/api/core";
import { emit } from "../events";

/** 设置中心读写走 Tauri 直调（与 `makeStorage` 同层），不经单个插件 HostContext.invoke。 */

export async function pluginStorageGet<T = unknown>(
  pluginId: string,
  key: string,
): Promise<T | null> {
  return invoke<T | null>("plugin_storage_get", { pluginId, key });
}

export async function pluginStorageSet(
  pluginId: string,
  key: string,
  value: unknown,
): Promise<void> {
  await invoke("plugin_storage_set", { pluginId, key, value });
}

export async function setGithubToken(token: string): Promise<void> {
  await invoke("github_set_token", { token });
}

export type GithubTokenStatus = {
  configured: boolean;
  source: "file" | "env" | "gh" | null;
  in_settings_file: boolean;
};

export async function githubTokenStatus(): Promise<GithubTokenStatus> {
  const raw = await invoke<{
    configured: boolean;
    source: string | null;
    in_settings_file: boolean;
  }>("github_token_status");
  const source =
    raw.source === "file" || raw.source === "env" || raw.source === "gh"
      ? raw.source
      : null;
  return {
    configured: raw.configured,
    source,
    in_settings_file: raw.in_settings_file,
  };
}

export async function githubAdoptCurrentToken(): Promise<GithubTokenStatus> {
  const raw = await invoke<{
    configured: boolean;
    source: string | null;
    in_settings_file: boolean;
  }>("github_adopt_current_token");
  const source =
    raw.source === "file" || raw.source === "env" || raw.source === "gh"
      ? raw.source
      : null;
  return {
    configured: raw.configured,
    source,
    in_settings_file: raw.in_settings_file,
  };
}

export type MulticaConfigStatus = {
  ok: boolean;
  text: string;
};

export async function multicaConfigStatus(): Promise<MulticaConfigStatus> {
  return invoke<MulticaConfigStatus>("multica_config_status");
}

export async function multicaTokenConfigured(): Promise<boolean> {
  const st = await invoke<{ configured: boolean }>("multica_token_status");
  return Boolean(st.configured);
}

export async function setMulticaToken(token: string): Promise<void> {
  await invoke("multica_set_token", { token });
}

export function notifySettingsChanged(pluginId: string): void {
  emit("settings:changed", { pluginId }, "settings");
}
