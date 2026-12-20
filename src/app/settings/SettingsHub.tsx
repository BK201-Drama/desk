import { useCallback, useEffect, useMemo, useState } from "react";
import type {
  SettingsContribution,
  SettingsField,
  SettingsSecretField,
  SettingsStringField,
} from "../../host/settings/types";
import { listSettingsContributions } from "./registry";
import "./settings.css";

type Props = {
  open: boolean;
  initialPluginId?: string | null;
  onClose: () => void;
};

function SecretEditor({ field }: { field: SettingsSecretField }) {
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [configured, setConfigured] = useState<boolean | null>(null);
  const [detail, setDetail] = useState<string | null>(null);

  const load = useCallback(async () => {
    setErr(null);
    try {
      setConfigured(await field.configured());
      setDetail(field.detail ? await field.detail() : null);
      setText("");
    } catch (e) {
      setErr(String(e));
    }
  }, [field]);

  useEffect(() => {
    setMsg(null);
    void load();
  }, [load]);

  const save = async () => {
    setBusy(true);
    setErr(null);
    setMsg(null);
    try {
      const v = text.trim();
      if (!v) throw new Error("请先粘贴 token");
      await field.set(v);
      setText("");
      await load();
      setMsg("已保存");
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const adopt = async () => {
    if (!field.adopt) return;
    setBusy(true);
    setErr(null);
    setMsg(null);
    try {
      await field.adopt();
      await load();
      setMsg("已收进设置");
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="settings-field" data-testid={`settings-field-${field.id}`}>
      <div className="settings-field-label">{field.label}</div>
      <p className="settings-hint">
        {configured == null
          ? "检测中…"
          : configured
            ? "状态：已配置（不显示明文）"
            : "状态：未配置"}
      </p>
      {detail ? <p className="settings-hint">{detail}</p> : null}
      <input
        className="settings-input"
        type="password"
        autoComplete="off"
        spellCheck={false}
        placeholder={field.placeholder}
        value={text}
        data-testid={`settings-input-${field.id}`}
        onChange={(e) => setText(e.target.value)}
      />
      <div className="settings-actions">
        <button
          type="button"
          className="settings-save"
          disabled={busy}
          data-testid={`settings-save-${field.id}`}
          onClick={() => void save()}
        >
          {busy ? "…" : "保存"}
        </button>
        {field.adopt ? (
          <button
            type="button"
            className="settings-secondary"
            disabled={busy}
            data-testid={`settings-adopt-${field.id}`}
            onClick={() => void adopt()}
          >
            {field.adoptLabel ?? "导入现有 Token"}
          </button>
        ) : null}
      </div>
      {msg ? <p className="settings-msg is-ok">{msg}</p> : null}
      {err ? <p className="settings-msg is-bad">{err}</p> : null}
    </div>
  );
}

function StatusEditor({ field }: { field: Extract<SettingsField, { type: "status" }> }) {
  const [statusOk, setStatusOk] = useState<boolean | null>(null);
  const [statusText, setStatusText] = useState("");
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const st = await field.message();
        if (cancelled) return;
        setStatusOk(st.ok);
        setStatusText(st.text);
      } catch (e) {
        if (cancelled) return;
        setErr(String(e));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [field]);

  return (
    <div className="settings-field" data-testid={`settings-field-${field.id}`}>
      <div className="settings-field-label">{field.label}</div>
      <p
        className={`settings-status${statusOk ? " is-ok" : " is-bad"}`}
        data-testid="settings-status"
      >
        {err ?? (statusText || "检测中…")}
      </p>
    </div>
  );
}

/** 同一页的 string 字段共用一个「保存」——股票三格一次写入。 */
function StringGroupEditor({ fields }: { fields: SettingsStringField[] }) {
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [values, setValues] = useState<Record<string, string>>({});

  const load = useCallback(async () => {
    setErr(null);
    const next: Record<string, string> = {};
    for (const f of fields) {
      next[f.id] = await f.get();
    }
    setValues(next);
  }, [fields]);

  useEffect(() => {
    setMsg(null);
    void load().catch((e) => setErr(String(e)));
  }, [load]);

  const save = async () => {
    setBusy(true);
    setErr(null);
    setMsg(null);
    try {
      for (const f of fields) {
        await f.set(values[f.id] ?? "");
      }
      await load();
      setMsg("已保存");
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="settings-string-group" data-testid="settings-string-group">
      {fields.map((f) => (
        <div
          key={f.id}
          className="settings-field"
          data-testid={`settings-field-${f.id}`}
        >
          <div className="settings-field-label">{f.label}</div>
          <input
            className="settings-input"
            type="text"
            autoComplete="off"
            spellCheck={false}
            placeholder={f.placeholder}
            value={values[f.id] ?? ""}
            data-testid={`settings-input-${f.id}`}
            onChange={(e) =>
              setValues((prev) => ({ ...prev, [f.id]: e.target.value }))
            }
          />
        </div>
      ))}
      <button
        type="button"
        className="settings-save"
        disabled={busy}
        data-testid="settings-save-strings"
        onClick={() => void save()}
      >
        {busy ? "保存中…" : "保存"}
      </button>
      {msg ? <p className="settings-msg is-ok">{msg}</p> : null}
      {err ? <p className="settings-msg is-bad">{err}</p> : null}
    </div>
  );
}

function ContributionBody({ contribution }: { contribution: SettingsContribution }) {
  const strings = useMemo(
    () => contribution.fields.filter((f): f is SettingsStringField => f.type === "string"),
    [contribution.fields],
  );
  const secrets = useMemo(
    () =>
      contribution.fields.filter((f): f is SettingsSecretField => f.type === "secret"),
    [contribution.fields],
  );
  const statuses = useMemo(
    () => contribution.fields.filter((f) => f.type === "status"),
    [contribution.fields],
  );

  return (
    <>
      {statuses.map((f) => (
        <StatusEditor key={f.id} field={f} />
      ))}
      {secrets.map((f) => (
        <SecretEditor key={f.id} field={f} />
      ))}
      {strings.length > 0 ? <StringGroupEditor fields={strings} /> : null}
    </>
  );
}

export function SettingsHub({ open, initialPluginId, onClose }: Props) {
  const contributions = listSettingsContributions();
  const [activeId, setActiveId] = useState(
    () => initialPluginId || contributions[0]?.pluginId || "",
  );

  useEffect(() => {
    if (!open) return;
    if (initialPluginId) setActiveId(initialPluginId);
  }, [open, initialPluginId]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    document.addEventListener("keydown", onKey, true);
    return () => document.removeEventListener("keydown", onKey, true);
  }, [open, onClose]);

  if (!open) return null;

  const active: SettingsContribution | undefined =
    contributions.find((c) => c.pluginId === activeId) ?? contributions[0];

  return (
    <div className="settings-hub" data-testid="settings-hub">
      <div
        className="settings-hub-backdrop"
        data-testid="settings-hub-backdrop"
        onClick={onClose}
      />
      <div
        className="settings-hub-panel"
        role="dialog"
        aria-label="设置"
        data-testid="settings-hub-panel"
      >
        <div className="settings-hub-head">
          <span className="settings-hub-title">设置</span>
          <button
            type="button"
            className="settings-hub-close"
            data-testid="settings-hub-close"
            onClick={onClose}
          >
            关闭
          </button>
        </div>
        <div className="settings-hub-body">
          <nav className="settings-nav" data-testid="settings-nav">
            {contributions.map((c) => (
              <button
                key={c.pluginId}
                type="button"
                className={`settings-nav-item${
                  c.pluginId === active?.pluginId ? " is-active" : ""
                }`}
                data-testid={`settings-nav-${c.pluginId}`}
                onClick={() => setActiveId(c.pluginId)}
              >
                {c.title}
              </button>
            ))}
          </nav>
          <div className="settings-main" data-testid="settings-main">
            {active ? (
              <>
                <h2 className="settings-section-title">{active.title}</h2>
                <ContributionBody contribution={active} />
              </>
            ) : (
              <p className="settings-hint">暂无可配置项</p>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
