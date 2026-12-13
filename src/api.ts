import { invoke, convertFileSrc, isTauri } from "@tauri-apps/api/core";
import type {
  Project,
  Summary,
  Job,
  Settings,
  Diagnostics,
  CompiledTimeline,
  AiConfig,
  AiSettingsView,
  AiModel,
  LocalModelStatus,
  ConverterStatus,
} from "./types";
export const desktop = isTauri();
export const api = {
  preferences: () => invoke<Settings>("studio_preferences_get"),
  savePreferences: (settings: Settings, projectId: string | null) =>
    invoke<Project | null>("studio_preferences_save", { settings, projectId }),
  trashProject: (id: string) => invoke("project_trash", { id }),
  restoreProject: (id: string) => invoke("project_restore", { id }),
  trashedProjects: () => invoke<Summary[]>("project_trashed"),
  aiSettings: () => invoke<AiSettingsView>("ai_settings_get"),
  saveAiSettings: (config: AiConfig, secret = "") =>
    invoke<AiSettingsView>("ai_settings_save", { config, secret }),
  testVision: () => invoke<AiSettingsView>("ai_settings_test"),
  visionModels: (config: AiConfig, secret = "") =>
    invoke<AiModel[]>("ai_vision_models", { config, secret }),
  converterStatus: () => invoke<ConverterStatus>("converter_status"),
  converterDownload: () => invoke("converter_download"),
  converterCancel: () => invoke("converter_download_cancel"),
  localStatus: () => invoke<LocalModelStatus>("local_model_status"),
  localDownload: () => invoke("local_model_download"),
  localCancel: () => invoke("local_model_cancel"),
  videoFolder: (id: string) => invoke("open_video_folder", { id }),
  list: () => invoke<Summary[]>("project_list"),
  create: (title: string) => invoke<Project>("project_create", { title }),
  open: (id: string) => invoke<Project>("project_open", { id }),
  dir: (id: string) => invoke<string>("project_directory", { id }),
  update: (id: string, slideId: string, text: string, effect: string) =>
    invoke<Project>("narration_update", { id, slideId, text, effect }),
  settings: (id: string, settings: Settings) =>
    invoke<Project>("project_settings", { id, settings }),
  start: (id: string, kind: string, argument = "") =>
    invoke<string>("job_start", { id, kind, argument }),
  job: (id: string) => invoke<Job>("job_get", { id }),
  cancel: (id: string) => invoke("job_cancel", { id }),
  compile: (id: string) => invoke<CompiledTimeline>("timeline_compile", { id }),
  diagnostics: () => invoke<Diagnostics>("diagnostics"),
  converter: (path: string) => invoke("converter_set", { path }),
  resetVisuals: (id: string, slideId: string) =>
    invoke<Project>("visual_reset", { id, slideId }),
  keySet: (provider: string, secret: string) =>
    invoke("ai_key_set", { provider, secret }),
  keyStatus: (provider: string) =>
    invoke<boolean>("ai_key_status", { provider }),
  keyDelete: (provider: string) => invoke("ai_key_delete", { provider }),
  testProvider: (provider: string, model: string) =>
    invoke<string>("ai_test", { provider, model }),
  models: () => invoke<string[]>("ai_models"),
  reveal: (id: string) => invoke("open_project_folder", { id }),
};
export const asset = (root: string, relative: string) =>
  convertFileSrc(root + "/" + relative);
