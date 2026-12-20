import type { SettingsContribution } from "../../host/settings/types";
import {
  multicaConfigStatus,
  multicaTokenConfigured,
  notifySettingsChanged,
  setMulticaToken,
} from "../../host/settings/io";

export const settingsContribution: SettingsContribution = {
  pluginId: "multica",
  title: "Multica",
  fields: [
    {
      type: "status",
      id: "config",
      label: "本机 Multica 配置",
      message: async () => {
        try {
          return await multicaConfigStatus();
        } catch (e) {
          return {
            ok: false,
            text: `无法检测：${String(e)}`,
          };
        }
      },
    },
    {
      type: "secret",
      id: "token",
      label: "API Token",
      placeholder: "粘贴 Multica token",
      configured: () => multicaTokenConfigured(),
      detail: async () =>
        (await multicaTokenConfigured())
          ? "写入目标：~/.multica/config.json（与 Multica 应用共用）"
          : "未配置；保存后会写入 ~/.multica/config.json",
      set: async (value) => {
        await setMulticaToken(value);
        notifySettingsChanged("multica");
      },
    },
  ],
};
