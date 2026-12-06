import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Check,
  Eye,
  FolderOpen,
  LoaderCircle,
  Save,
  Settings2,
  ShieldCheck,
} from "lucide-react";
import { api } from "./api";
import type { AiConfig, AiModel, AiSettingsView } from "./types";

const providers = [
  ["vultr", "Vultr Inference", "https://api.vultrinference.com/v1"],
  ["openai", "OpenAI", "https://api.openai.com/v1"],
  [
    "gemini",
    "Google Gemini",
    "https://generativelanguage.googleapis.com/v1beta",
  ],
  ["fireworks", "Fireworks AI", "https://api.fireworks.ai/inference/v1"],
  ["openrouter", "OpenRouter", "https://openrouter.ai/api/v1"],
  ["together", "Together AI", "https://api.together.ai/v1"],
  ["anthropic", "Anthropic Claude", "https://api.anthropic.com/v1"],
  ["custom", "OpenAI-compatible provider", ""],
];
const defaults: AiConfig = {
  provider: "vultr",
  base_url: providers[0][2],
  model: "",
  output_format: "json",
  upload_consent: false,
  output_dir: "",
  replace_existing: false,
};
export default function StudioSettings({
  initial,
  onSaved,
  onError,
  locked,
}: {
  initial: AiSettingsView | null;
  onSaved: (v: AiSettingsView) => void;
  onError: (s: string) => void;
  locked: boolean;
}) {
  const [config, setConfig] = useState<AiConfig>(initial?.config || defaults);
  const [view, setView] = useState(initial);
  const [secret, setSecret] = useState("");
  const [models, setModels] = useState<AiModel[]>([]);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [editingKey, setEditingKey] = useState(false);
  useEffect(() => {
    if (!initial)
      void api
        .aiSettings()
        .then((v) => {
          setConfig(v.config);
          setView(v);
          onSaved(v);
        })
        .catch((e) => onError(String(e)));
  }, []);
  const update = (patch: Partial<AiConfig>) => {
    setConfig((c) => ({ ...c, ...patch }));
    setStatus("");
  };
  const same =
    !!view &&
    ["provider", "base_url", "model"].every(
      (k) => config[k as keyof AiConfig] === view.config[k as keyof AiConfig],
    ) &&
    !secret;
  const verified = same && view?.vision_verified;
  const keySaved =
    !!view?.key_saved &&
    config.provider === view.config.provider &&
    config.base_url === view.config.base_url;
  async function save(test = false) {
    setBusy(true);
    onError("");
    try {
      const saved = await api.saveAiSettings(config, secret);
      setSecret("");
      setEditingKey(false);
      setView(saved);
      setConfig(saved.config);
      onSaved(saved);
      localStorage.setItem(
        "vision-profile-" + config.provider,
        JSON.stringify({
          base_url: config.base_url,
          model: config.model,
          output_format: config.output_format,
        }),
      );
      if (test || (saved.key_saved && !saved.vision_verified)) {
        setStatus("Testing image understanding with a generated image…");
        const checked = await api.testVision();
        setView(checked);
        onSaved(checked);
        setStatus(checked.readiness_message);
      } else setStatus(saved.readiness_message);
    } catch (e) {
      setStatus("");
      onError(String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <span className="modal-icon">
        <Settings2 />
      </span>
      <div className="eyebrow">SET ONCE · REUSED FOR EVERY PROJECT</div>
      <h2>Studio settings</h2>
      <p>
        Choose a vision-capable model. The app reads slide text first and adds a
        screenshot for images, diagrams or unreadable content. Speech and video
        rendering run locally.
      </p>
      <div className={"settings-state " + (verified ? "verified" : "")}>
        <Eye size={17} />
        <span>
          {verified
            ? "Saved setup · vision verified"
            : keySaved
              ? "API key saved · model verification needed"
              : "One-time provider setup"}
        </span>
      </div>
      <label>
        AI provider
        <select
          value={config.provider}
          disabled={busy || locked}
          onChange={(e) => {
            const provider = e.target.value;
            let profile: Partial<AiConfig> = {};
            try {
              profile = JSON.parse(
                localStorage.getItem("vision-profile-" + provider) || "{}",
              );
            } catch {
              /* Ignore invalid local preferences. */
            }
            setConfig((c) => ({
              ...c,
              provider,
              base_url: providers.find((p) => p[0] === provider)?.[2] || "",
              model: "",
              output_format: "json",
              ...profile,
              upload_consent: false,
            }));
            setSecret("");
            setEditingKey(false);
            setModels([]);
            setStatus("");
          }}
        >
          {providers.map(([id, label]) => (
            <option key={id} value={id}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <label>
        API base URL
        <input
          value={config.base_url}
          disabled={config.provider !== "custom" || busy || locked}
          onChange={(e) => {
            update({ base_url: e.target.value, upload_consent: false });
            setSecret("");
            setModels([]);
          }}
          placeholder="https://your-provider.example/v1"
        />
      </label>
      {config.provider === "custom" && (
        <small className="field-hint">
          OpenAI-compatible Chat Completions with image_url support. Remote
          endpoints require HTTPS; localhost HTTP is supported. Keys are stored
          separately for each endpoint.
        </small>
      )}
      <label>
        API key{" "}
        <span>
          {keySaved
            ? "Saved in Windows Credential Manager"
            : "Leave blank to reuse a stored key for this provider"}
        </span>
        {keySaved && !editingKey ? (
          <div className="saved-key">
            <ShieldCheck size={17} />
            <span>
              API key saved securely. It will be reused automatically.
            </span>
            <button className="text-button" onClick={() => setEditingKey(true)}>
              Change key
            </button>
          </div>
        ) : (
          <input
            type="password"
            autoComplete="off"
            value={secret}
            disabled={busy || locked}
            onChange={(e) => setSecret(e.target.value)}
            placeholder="Paste a key, or leave blank to keep the saved key"
          />
        )}
      </label>
      <label>
        Vision model ID
        <input
          value={config.model}
          list="vision-model-options"
          disabled={busy || locked}
          onChange={(e) => update({ model: e.target.value })}
          placeholder={
            config.provider === "fireworks"
              ? "accounts/fireworks/models/…"
              : "Enter a vision model ID or load models"
          }
        />
        <datalist id="vision-model-options">
          {models.map((m) => (
            <option key={m.id} value={m.id}>
              {m.vision ? "Image input supported" : "Vision test required"}
            </option>
          ))}
        </datalist>
      </label>
      <button
        className="secondary full"
        disabled={busy || locked}
        onClick={() => {
          setBusy(true);
          onError("");
          void api
            .visionModels(config, secret)
            .then((rows) => {
              setModels(rows);
              setStatus(
                `${rows.length} models loaded. Pick a vision model in the Model ID field, then test it.`,
              );
            })
            .catch((e) => onError(String(e)))
            .finally(() => setBusy(false));
        }}
      >
        Load models
      </button>
      <small className="field-hint">
        Models declared text-only are excluded. Models with unknown capabilities
        must pass the image test. Provider API charges apply to tests and slide
        analysis.
      </small>
      <label className="consent">
        <input
          type="checkbox"
          checked={config.upload_consent}
          disabled={busy || locked}
          onChange={(e) => update({ upload_consent: e.target.checked })}
        />
        <span>
          Allow slide screenshots, extracted text, speaker notes and narration
          to be sent to this configured provider when I generate a video.
          Remember this choice.
        </span>
      </label>
      <details className="settings-advanced">
        <summary>Output and advanced settings</summary>
        <label>
          Video output folder
          <input
            value={config.output_dir}
            disabled={busy || locked}
            onChange={(e) => update({ output_dir: e.target.value })}
            placeholder="Default: exports folder inside each project"
          />
        </label>
        <button
          className="secondary full"
          disabled={busy || locked}
          onClick={() =>
            void open({ directory: true, multiple: false })
              .then((path) => {
                if (typeof path === "string") update({ output_dir: path });
              })
              .catch((e) => onError(String(e)))
          }
        >
          <FolderOpen size={14} />
          Choose output folder
        </button>
        <label>
          JSON output mode
          <select
            value={config.output_format}
            disabled={busy || locked}
            onChange={(e) => update({ output_format: e.target.value })}
          >
            <option value="json">JSON mode (broad compatibility)</option>
            <option value="schema">Strict JSON schema</option>
            <option value="prompt">Prompt only (legacy endpoints)</option>
          </select>
        </label>
        <label className="consent">
          <input
            type="checkbox"
            checked={config.replace_existing}
            disabled={busy || locked}
            onChange={(e) => update({ replace_existing: e.target.checked })}
          />
          <span>
            Regenerate existing narration each time. Leave off to preserve
            manual scripts and reuse completed vision drafts. A project backup
            is saved before changes.
          </span>
        </label>
      </details>
      {status && (
        <div className="info-box" role="status">
          {status}
        </div>
      )}
      <div className="settings-actions">
        <button
          className="primary full"
          disabled={busy || locked || !config.model || !config.base_url}
          onClick={() => void save()}
        >
          {busy ? (
            <LoaderCircle className="spin" size={16} />
          ) : (
            <Eye size={16} />
          )}
          Save settings
        </button>
      </div>
      {verified && config.upload_consent && (
        <small className="field-hint">
          <Check size={12} /> Ready. These settings will be used automatically
          for future projects.
        </small>
      )}
    </>
  );
}
