export type SettingsStatusMessage = {
  ok: boolean;
  text: string;
};

export type SettingsStringField = {
  type: "string";
  id: string;
  label: string;
  placeholder?: string;
  get: () => Promise<string>;
  set: (value: string) => Promise<void>;
};

export type SettingsSecretField = {
  type: "secret";
  id: string;
  label: string;
  placeholder?: string;
  /** UI 只显示已配置/未配置，永不回显明文 */
  configured: () => Promise<boolean>;
  /** 可选：来源说明（如「已写入 desk」「目前走 gh auth」） */
  detail?: () => Promise<string | null>;
  set: (value: string) => Promise<void>;
  /** 把现有可用 token 收进口径（写入 desk / 本机配置文件） */
  adopt?: () => Promise<void>;
  adoptLabel?: string;
};

export type SettingsStatusField = {
  type: "status";
  id: string;
  label: string;
  message: () => Promise<SettingsStatusMessage>;
};

export type SettingsField =
  | SettingsStringField
  | SettingsSecretField
  | SettingsStatusField;

export type SettingsContribution = {
  pluginId: string;
  title: string;
  fields: SettingsField[];
};
