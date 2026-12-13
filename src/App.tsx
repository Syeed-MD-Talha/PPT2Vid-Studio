import React, { useEffect, useRef, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { Player, type PlayerRef } from "@remotion/player";
import { Studio } from "../video-worker/src/compositions/Studio";
import {
  ArrowLeft,
  ArrowUpRight,
  AudioLines,
  Check,
  ChevronDown,
  ChevronRight,
  Clapperboard,
  FileInput,
  Film,
  FolderOpen,
  HardDrive,
  Layers3,
  LoaderCircle,
  Mic2,
  MonitorPlay,
  Plus,
  Settings as SettingsIcon,
  ShieldCheck,
  Sparkles,
  Subtitles,
  Upload,
  Volume2,
  X,
  Download,
  TriangleAlert,
  Play,
  Save,
  KeyRound,
  RefreshCw,
  Trash2,
  RotateCcw,
} from "lucide-react";
import { api, asset, desktop } from "./api";
import ConverterPanel from "./ConverterPanel";
import RevealEditor from "./RevealEditor";
import StudioSettings from "./StudioSettings";
import VoiceSettings from "./VoiceSettings";
import { progressLabel } from "./progress";
import type {
  Project,
  Summary,
  Job,
  Diagnostics,
  CompiledTimeline,
  AiSettingsView,
} from "./types";
const time = (seconds: number) =>
  `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;
export default function App() {
  const [projects, setProjects] = useState<Summary[]>([]),
    [project, setProject] = useState<Project | null>(null),
    [root, setRoot] = useState(""),
    [selected, setSelected] = useState(0),
    [tab, setTab] = useState("narration"),
    [script, setScript] = useState(""),
    [effect, setEffect] = useState("fade"),
    [dirty, setDirty] = useState(false);
  const [job, setJob] = useState<Job | null>(null),
    [jobId, setJobId] = useState<string | null>(null),
    [error, setError] = useState(""),
    [notice, setNotice] = useState(""),
    [diag, setDiag] = useState<Diagnostics | null>(null),
    [timeline, setTimeline] = useState<CompiledTimeline | null>(null),
    [modal, setModal] = useState<string | null>(null),
    [name, setName] = useState(""),
    [aiSettings, setAiSettings] = useState<AiSettingsView | null>(null),
    [busy, setBusy] = useState(false),
    [frame, setFrame] = useState(0);
  const player = useRef<PlayerRef>(null);
  const [deleteTarget, setDeleteTarget] = useState<{
    id: string;
    title: string;
  } | null>(null);
  const [trashed, setTrashed] = useState<Summary[]>([]);
  const [elapsed, setElapsed] = useState(0);
  const [settingsSection, setSettingsSection] = useState("provider");
  const [preferences, setPreferences] = useState<Project["settings"] | null>(
    null,
  );
  const aiReady =
    !!aiSettings?.key_saved &&
    aiSettings.vision_verified &&
    aiSettings.config.upload_consent;
  const slide = project?.slides[selected];
  const locked = !!jobId || busy;
  const totalSeconds =
    project?.slides
      .flatMap((s) => s.segments)
      .reduce((a, s) => a + (s.audio ? s.audio.samples / 24000 : 0), 0) || 0;
  const refresh = async () => setProjects(await api.list());
  const attempt = async <T,>(fn: () => Promise<T>) => {
    setError("");
    try {
      return await fn();
    } catch (e) {
      setError(String(e));
      return undefined;
    }
  };
  useEffect(() => {
    if (desktop) {
      void attempt(async () => {
        await refresh();
        setDiag(await api.diagnostics());
        setPreferences(await api.preferences());
        setAiSettings(await api.aiSettings());
      });
    }
  }, []);
  useEffect(() => {
    setScript(slide?.segments.map((n) => n.text).join("\n") || "");
    setEffect(slide?.effect || "fade");
    setDirty(false);
  }, [project?.id, selected, slide?.segments]);
  useEffect(() => {
    if (!jobId) return;
    const began = Date.now();
    setElapsed(0);
    const elapsedTimer = setInterval(
      () => setElapsed(Math.floor((Date.now() - began) / 1000)),
      1000,
    );
    let stopped = false;
    let inFlight = false;
    let refreshedAt = 0;
    const poll = () => {
      if (stopped || inFlight) return;
      inFlight = true;
      void attempt(async () => {
        try {
          const j = await api.job(jobId);
          if (stopped) return;
          setJob(j);
          if (
            j.kind === "auto_video" &&
            j.status === "running" &&
            Date.now() - refreshedAt > 4000
          ) {
            refreshedAt = Date.now();
            const updated = await api.open(j.project_id);
            if (!stopped) setProject(updated);
          }
          if (
            ["completed", "failed", "cancelled", "interrupted"].includes(
              j.status,
            )
          ) {
            const p = await api.open(j.project_id);
            if (stopped) return;
            setProject(p);
            setTimeline(null);
            setJobId(null);
            if (j.status === "failed") setError(j.message);
            else
              setNotice(
                j.status === "completed"
                  ? j.kind === "auto_video"
                    ? `Your video is exported. ${j.message === "Finished" ? "Scripts, voiceover and captions are saved." : j.message}`
                    : `Your project is ready.${j.message === "Finished" ? "" : ` ${j.message}`}`
                  : j.message,
              );
            await refresh();
          }
        } finally {
          inFlight = false;
        }
      });
    };
    const timer = setInterval(poll, 800);
    window.addEventListener("focus", poll);
    document.addEventListener("visibilitychange", poll);
    return () => {
      stopped = true;
      clearInterval(timer);
      clearInterval(elapsedTimer);
      window.removeEventListener("focus", poll);
      document.removeEventListener("visibilitychange", poll);
    };
  }, [jobId]);

  async function load(p: Project) {
    setProject(p);
    setRoot(await api.dir(p.id));
    setSelected(0);
    setTimeline(null);
    setModal(null);
    setNotice("");
  }
  async function create(importNow = false, demo = false) {
    await attempt(async () => {
      const p = await api.create(
        demo ? "A clearer path" : name.trim() || "Untitled presentation",
      );
      await load(p);
      await refresh();
      if (demo) await start("demo", "", p.id);
      else if (importNow) await importFile(p.id);
    });
  }
  async function start(kind: string, argument = "", id = project?.id) {
    if (!id) return;
    setNotice("");
    setError("");
    const result = await api.start(id, kind, argument);
    setJob({
      id: result,
      project_id: id,
      kind,
      status: "queued",
      stage: "Starting",
      completed: 0,
      total: 1,
      message: "",
    });
    setJobId(result);
    setTimeline(null);
  }
  async function importFile(id = project?.id) {
    if (!id) return;
    const path = await open({
      multiple: false,
      filters: [{ name: "Presentation", extensions: ["pptx", "pdf"] }],
    });
    if (typeof path === "string") {
      setSelected(0);
      await start("import", path, id);
    }
  }
  async function saveScript() {
    if (!project || !slide) return;
    const p = await api.update(project.id, slide.id, script, effect);
    setProject(p);
    setDirty(false);
    setTimeline(null);
    setNotice("Narration saved. Unchanged audio stays cached.");
    return p;
  }
  async function speech(single = false) {
    setBusy(true);
    await attempt(async () => {
      if (dirty) await saveScript();
      await start("tts", single ? slide?.id || "" : "");
    });
    setBusy(false);
  }
  async function preview() {
    if (!project) return;
    setBusy(true);
    await attempt(async () => {
      if (dirty) await saveScript();
      setTimeline(await api.compile(project.id));
      setNotice("Preview uses the same composition and timing as export.");
    });
    setBusy(false);
  }
  async function exportVideo() {
    if (!project) return;
    await attempt(async () => {
      if (dirty) await saveScript();
      const path = await save({
        defaultPath: project.title.replace(/[<>:"/\\|?*]/g, "_") + ".mp4",
        filters: [{ name: "MP4 video", extensions: ["mp4"] }],
      });
      if (path) {
        setModal(null);
        await start("export", path);
      }
    });
  }
  async function automaticVideo() {
    if (!project) return;
    setBusy(true);
    await attempt(async () => {
      const settings = await api.aiSettings();
      setAiSettings(settings);
      if (
        !settings.key_saved ||
        !settings.vision_verified ||
        !settings.config.upload_consent
      ) {
        setError(settings.readiness_message);
        return;
      }
      if (dirty) await saveScript();
      await start("auto_video", "{}");
    });
    setBusy(false);
  }
  async function changeSettings(changes: Partial<Project["settings"]>) {
    if (!project) return;
    await attempt(async () => {
      if (dirty) await saveScript();
      setProject(
        await api.settings(project.id, { ...project.settings, ...changes }),
      );
      setTimeline(null);
    });
  }
  const ready =
    !!project?.slides.length &&
    project.slides.every(
      (s) => s.segments.length && s.segments.every((n) => n.audio),
    );
  return (
    <div className="app-shell">
      <aside className="rail">
        <button
          className="brand"
          onClick={() => {
            if (!locked && !dirty) setProject(null);
          }}
          aria-label="PPT2Vid home"
        >
          <Clapperboard size={24} />
        </button>
        <div className="rail-links">
          <button
            className={!modal ? "active" : ""}
            onClick={() => !locked && !dirty && setProject(null)}
            title="Projects"
          >
            <Layers3 />
          </button>
        </div>
        <div className="rail-bottom">
          <button
            onClick={() => {
              setSettingsSection("provider");
              setModal("settings");
            }}
            title="Settings"
            aria-label="Settings"
            aria-pressed={modal === "settings"}
          >
            <SettingsIcon />
          </button>
        </div>
      </aside>
      <div className="workspace">
        <header className="topbar">
          <div className="app-title">
            PPT2Vid <span>Studio</span>
            <span className="beta">LOCAL BETA</span>
          </div>
          <div className="top-right">
            <span className="local-status">
              <span />
              Local workspace
            </span>
          </div>
        </header>
        {!desktop && (
          <div className="browser-banner">
            <MonitorPlay size={16} /> Desktop preview. Launch the Windows app to
            import files, generate speech, and export video.
          </div>
        )}
        {!project ? (
          <main className="home">
            <div className="eyebrow">
              <span /> YOUR PRESENTATION, IN MOTION
            </div>
            <div className="home-heading">
              <div>
                <h1>
                  Give your slides
                  <br />
                  <span>a voice.</span>
                </h1>
                <p>
                  A thoughtful video, from the presentation you already made.
                  <br />
                  Narrated on your device. Ready to share.
                </p>
              </div>
              <div className="hero-art" aria-hidden="true">
                <div className="art-card back" />
                <div className="art-card front">
                  <div className="art-top">
                    <span />
                    <span />
                    <span />
                  </div>
                  <div className="art-title" />
                  <div className="art-title short" />
                  <div className="art-wave">
                    {Array.from({ length: 27 }, (_, i) => (
                      <i key={i} style={{ height: 12 + ((i * 17) % 35) }} />
                    ))}
                  </div>
                  <span className="art-play">
                    <Play fill="currentColor" size={20} />
                  </span>
                </div>
                <div className="art-label">
                  <AudioLines size={15} /> A story worth listening to.
                </div>
              </div>
            </div>
            <div className="start-grid">
              <button
                className="import-card"
                disabled={!desktop}
                onClick={() => {
                  setName("");
                  setModal("new");
                }}
              >
                <span className="card-icon">
                  <Upload size={25} />
                </span>
                <div>
                  <h3>Start with your presentation</h3>
                  <p>Import a PowerPoint or PDF</p>
                  <span className="file-tags">
                    PPTX <i /> PDF <i /> UP TO 50 SLIDES
                  </span>
                </div>
                <ArrowUpRight className="card-arrow" />
              </button>
              <button
                className="sample-card"
                disabled={!desktop}
                onClick={() => {
                  setName("A clearer path");
                  void create(false, true);
                }}
              >
                <div className="sample-thumb">
                  <Film />
                  <span>FIVE SLIDES. ONE STORY.</span>
                </div>
                <div>
                  <h3>
                    Take a look around <ArrowUpRight size={16} />
                  </h3>
                  <p>Try the included sample presentation</p>
                </div>
              </button>
            </div>
            <section className="recent">
              <div className="section-heading">
                <h2>
                  Your workspace <span>{projects.length}</span>
                </h2>
                <button
                  className="text-button"
                  disabled={!desktop}
                  onClick={() => {
                    setName("");
                    setModal("new");
                  }}
                >
                  <Plus size={15} />
                  New project
                </button>
                <button
                  className="text-button"
                  disabled={locked}
                  onClick={() =>
                    void attempt(async () => {
                      setTrashed(await api.trashedProjects());
                      setModal("trash");
                    })
                  }
                >
                  <Trash2 size={15} />
                  Trash
                </button>
              </div>
              {projects.length ? (
                <div className="project-grid">
                  {projects.map((p) => (
                    <div key={p.id} className="project-card">
                      <button
                        className="project-open"
                        onClick={() =>
                          void attempt(async () => load(await api.open(p.id)))
                        }
                      >
                        <div className="project-card-art">
                          <Layers3 />
                          <span>{p.slide_count} SLIDES</span>
                        </div>
                        <h3>{p.title}</h3>
                        <p>
                          {p.last_export ? "Exported" : "Draft"}
                          <span>
                            {new Date(p.updated_at * 1000).toLocaleDateString()}
                          </span>
                        </p>
                      </button>
                      <button
                        className="project-delete"
                        disabled={locked}
                        onClick={() => {
                          setDeleteTarget(p);
                          setModal("delete");
                        }}
                      >
                        <Trash2 size={14} />
                        Delete project
                      </button>
                    </div>
                  ))}
                </div>
              ) : (
                <div className="empty-projects">
                  <FolderOpen size={25} />
                  <div>
                    <strong>Your next story starts here</strong>
                    <p>
                      Imported presentations and saved projects will appear in
                      your workspace.
                    </p>
                  </div>
                </div>
              )}
            </section>
            <div className="privacy-strip">
              <ShieldCheck size={21} />
              <div>
                <strong>Made to stay on your machine.</strong>
                <span>
                  Local speech and rendering. AI is optional, with your own API
                  key.
                </span>
              </div>
              <span className="privacy-label">LOCAL FIRST</span>
            </div>
          </main>
        ) : (
          <main className="editor">
            <div className="project-toolbar">
              <div className="project-name">
                <button
                  className="icon"
                  disabled={locked || dirty}
                  onClick={() => setProject(null)}
                  title={
                    dirty ? "Save edits before leaving" : "Back to projects"
                  }
                >
                  <ArrowLeft size={18} />
                </button>
                <div>
                  <h1>{project.title}</h1>
                  <span>
                    {project.slides.length} slides <i />{" "}
                    {totalSeconds
                      ? time(totalSeconds) + " narration"
                      : "Draft presentation"}
                  </span>
                </div>
              </div>
              <div className="toolbar-actions">
                <button
                  className="primary"
                  disabled={
                    locked || !desktop || !project.slides.length || !aiReady
                  }
                  title={
                    !aiReady
                      ? aiSettings?.readiness_message ||
                        "Open Settings to configure your provider once"
                      : "Generate using your saved settings"
                  }
                  onClick={() => void automaticVideo()}
                >
                  <Sparkles size={16} />
                  Generate video
                </button>
                {project.last_export && (
                  <button
                    className="secondary"
                    disabled={locked}
                    onClick={() =>
                      void attempt(() => api.videoFolder(project.id))
                    }
                  >
                    <FolderOpen size={16} />
                    Video folder
                  </button>
                )}
                <button
                  className="secondary"
                  disabled={locked || !desktop}
                  onClick={() => void attempt(() => importFile())}
                >
                  <FileInput size={16} />
                  Import
                </button>
                <button
                  className="secondary"
                  disabled={locked || !ready || dirty}
                  onClick={() => void preview()}
                >
                  <MonitorPlay size={16} />
                  Preview
                </button>
                <button
                  className="primary"
                  disabled={locked || !ready || dirty}
                  title={
                    !ready
                      ? "Generate narration audio for every slide first, or use Generate video"
                      : "Export your narrated video"
                  }
                  onClick={() => setModal("export")}
                >
                  <Download size={16} />
                  Export video
                </button>
              </div>
            </div>
            <div className={"setup-status " + (aiReady ? "ready" : "")}>
              <ShieldCheck size={16} />
              <span>
                {aiReady
                  ? aiSettings!.config.provider === "local"
                    ? "Scripts: on this PC · built-in model · offline, no key"
                    : `Scripts: cloud · ${aiSettings!.config.provider} · ${aiSettings!.config.model} · API key stored`
                  : aiSettings?.readiness_message ||
                    "Loading saved provider settings…"}
              </span>
              <button
                className="text-button"
                disabled={locked || dirty}
                onClick={() => {
                  setDeleteTarget(project);
                  setModal("delete");
                }}
              >
                <Trash2 size={14} />
                Delete project
              </button>
            </div>
            {!project.slides.length ? (
              <div className="project-empty">
                <Upload size={40} />
                <h2>Every story starts with a slide.</h2>
                <p>Choose a PowerPoint or PDF to bring into your project.</p>
                <button
                  className="primary"
                  disabled={locked}
                  onClick={() => void attempt(() => importFile())}
                >
                  Choose presentation
                  <ArrowUpRight size={17} />
                </button>
                <ConverterPanel
                  locked={locked}
                  onChange={() => void api.diagnostics().then(setDiag)}
                />
              </div>
            ) : (
              <div className="editor-grid">
                <nav className="slide-nav">
                  <div className="pane-heading">
                    SLIDES <span>{project.slides.length}</span>
                  </div>
                  {project.slides.map((s, i) => (
                    <button
                      key={s.id}
                      className={
                        "slide-item " + (selected === i ? "selected" : "")
                      }
                      disabled={locked || dirty}
                      onClick={() => {
                        setSelected(i);
                        if (timeline) {
                          const scene = timeline.scenes.find(
                            (sc) => sc.slide_id === s.id,
                          );
                          if (scene) player.current?.seekTo(scene.start_frame);
                        }
                      }}
                    >
                      <div className="slide-number">
                        {String(i + 1).padStart(2, "0")}
                        {s.segments.length > 0 &&
                          s.segments.every((n) => n.audio) && (
                            <span className="done-dot" />
                          )}
                      </div>
                      <img
                        src={asset(root, s.image)}
                        alt={`Slide ${i + 1}: ${s.title}`}
                      />
                      <span className="slide-label">
                        {s.title || `Slide ${i + 1}`}
                      </span>
                    </button>
                  ))}
                </nav>
                <section className="preview-pane">
                  <div className="preview-heading">
                    <span>
                      <span className="status-dot" />
                      {timeline ? "TIMELINE PREVIEW" : "ORIGINAL SLIDE"}
                    </span>
                    <span>
                      {project.settings.height === 1080
                        ? "1920 × 1080"
                        : "1280 × 720"}
                      <i />
                      30 FPS
                    </span>
                  </div>
                  <div className="canvas-wrap">
                    {timeline ? (
                      <Player
                        ref={player}
                        component={Studio}
                        inputProps={{
                          timeline,
                          assetBase: "",
                          assetUrls: Object.fromEntries(
                            [
                              timeline.audio,
                              ...timeline.scenes.flatMap((s) => [
                                s.image,
                                ...(s.stages || []).map((v) => v.image),
                              ]),
                            ].map((path) => [path, asset(root, path)]),
                          ),
                        }}
                        durationInFrames={timeline.duration_frames}
                        compositionWidth={timeline.width}
                        compositionHeight={timeline.height}
                        fps={30}
                        controls
                        style={{ width: "100%" }}
                      />
                    ) : (
                      <div className="slide-canvas">
                        <img
                          src={asset(root, slide!.image)}
                          alt={slide!.title}
                        />
                      </div>
                    )}
                  </div>
                  <div className="canvas-footer">
                    <span>
                      Slide {selected + 1} of {project.slides.length}
                    </span>
                    <span>
                      <Layers3 size={14} /> Original style preserved
                    </span>
                    <button
                      className="text-button"
                      disabled={locked || !ready || dirty}
                      onClick={() => void preview()}
                    >
                      <Play size={14} />
                      Preview timeline
                    </button>
                  </div>
                  <div className="timeline-panel">
                    <div className="timeline-heading">
                      <strong>
                        <AudioLines size={17} />
                        Narration timeline
                      </strong>
                      <span>
                        {ready
                          ? time(totalSeconds)
                          : "Generate speech to measure timing"}
                      </span>
                    </div>
                    <div className="timeline-track">
                      {project.slides.map((s, i) => (
                        <button
                          key={s.id}
                          disabled={locked || dirty}
                          onClick={() => {
                            setSelected(i);
                            const sc = timeline?.scenes.find(
                              (v) => v.slide_id === s.id,
                            );
                            if (sc) player.current?.seekTo(sc.start_frame);
                          }}
                          style={{
                            flex: Math.max(
                              1,
                              s.segments.reduce(
                                (a, n) => a + (n.audio?.samples || 0),
                                0,
                              ) / 24000,
                            ),
                          }}
                          className={
                            "timeline-clip " + (i === selected ? "current" : "")
                          }
                        >
                          <span>{String(i + 1).padStart(2, "0")}</span>
                          <div className="waveform">
                            {Array.from({ length: 17 }, (_, j) => (
                              <i
                                key={j}
                                style={{
                                  height:
                                    s.segments.every((n) => n.audio) &&
                                    s.segments.length
                                      ? 6 + ((j * 11) % 21)
                                      : 3,
                                }}
                              />
                            ))}
                          </div>
                        </button>
                      ))}
                    </div>
                    <div className="timeline-legend">
                      <span>
                        <i />
                        Local KittenTTS Mini 0.8
                      </span>
                      <span>Timing follows the generated audio</span>
                    </div>
                  </div>
                </section>
                <aside className="inspector">
                  <div className="inspector-tabs">
                    <button
                      className={tab === "narration" ? "active" : ""}
                      onClick={() => setTab("narration")}
                    >
                      <Mic2 size={15} />
                      Narration
                    </button>
                    <button
                      className={tab === "visuals" ? "active" : ""}
                      onClick={() => setTab("visuals")}
                    >
                      <Film size={15} />
                      Visuals
                    </button>
                  </div>
                  {tab === "narration" ? (
                    <>
                      <div className="inspector-title">
                        <span>
                          SLIDE {String(selected + 1).padStart(2, "0")}
                        </span>
                      </div>
                      <h2>
                        Your words.
                        <br />
                        Their next story.
                      </h2>
                      <p className="field-hint">
                        Edit the narration. Each sentence becomes a timed voice
                        segment.
                      </p>
                      <textarea
                        aria-label="Slide narration"
                        className="script-editor"
                        disabled={locked}
                        value={script}
                        onChange={(e) => {
                          setScript(e.target.value);
                          setDirty(true);
                        }}
                        placeholder="Write what the audience should hear…"
                      />
                      <div className="script-meta">
                        <span>
                          {script.trim().split(/\s+/).filter(Boolean).length}{" "}
                          words
                        </span>
                        <span>
                          {dirty ? (
                            "Unsaved edits"
                          ) : (
                            <>
                              <Check size={12} />
                              Saved locally
                            </>
                          )}
                        </span>
                      </div>
                      <button
                        className="secondary full"
                        disabled={!dirty || locked}
                        onClick={() => void attempt(() => saveScript())}
                      >
                        <Save size={14} />
                        Save narration
                      </button>
                      <button
                        className="primary full"
                        disabled={locked || !script.trim()}
                        onClick={() => void speech(true)}
                      >
                        {locked ? (
                          <LoaderCircle className="spin" size={17} />
                        ) : (
                          <Volume2 size={17} />
                        )}
                        Generate this slide
                      </button>
                      <button
                        className="text-button full"
                        disabled={
                          locked ||
                          !project.slides.every((s) => s.segments.length) ||
                          dirty
                        }
                        onClick={() => void speech(false)}
                      >
                        <RefreshCw size={13} />
                        Generate all narration
                      </button>
                      {slide!.segments
                        .filter((n) => n.audio)
                        .map((n) => (
                          <div key={n.id} className="segment-audio">
                            <span>{n.text}</span>
                            <audio
                              controls
                              preload="none"
                              src={asset(root, n.audio!.path)}
                            />
                          </div>
                        ))}
                      <details className="source-details">
                        <summary>
                          Source text & speaker notes
                          <ChevronDown size={14} />
                        </summary>
                        <h4>Speaker notes</h4>
                        <p>{slide!.notes || "No speaker notes found."}</p>
                        <h4>Extracted text</h4>
                        <p>
                          {slide!.text ||
                            "No extractable text. Enter narration manually."}
                        </p>
                      </details>
                    </>
                  ) : (
                    <>
                      <div className="inspector-title">
                        <span>SLIDE MOTION</span>
                        <span className="mini-label">
                          {slide?.reveal_stages?.length
                            ? "STAGED RASTER"
                            : "FLAT MODE"}
                        </span>
                      </div>
                      <h2>
                        Let the slide
                        <br />
                        do the talking.
                      </h2>
                      <p className="field-hint">
                        Subtle movement on your original slide image.
                      </p>
                      {[
                        [
                          "fade",
                          "Soft fade",
                          "A quiet entrance for each slide.",
                        ],
                        [
                          "pan_zoom",
                          "Slow zoom",
                          "A gradual camera move for emphasis.",
                        ],
                        ["none", "Still", "Keep the original frame steady."],
                      ].map(([id, title, desc]) => (
                        <button
                          key={id}
                          disabled={locked}
                          className={
                            "effect-option " + (effect === id ? "selected" : "")
                          }
                          onClick={() => {
                            setEffect(id);
                            setDirty(true);
                          }}
                        >
                          <Film size={18} />
                          <span>
                            <strong>{title}</strong>
                            <small>{desc}</small>
                          </span>
                          {effect === id && <Check size={16} />}
                        </button>
                      ))}
                      <button
                        className="secondary full"
                        disabled={!dirty || locked}
                        onClick={() => void attempt(() => saveScript())}
                      >
                        Save changes
                      </button>
                      <div className="info-box">
                        <Layers3 size={17} />
                        <p>
                          Original objects stay visible in flat mode. Use
                          progressive states below for supported PPTX objects.
                        </p>
                      </div>
                      <RevealEditor
                        slide={slide!}
                        locked={locked || dirty}
                        onBuild={(groups) =>
                          void attempt(() =>
                            start(
                              "reveals",
                              JSON.stringify({ slide_id: slide!.id, groups }),
                            ),
                          )
                        }
                        onReset={() =>
                          void attempt(async () => {
                            setProject(
                              await api.resetVisuals(project.id, slide!.id),
                            );
                            setTimeline(null);
                          })
                        }
                      />
                      <label className="toggle-row">
                        Captions
                        <input
                          type="checkbox"
                          checked={project.settings.captions}
                          disabled={locked || dirty}
                          onChange={(e) =>
                            void changeSettings({ captions: e.target.checked })
                          }
                        />
                      </label>
                    </>
                  )}
                  {slide!.warnings.length > 0 && (
                    <details className="warnings">
                      <summary>
                        <TriangleAlert size={14} />
                        {slide!.warnings.length} import notes
                      </summary>
                      {slide!.warnings.map((w, i) => (
                        <p key={i}>{w}</p>
                      ))}
                    </details>
                  )}
                </aside>
              </div>
            )}
          </main>
        )}
        <footer className="statusbar">
          <span>
            <HardDrive size={12} />
            Saved on this device
          </span>
          <span>
            Mini 0.8 <i />
            {diag?.model_ready ? "Voice model ready" : "Local speech engine"}
            <i />
            PPT2Vid Studio 0.4.0
          </span>
        </footer>
      </div>
      {(error || notice) && (
        <div
          className={"toast " + (error ? "error" : "")}
          role={error ? "alert" : "status"}
        >
          {error ? <TriangleAlert size={17} /> : <Check size={17} />}
          <span>{error || notice}</span>
          <button
            onClick={() => {
              setError("");
              setNotice("");
            }}
            aria-label="Dismiss"
          >
            <X size={15} />
          </button>
        </div>
      )}
      {jobId && job && (
        <div className="job-panel">
          <div>
            <LoaderCircle className="spin" size={18} />
            <strong>{job.stage}</strong>
            <button onClick={() => void attempt(() => api.cancel(jobId))}>
              Cancel
            </button>
          </div>
          <progress value={job.completed} max={job.total} />
          <span className="job-workflow">
            {job.kind === "auto_video"
              ? "Read slides → Write scripts → Voiceover → MP4"
              : job.kind === "export"
                ? "Rendering locally. You can cancel without replacing an existing export."
                : "Processing on this device"}
          </span>
          <span className="job-time">
            <span>Elapsed time</span>
            <strong>{time(elapsed)}</strong>
          </span>
          <span className="job-count">
            {progressLabel(job, project?.slides.length || 0)}
          </span>
        </div>
      )}
      {modal && (
        <div
          className="modal-backdrop"
          onMouseDown={(e) => e.target === e.currentTarget && setModal(null)}
        >
          <section
            className={
              "modal" + (modal === "settings" ? " settings-dialog" : "")
            }
            role="dialog"
            aria-modal="true"
            aria-label={modal + " settings"}
          >
            <button
              className="modal-close icon"
              onClick={() => {
                setModal(null);
              }}
              aria-label="Close dialog"
            >
              <X size={20} />
            </button>
            {modal === "settings" && (
              <nav className="settings-nav" aria-label="Settings sections">
                <button
                  aria-pressed={settingsSection === "provider"}
                  onClick={() => setSettingsSection("provider")}
                >
                  <Sparkles size={14} />
                  AI provider
                </button>
                <button
                  aria-pressed={settingsSection === "voice"}
                  onClick={() => setSettingsSection("voice")}
                >
                  <AudioLines size={14} />
                  Voice & video
                </button>
                <button
                  aria-pressed={settingsSection === "system"}
                  onClick={() => setSettingsSection("system")}
                >
                  <HardDrive size={14} />
                  Local resources
                </button>
              </nav>
            )}
            {modal === "new" && (
              <>
                <span className="modal-icon">
                  <Clapperboard />
                </span>
                <div className="eyebrow">A NEW STORY</div>
                <h2>Make room for your ideas.</h2>
                <p>
                  Give this presentation a name. Everything is saved locally.
                </p>
                <label>
                  Project name
                  <input
                    autoFocus
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder="My presentation"
                    maxLength={120}
                  />
                </label>
                <button
                  className="primary full"
                  onClick={() => void create(true)}
                >
                  Create & choose presentation
                  <ArrowUpRight size={17} />
                </button>
                <button
                  className="text-button full"
                  onClick={() => void create()}
                >
                  Create an empty project
                </button>
              </>
            )}
            {modal === "delete" && deleteTarget && (
              <>
                <span className="modal-icon">
                  <Trash2 />
                </span>
                <h2>Delete project?</h2>
                <p>
                  Move “{deleteTarget.title}” to Trash? You can restore it
                  later. Project files are retained; original presentations and
                  external exports stay untouched.
                </p>
                <button
                  className="danger full"
                  disabled={locked}
                  onClick={() =>
                    void attempt(async () => {
                      await api.trashProject(deleteTarget.id);
                      if (project?.id === deleteTarget.id) {
                        setProject(null);
                        setTimeline(null);
                        setRoot("");
                      }
                      await refresh();
                      setModal(null);
                      setDeleteTarget(null);
                      setNotice(
                        "Project moved to Trash. Restore it from the workspace Trash button.",
                      );
                    })
                  }
                >
                  <Trash2 size={16} />
                  Move to Trash
                </button>
                <button
                  className="secondary full"
                  onClick={() => setModal(null)}
                >
                  Keep project
                </button>
              </>
            )}
            {modal === "trash" && (
              <>
                <span className="modal-icon">
                  <Trash2 />
                </span>
                <h2>Project Trash</h2>
                <p>
                  Deleted projects keep their files here until you restore them.
                </p>
                {!trashed.length && (
                  <div className="info-box">Trash is empty.</div>
                )}
                {trashed.map((p) => (
                  <div className="trash-row" key={p.id}>
                    <span>
                      {p.title}
                      <small>{p.slide_count} slides</small>
                    </span>
                    <button
                      className="secondary"
                      disabled={locked}
                      onClick={() =>
                        void attempt(async () => {
                          await api.restoreProject(p.id);
                          setTrashed(await api.trashedProjects());
                          await refresh();
                          setNotice("Project restored.");
                        })
                      }
                    >
                      <RotateCcw size={14} />
                      Restore
                    </button>
                  </div>
                ))}
              </>
            )}
            {modal === "export" && (
              <>
                <span className="modal-icon">
                  <Film />
                </span>
                <div className="eyebrow">READY FOR THE NEXT SCREEN</div>
                <h2>Your presentation. A video.</h2>
                <p>
                  Export an MP4 with your slides, local narration and measured
                  caption timing.
                </p>
                <label>
                  Resolution
                  <select
                    value={project?.settings.height}
                    disabled={locked || dirty}
                    onChange={(e) =>
                      void changeSettings({ height: Number(e.target.value) })
                    }
                  >
                    <option value={1080}>1080p · 1920 × 1080</option>
                    <option value={720}>720p · 1280 × 720</option>
                  </select>
                </label>
                <label className="toggle-row">
                  Burn in captions & export SRT
                  <input
                    type="checkbox"
                    checked={project?.settings.captions}
                    onChange={(e) =>
                      void changeSettings({ captions: e.target.checked })
                    }
                  />
                </label>
                <div className="export-summary">
                  <span>H.264 / AAC</span>
                  <span>30 FPS</span>
                  <span>{time(totalSeconds)}</span>
                </div>
                <button
                  className="primary full"
                  onClick={() => void exportVideo()}
                >
                  <Download size={17} />
                  Choose destination & export
                </button>
              </>
            )}
            {modal === "settings" && (
              <>
                <div hidden={settingsSection !== "provider"}>
                  <StudioSettings
                    initial={aiSettings}
                    onSaved={setAiSettings}
                    onError={setError}
                    locked={locked}
                  />
                </div>
                <div hidden={settingsSection !== "voice"}>
                  {preferences ? (
                    <VoiceSettings
                      initial={project?.settings || preferences}
                      projectOpen={!!project}
                      locked={locked}
                      dirty={dirty}
                      modelReady={!!diag?.model_ready}
                      onSave={async (values) => {
                        const updated = await api.savePreferences(
                          values,
                          project?.id || null,
                        );
                        setPreferences(values);
                        if (updated) setProject(updated);
                        setTimeline(null);
                      }}
                    />
                  ) : (
                    <p>Loading saved preferences…</p>
                  )}
                </div>
              </>
            )}
            {modal === "settings" && (
              <div hidden={settingsSection !== "system"}>
                <span className="modal-icon">
                  <SettingsIcon />
                </span>
                <div className="eyebrow">LOCAL DEPENDENCIES</div>
                <h2>Know what's ready.</h2>
                <div className="diagnostic-list">
                  {[
                    [
                      "Mini voice model",
                      diag?.model_ready ? "Ready" : "Missing assets",
                    ],
                    [
                      "Render worker",
                      diag?.renderer_ready ? "Ready" : "Missing runtime",
                    ],
                    [
                      "PPTX converter",
                      diag?.converter
                        ? "LibreOffice detected"
                        : "Not detected · import PDF instead",
                    ],
                    ["Storage", "SQLite + local project assets"],
                    ["AI privacy", "Slide screenshots · saved opt-in"],
                    [
                      "Object animation",
                      "Flat + supported staged PPTX reveals",
                    ],
                  ].map(([a, b]) => (
                    <div key={a}>
                      <span>{a}</span>
                      <strong>{b}</strong>
                    </div>
                  ))}
                </div>
                <p>
                  PowerPoint files need a LibreOffice converter for faithful
                  slide images. PDF rendering uses the bundled local adapter.
                </p>
                <ConverterPanel
                  locked={locked}
                  onChange={() => void api.diagnostics().then(setDiag)}
                />
                <button
                  className="secondary full"
                  disabled={locked}
                  onClick={() =>
                    void attempt(async () => {
                      const path = await open({
                        multiple: false,
                        title: "Choose LibreOffice soffice.exe",
                        filters: [
                          {
                            name: "LibreOffice executable",
                            extensions: ["exe"],
                          },
                        ],
                      });
                      if (typeof path === "string") {
                        await api.converter(path);
                        setDiag(await api.diagnostics());
                        setNotice("LibreOffice converter configured.");
                      }
                    })
                  }
                >
                  <FolderOpen size={15} />
                  Choose LibreOffice executable
                </button>
                <div className="info-box">
                  Development beta. Clean-machine installation, distribution
                  licenses and advanced animation acceptance remain release
                  gates.
                </div>
                {project && (
                  <button
                    className="secondary full"
                    onClick={() => void attempt(() => api.reveal(project.id))}
                  >
                    <FolderOpen size={15} />
                    Open project folder
                  </button>
                )}
              </div>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
