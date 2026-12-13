import type { CompiledTimeline } from "../video-worker/src/compositions/Studio";
export type AiConfig = {
  provider: string;
  base_url: string;
  model: string;
  output_format: string;
  upload_consent: boolean;
  output_dir: string;
  replace_existing: boolean;
};
export type AiSettingsView = {
  config: AiConfig;
  key_saved: boolean;
  vision_verified: boolean;
  readiness_message: string;
};
export type AiModel = { id: string; vision: boolean | null };
export type ConverterStatus = {
  available: boolean;
  downloaded_copy: boolean;
  downloading: boolean;
  phase: string;
  downloaded: number;
  total: number;
  error: string;
  version: string;
};
export type LocalModelStatus = {
  engine_ready: boolean;
  model_ready: boolean;
  downloading: boolean;
  downloaded: number;
  total: number;
  error: string;
};
export type AudioAsset = {
  path: string;
  hash: string;
  samples: number;
  sample_rate: number;
  voice: string;
  speed: number;
  model: string;
};
export type Segment = {
  id: string;
  text: string;
  user_edited: boolean;
  evidence_element_ids: string[];
  audio: AudioAsset | null;
};
export type Slide = {
  id: string;
  index: number;
  width: number;
  height: number;
  image: string;
  title: string;
  text: string;
  notes: string;
  warnings: string[];
  segments: Segment[];
  effect: string;
  reveal_stages?: {
    segment_id: string;
    image: string;
    element_ids: string[];
  }[];
  focus_plan?: { segment_id: string; element_id: string }[];
  elements: {
    id: string;
    text: string;
    kind: string;
    bbox: unknown;
    reveal_capability: string;
  }[];
};
export type Settings = {
  voice: string;
  speed: number;
  captions: boolean;
  height: number;
};
export type Project = {
  schema_version: number;
  id: string;
  title: string;
  created_at: number;
  updated_at: number;
  source: string | null;
  source_sha256: string | null;
  slides: Slide[];
  settings: Settings;
  last_export: string | null;
};
export type Summary = {
  id: string;
  title: string;
  updated_at: number;
  slide_count: number;
  last_export: string | null;
};
export type Job = {
  id: string;
  project_id: string;
  kind: string;
  status: string;
  stage: string;
  completed: number;
  total: number;
  message: string;
};
export type Diagnostics = {
  model_ready: boolean;
  converter: string | null;
  renderer_ready: boolean;
  resources: string;
  version: string;
};
export type { CompiledTimeline };
