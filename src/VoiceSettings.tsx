import { useEffect, useState } from "react";
import { AudioLines, Check, LoaderCircle, Save } from "lucide-react";
import type { Settings } from "./types";

const voices = [
  "Bella",
  "Jasper",
  "Luna",
  "Bruno",
  "Rosie",
  "Hugo",
  "Kiki",
  "Leo",
];
export default function VoiceSettings({
  initial,
  projectOpen,
  locked,
  dirty,
  modelReady,
  onSave,
}: {
  initial: Settings;
  projectOpen: boolean;
  locked: boolean;
  dirty: boolean;
  modelReady: boolean;
  onSave: (settings: Settings) => Promise<void>;
}) {
  const [values, setValues] = useState(initial);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    setValues(initial);
  }, [initial]);
  const disabled = locked || dirty || saving;
  const change = (patch: Partial<Settings>) => {
    setValues((v) => ({ ...v, ...patch }));
    setStatus("");
    setError("");
  };
  return (
    <>
      <span className="modal-icon">
        <AudioLines />
      </span>
      <div className="eyebrow">NARRATION & OUTPUT</div>
      <h2>Voice & video</h2>
      <p>
        {projectOpen
          ? "Apply these choices to this project and use them as defaults for new projects."
          : "Choose the defaults used automatically for new projects. Existing projects keep their saved choices."}
      </p>
      <div className="settings-form-grid">
        <label>
          Voice
          <select
            value={values.voice}
            disabled={disabled}
            onChange={(e) => change({ voice: e.target.value })}
          >
            {voices.map((voice) => (
              <option key={voice}>{voice}</option>
            ))}
          </select>
        </label>
        <label>
          Resolution
          <select
            value={values.height}
            disabled={disabled}
            onChange={(e) => change({ height: Number(e.target.value) })}
          >
            <option value={1080}>1080p · 1920 × 1080</option>
            <option value={720}>720p · 1280 × 720</option>
          </select>
        </label>
      </div>
      <label>
        Speaking speed <span>{values.speed.toFixed(2)}×</span>
        <input
          type="range"
          min="0.5"
          max="2"
          step="0.05"
          value={values.speed}
          disabled={disabled}
          onChange={(e) => change({ speed: Number(e.target.value) })}
        />
      </label>
      <label className="toggle-row">
        Burn in captions & export SRT
        <input
          type="checkbox"
          checked={values.captions}
          disabled={disabled}
          onChange={(e) => change({ captions: e.target.checked })}
        />
      </label>
      <div className="info-box">
        {dirty
          ? "Save your narration edits before changing voice or video settings."
          : "Changing voice or speed regenerates the voiceover next time. Your script and slides stay saved."}
      </div>
      <div className="model-state">
        <span className="status-dot" />
        {modelReady
          ? "KittenTTS Mini 0.8 · ready on this device"
          : "Voice model unavailable · check Local resources"}
      </div>
      {error && (
        <div className="settings-error" role="alert">
          {error}
        </div>
      )}
      {status && (
        <div className="info-box" role="status">
          <Check size={15} />
          {status}
        </div>
      )}
      <button
        className="primary full"
        disabled={disabled}
        onClick={() => {
          setSaving(true);
          setError("");
          void onSave(values)
            .then(() => setStatus("Voice and video settings saved."))
            .catch((e) => setError(String(e)))
            .finally(() => setSaving(false));
        }}
      >
        {saving ? (
          <LoaderCircle className="spin" size={16} />
        ) : (
          <Save size={16} />
        )}
        Save voice & video settings
      </button>
    </>
  );
}
