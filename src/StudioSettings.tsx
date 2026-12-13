import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Check,
  Cloud,
  Cpu,
  Eye,
  FolderOpen,
  LoaderCircle,
  Save,
  Settings2,
  ShieldCheck,
} from "lucide-react";
import { api } from "./api";
import type {
  AiConfig,
  AiModel,
  AiSettingsView,
  LocalModelStatus,
} from "./types";

// The built-in offline model. These match the Rust side, which enforces them.
const LOCAL_URL = "http://127.0.0.1:18491/v1";
const LOCAL_MODEL = "qwen3.5-2b";
const gb = (n: number) => (n / 1e9).toFixed(1) + " GB";
const providers = [
  ["local", "On this PC (built-in model)", LOCAL_URL],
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
  base_url: "https://api.vultrinference.com/v1",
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
  const [local, setLocal] = useState<LocalModelStatus | null>(null);
  const isLocal = config.provider === "local";
  // Track the built-in model's download while its panel is showing.
  useEffect(() => {
    if (!isLocal) return;
    let live = true;
    const poll = () =>
      void api
        .localStatus()
        .then((s) => live && setLocal(s))
        .catch(() => undefined);
    poll();
    const timer = setInterval(poll, 800);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [isLocal]);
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
  function chooseProvider(provider: string) {
    let profile: Partial<AiConfig> = {};
    try {
      profile = JSON.parse(
        localStorage.getItem("vision-profile-" + provider) || "{}",
      );
    } catch {
      /* Ignore invalid local preferences. */
    }
    if (provider !== "local")
      localStorage.setItem("last-cloud-provider", provider);
    setConfig((c) => ({
      ...c,
      provider,
      base_url: providers.find((p) => p[0] === provider)?.[2] || "",
      model: provider === "local" ? LOCAL_MODEL : "",
      output_format: provider === "local" ? "schema" : "json",
      ...(provider === "local" ? {} : profile),
      // Slides never leave this PC with the built-in model.
      upload_consent: provider === "local",
    }));
    setSecret("");
    setEditingKey(false);
    setModels([]);
    setStatus("");
  }
  const lastCloud = () => {
    const saved = localStorage.getItem("last-cloud-provider");
    return providers.some((p) => p[0] === saved && saved !== "local")
      ? (saved as string)
      : "vultr";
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
        setStatus(
          config.provider === "local"
            ? "Starting the built-in model and testing it on a generated image. The first start can take a minute…"
            : "Testing image understanding with a generated image…",
        );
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
        Choose where slide scripts are written. Speech and video rendering
        always run on this PC.
      </p>
      <div
        className="engine-choice"
        role="radiogroup"
        aria-label="Where scripts are written"
      >
        <button
          type="button"
          role="radio"
          aria-checked={isLocal}
          className={"engine-card" + (isLocal ? " selected" : "")}
          disabled={busy || locked}
          onClick={() => !isLocal && chooseProvider("local")}
        >
          {isLocal && <Check className="engine-check" size={16} />}
          <Cpu size={22} />
          <strong>On this PC</strong>
          <span>Free · offline · private</span>
          <small>
            No account or API key. Accurate but slow: about 1–3 minutes per
            picture slide.
          </small>
        </button>
        <button
          type="button"
          role="radio"
          aria-checked={!isLocal}
          className={"engine-card" + (!isLocal ? " selected" : "")}
          disabled={busy || locked}
          onClick={() => isLocal && chooseProvider(lastCloud())}
        >
          {!isLocal && <Check className="engine-check" size={16} />}
          <Cloud size={22} />
          <strong>Cloud AI provider</strong>
          <span>Fastest · best quality</span>
          <small>Uses your own API key. Slides are sent to the provider.</small>
        </button>
      </div>
      <div className={"settings-state " + (verified ? "verified" : "")}>
        <Eye size={17} />
        <span>
          {verified
            ? isLocal
              ? "Built-in local model · verified, runs offline"
              : "Saved setup · vision verified"
            : isLocal
              ? local?.model_ready
                ? "Built-in local model · verification needed"
                : "Built-in local model · download needed"
              : keySaved
                ? "API key saved · model verification needed"
                : "One-time provider setup"}
        </span>
      </div>
      {isLocal ? (
        <div className="local-model">
          <p className="field-hint">
            Runs the Qwen3.5 2B vision model on this PC. No account, API key or
            extra software is needed, and slide content never leaves your
            computer. Slides with speaker notes use your notes instantly; other
            slides take about 1–3 minutes each on a typical laptop. For speed,
            choose a cloud provider instead.
          </p>
          {!local ? (
            <small className="field-hint">Checking…</small>
          ) : !local.engine_ready ? (
            <div className="info-box" role="alert">
              The bundled local engine is missing from this build. Run{" "}
              <code>npm run prepare:runtime</code> and rebuild.
            </div>
          ) : local.model_ready ? (
            <div className="info-box" role="status">
              <Check size={14} /> Model downloaded and verified (
              {gb(local.total)}).
            </div>
          ) : local.downloading ? (
            <>
              <progress value={local.downloaded} max={local.total} />
              <small className="field-hint">
                Downloading the model… {gb(local.downloaded)} of{" "}
                {gb(local.total)}. You can keep using the app; an interrupted
                download resumes.
              </small>
              <button
                className="secondary full"
                onClick={() => void api.localCancel()}
              >
                Cancel download
              </button>
            </>
          ) : (
            <>
              <button
                className="secondary full"
                disabled={busy || locked}
                onClick={() => {
                  onError("");
                  void api
                    .localDownload()
                    .then(() => api.localStatus().then(setLocal))
                    .catch((e) => onError(String(e)));
                }}
              >
                Download the model ({gb(local.total)}, one time)
              </button>
              <small className="field-hint">
                Verified with SHA-256 after download. Works offline afterwards.
              </small>
            </>
          )}
          {local?.error && (
            <div className="info-box" role="alert">
              {local.error}
            </div>
          )}
        </div>
      ) : (
        <>
          <label>
            Cloud provider
            <select
              value={config.provider}
              disabled={busy || locked}
              onChange={(e) => chooseProvider(e.target.value)}
            >
              {providers
                .filter(([id]) => id !== "local")
                .map(([id, label]) => (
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
              endpoints require HTTPS; localhost HTTP is supported. Keys are
              stored separately for each endpoint.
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
                <button
                  className="text-button"
                  onClick={() => setEditingKey(true)}
                >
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
            Models declared text-only are excluded. Models with unknown
            capabilities must pass the image test. Provider API charges apply to
            tests and slide analysis.
          </small>
          <label className="consent">
            <input
              type="checkbox"
              checked={config.upload_consent}
              disabled={busy || locked}
              onChange={(e) => update({ upload_consent: e.target.checked })}
            />
            <span>
              Allow slide screenshots, extracted text, speaker notes and
              narration to be sent to this configured provider when I generate a
              video. Remember this choice.
            </span>
          </label>
        </>
      )}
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
          disabled={
            busy ||
            locked ||
            !config.model ||
            !config.base_url ||
            (isLocal && !local?.model_ready)
          }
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
