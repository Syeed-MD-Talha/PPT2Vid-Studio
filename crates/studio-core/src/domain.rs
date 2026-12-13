use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bbox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Element {
    pub id: String,
    pub kind: String,
    pub text: String,
    pub bbox: Option<Bbox>,
    pub z_index: usize,
    pub reveal_capability: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Slide {
    pub id: String,
    pub index: usize,
    pub width: u32,
    pub height: u32,
    pub image: String,
    #[serde(default)]
    pub needs_screenshot: Option<bool>,
    pub title: String,
    pub text: String,
    pub notes: String,
    pub elements: Vec<Element>,
    pub warnings: Vec<String>,
    pub segments: Vec<Segment>,
    pub effect: String,
    #[serde(default)]
    pub reveal_stages: Vec<RevealStage>,
    #[serde(default)]
    pub focus_plan: Vec<FocusTarget>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevealStage {
    pub segment_id: String,
    pub image: String,
    pub element_ids: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FocusTarget {
    pub segment_id: String,
    pub element_id: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageChange {
    pub at_frame: u64,
    pub image: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FocusCue {
    pub start_frame: u64,
    pub end_frame: u64,
    pub bbox: Bbox,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    pub id: String,
    pub text: String,
    pub user_edited: bool,
    pub evidence_element_ids: Vec<String>,
    pub audio: Option<AudioAsset>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioAsset {
    pub path: String,
    pub hash: String,
    pub samples: u64,
    pub sample_rate: u32,
    pub voice: String,
    pub speed: f32,
    pub model: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub voice: String,
    pub speed: f32,
    pub captions: bool,
    pub height: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            voice: "Jasper".into(),
            speed: 0.95,
            captions: true,
            height: 1080,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub schema_version: u32,
    pub id: String,
    pub title: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub source: Option<String>,
    pub source_sha256: Option<String>,
    pub slides: Vec<Slide>,
    pub settings: Settings,
    pub last_export: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene {
    pub slide_id: String,
    pub image: String,
    pub start_frame: u64,
    pub duration_frames: u64,
    pub effect: String,
    #[serde(default)]
    pub stages: Vec<StageChange>,
    #[serde(default)]
    pub focus: Vec<FocusCue>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Caption {
    pub text: String,
    pub start_frame: u64,
    pub end_frame: u64,
    pub start_sample: u64,
    pub end_sample: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Timeline {
    pub schema_version: u32,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    pub duration_frames: u64,
    pub sample_rate: u32,
    pub total_samples: u64,
    pub audio: String,
    pub captions_enabled: bool,
    pub scenes: Vec<Scene>,
    pub captions: Vec<Caption>,
}
