import type { SettingsContribution } from "../../host/settings/types";
import {
  githubAdoptCurrentToken,
  githubTokenStatus,
  notifySettingsChanged,
  setGithubToken,
} from "../../host/settings/io";

function sourceLabel(source: "file" | "env" | "gh" | null): string {
  if (source === "file") return "来源：desk 设置文件（github.json）";
  if (source === "env") return "来源：环境变量 GH_TOKEN / GITHUB_TOKEN（尚未写入设置文件）";
  if (source === "gh") return "来源：gh auth（尚未写入设置文件）";
  return "尚未检测到可用 Token";
}

export const settingsContribution: SettingsContribution = {
  pluginId: "github",
  title: "GitHub",
  fields: [
    {
      type: "secret",
      id: "token",
      label: "Personal Access Token",
      placeholder: "ghp_… 或 github_pat_…",
      configured: async () => (await githubTokenStatus()).configured,
      detail: async () => {
        const st = await githubTokenStatus();
        return sourceLabel(st.source);
      },
      set: async (value) => {
        await setGithubToken(value);
        notifySettingsChanged("github");
      },
      adopt: async () => {
        await githubAdoptCurrentToken();
        notifySettingsChanged("github");
      },
      adoptLabel: "把现有 Token 收进设置",
    },
  ],
};
