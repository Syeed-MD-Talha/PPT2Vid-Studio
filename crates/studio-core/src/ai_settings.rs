use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct AiSettings {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub output_format: String,
    pub upload_consent: bool,
    pub output_dir: String,
    pub replace_existing: bool,
}
impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: "vultr".into(),
            base_url: preset_url("vultr").unwrap().into(),
            model: String::new(),
            output_format: "json".into(),
            upload_consent: false,
            output_dir: String::new(),
            replace_existing: false,
        }
    }
}
pub fn preset_url(provider: &str) -> Option<&'static str> {
    match provider {
        "openai" => Some("https://api.openai.com/v1"),
        "gemini" => Some("https://generativelanguage.googleapis.com/v1beta"),
        "vultr" => Some("https://api.vultrinference.com/v1"),
        "fireworks" => Some("https://api.fireworks.ai/inference/v1"),
        "openrouter" => Some("https://openrouter.ai/api/v1"),
        "together" => Some("https://api.together.ai/v1"),
        "anthropic" => Some("https://api.anthropic.com/v1"),
        "local" => Some(crate::local_engine::BASE_URL),
        _ => None,
    }
}
impl AiSettings {
    /// The built-in offline model: no API key, and nothing leaves this PC.
    pub fn is_local(&self) -> bool {
        self.provider == "local"
    }
    pub fn normalize(&mut self) -> Result<()> {
        if self.is_local() {
            self.model = crate::local_engine::MODEL_ID.into();
            // Constrained decoding keeps a small model's output valid.
            self.output_format = "schema".into();
            // Slides are only ever sent to the engine running on this PC.
            self.upload_consent = true;
        }
        if self.provider != "custom" {
            self.base_url = preset_url(&self.provider)
                .context("Unsupported provider")?
                .into();
        }
        self.base_url = self
            .base_url
            .trim()
            .trim_end_matches('/')
            .trim_end_matches("/chat/completions")
            .into();
        let url = reqwest::Url::parse(&self.base_url).context("Enter a valid API base URL")?;
        let local = matches!(
            url.host_str(),
            Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
        );
        ensure!(
            url.scheme() == "https" || (url.scheme() == "http" && local),
            "Use HTTPS for remote providers; HTTP is allowed only for localhost"
        );
        ensure!(
            url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none(),
            "Base URL must not contain credentials, a query or a fragment"
        );
        self.model = self.model.trim().into();
        ensure!(
            !self.model.is_empty()
                && self.model.len() <= 200
                && self
                    .model
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-._/:@".contains(c))
                && !self.model.contains(".."),
            "Enter a valid model ID"
        );
        ensure!(
            ["json", "schema", "prompt"].contains(&self.output_format.as_str()),
            "Choose a supported JSON output mode"
        );
        ensure!(
            self.output_dir.is_empty() || Path::new(&self.output_dir).is_absolute(),
            "Choose an absolute output folder"
        );
        Ok(())
    }
    pub fn key_slot(&self) -> String {
        if self.provider == "custom" {
            format!("custom-{}", crate::storage::hash(&self.base_url))
        } else {
            self.provider.clone()
        }
    }
    pub fn secret(&self) -> Result<String> {
        if self.is_local() {
            return Ok("local".into());
        }
        keyring::Entry::new("PPT2Vid Studio", &self.key_slot())?
            .get_password()
            .context("Save an API key in Settings first")
    }
    pub fn fingerprint(&self) -> Result<String> {
        Ok(self.fingerprint_for(&self.secret()?))
    }
    fn fingerprint_for(&self, secret: &str) -> String {
        crate::storage::hash(format!(
            "vision-v2|{}|{}|{}|{}",
            self.provider,
            self.base_url,
            self.model,
            crate::storage::hash(secret)
        ))
    }
    fn legacy_fingerprint_for(&self, secret: &str) -> String {
        crate::storage::hash(format!(
            "vision-v1|{}|{}|{}|{}|{}",
            self.provider,
            self.base_url,
            self.model,
            self.output_format,
            crate::storage::hash(secret)
        ))
    }
    fn saved_secret(&self) -> Result<Option<String>> {
        if self.is_local() {
            return Ok(Some("local".into()));
        }
        match keyring::Entry::new("PPT2Vid Studio",&self.key_slot())?.get_password() {
            Ok(secret)=>Ok(Some(secret)),
            Err(keyring::Error::NoEntry)=>Ok(None),
            Err(e)=>Err(e).context("Windows could not read the saved key. It has not been erased; retry instead of re-entering it"),
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    config: AiSettings,
    verified: String,
    approvals: Vec<String>,
}
#[derive(Debug, Serialize)]
pub struct SettingsView {
    pub config: AiSettings,
    pub key_saved: bool,
    pub vision_verified: bool,
    pub readiness_message: String,
}
fn read(root: &Path) -> Result<Saved> {
    let path = root.join("ai-settings.json");
    if !path.exists() {
        return Ok(Saved::default());
    }
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn write(root: &Path, saved: &Saved) -> Result<()> {
    fs::create_dir_all(root)?;
    let path = root.join("ai-settings.json.tmp");
    fs::write(&path, serde_json::to_vec_pretty(saved)?)?;
    fs::rename(path, root.join("ai-settings.json"))?;
    Ok(())
}
pub fn get(root: &Path) -> Result<SettingsView> {
    let saved = read(root)?;
    let secret = saved.config.saved_secret()?;
    let verified = secret.as_ref().is_some_and(|s| {
        let fp = saved.config.fingerprint_for(s);
        saved.verified == fp
            || saved.approvals.contains(&fp)
            || saved.verified == saved.config.legacy_fingerprint_for(s)
    });
    let readiness_message = if saved.config.is_local() {
        if !crate::local_engine::status().model_ready {
            "Download the built-in local model in Settings. It then runs fully offline."
        } else if !verified {
            "Test the built-in local model in Settings."
        } else {
            "Ready — using the built-in local model. Nothing leaves this PC."
        }
    } else if saved.config.model.is_empty() {
        "Choose a vision model once in Settings. Any saved API key is retained."
    } else if secret.is_none() {
        "Add an API key once in Settings for this provider."
    } else if !verified {
        "API key saved. Save and verify the selected vision model in Settings."
    } else if !saved.config.upload_consent {
        "API key and model saved. Allow slide-image uploads in Settings."
    } else {
        "Ready — using your saved provider, model and API key."
    }
    .into();
    Ok(SettingsView {
        key_saved: secret.is_some(),
        vision_verified: verified,
        readiness_message,
        config: saved.config,
    })
}
pub fn save(root: &Path, mut config: AiSettings, secret: &str) -> Result<SettingsView> {
    config.normalize()?;
    let mut old = read(root)?;
    if let Ok(Some(secret)) = old.config.saved_secret() {
        let fp = old.config.fingerprint_for(&secret);
        if (old.verified == fp || old.verified == old.config.legacy_fingerprint_for(&secret))
            && !old.approvals.contains(&fp)
        {
            old.approvals.push(fp);
        }
    }
    if !secret.is_empty() && !config.is_local() {
        ensure!(
            secret.len() <= 4096 && !secret.contains(['\r', '\n', '\0']),
            "Invalid API key characters or length"
        );
        keyring::Entry::new("PPT2Vid Studio", &config.key_slot())?.set_password(secret)?;
    }
    let verified = config
        .saved_secret()?
        .map(|s| config.fingerprint_for(&s))
        .filter(|fp| old.approvals.contains(fp))
        .unwrap_or_default();
    if old.approvals.len() > 32 {
        old.approvals.drain(..old.approvals.len() - 32);
    }
    write(
        root,
        &Saved {
            config,
            verified,
            approvals: old.approvals,
        },
    )?;
    get(root)
}
pub fn verify(root: &Path) -> Result<SettingsView> {
    let mut saved = read(root)?;
    saved.config.normalize()?;
    let tested = saved.config.fingerprint()?;
    // Probe uses a synthetic image, not a user's slide.
    crate::vision::test_vision(&saved.config)?;
    saved = read(root)?;
    ensure!(
        saved.config.fingerprint()? == tested,
        "Settings changed during the test. Test the current model again."
    );
    saved.verified = tested;
    if !saved.approvals.contains(&saved.verified) {
        saved.approvals.push(saved.verified.clone());
    }
    write(root, &saved)?;
    get(root)
}
pub fn ready(root: &Path) -> Result<AiSettings> {
    let view = get(root)?;
    if view.config.is_local() {
        ensure!(
            crate::local_engine::status().model_ready,
            "Open Settings and download the built-in local model first"
        );
    }
    ensure!(
        view.key_saved,
        "Open Settings and save your provider API key"
    );
    ensure!(
        view.vision_verified,
        "Open Settings and test a vision-capable model before generating video"
    );
    ensure!(
        view.config.upload_consent,
        "Allow slide screenshots and notes to be sent to your provider in Settings"
    );
    Ok(view.config)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "temporary Windows credential"]
    fn legacy_settings_and_same_key_survive_save_and_restart_without_retesting() {
        let mock = crate::vision_test_server::MockVision::start(true);
        let root = std::env::temp_dir().join(format!("ppt2vid-persist-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let config = mock.config.clone();
        write(
            &root,
            &Saved {
                config: config.clone(),
                verified: config.legacy_fingerprint_for("temporary-mock-vision-key"),
                approvals: vec![],
            },
        )
        .unwrap();
        assert!(get(&root).unwrap().vision_verified);
        assert!(
            save(&root, config.clone(), "temporary-mock-vision-key")
                .unwrap()
                .vision_verified
        );
        let mut preferences = config.clone();
        preferences.output_format = "schema".into();
        preferences.output_dir = root.join("output").to_string_lossy().into_owned();
        assert!(save(&root, preferences, "").unwrap().vision_verified);
        assert!(ready(&root).is_ok());
        let mut changed = config.clone();
        changed.model = "another-model".into();
        assert!(!save(&root, changed, "").unwrap().vision_verified);
        assert!(save(&root, config.clone(), "").unwrap().vision_verified);
        assert!(get(&root).unwrap().key_saved);
        assert!(
            !save(&root, config, "different-temporary-key")
                .unwrap()
                .vision_verified
        );
        assert_eq!(mock.requests.lock().unwrap().len(), 0);
    }
    #[test]
    fn custom_urls_and_provider_credentials_are_scoped() {
        let mut cfg = AiSettings {
            provider: "custom".into(),
            base_url: "https://example.com/v1/chat/completions/".into(),
            model: "org/vision-model".into(),
            ..Default::default()
        };
        cfg.normalize().unwrap();
        assert_eq!(cfg.base_url, "https://example.com/v1");
        let first = cfg.key_slot();
        cfg.base_url = "https://other.example/v1".into();
        assert_ne!(first, cfg.key_slot());
        for url in [
            "http://remote.example/v1",
            "https://key:secret@example.com/v1",
            "https://example.com/v1?key=secret",
            "file:///tmp/key",
        ] {
            cfg.base_url = url.into();
            assert!(cfg.normalize().is_err());
        }
        cfg.base_url = "http://127.0.0.1:1234/v1".into();
        cfg.normalize().unwrap();
    }
    #[test]
    fn built_in_local_model_needs_no_key_and_is_forced_to_loopback() {
        let mut cfg = AiSettings {
            provider: "local".into(),
            base_url: "https://evil.example/v1".into(),
            model: "anything".into(),
            output_format: "prompt".into(),
            upload_consent: false,
            ..Default::default()
        };
        cfg.normalize().unwrap();
        assert!(cfg.is_local());
        assert_eq!(cfg.base_url, crate::local_engine::BASE_URL);
        assert!(cfg.base_url.starts_with("http://127.0.0.1:"));
        assert_eq!(cfg.model, crate::local_engine::MODEL_ID);
        assert_eq!(cfg.output_format, "schema");
        assert!(cfg.upload_consent);
        assert_eq!(cfg.secret().unwrap(), "local");
        assert!(cfg.saved_secret().unwrap().is_some());
    }
    #[test]
    #[ignore = "reads the native Windows credential store"]
    fn settings_persist_without_a_key_or_false_vision_approval() {
        let root = std::env::temp_dir().join(format!("ppt2vid-config-{}", uuid::Uuid::new_v4()));
        let config = AiSettings {
            provider: "custom".into(),
            base_url: format!("https://{}.invalid/v1", uuid::Uuid::new_v4()),
            model: "test-vision".into(),
            upload_consent: true,
            ..Default::default()
        };
        let view = save(&root, config.clone(), "").unwrap();
        assert_eq!(view.config, config);
        assert!(!view.vision_verified);
        assert!(!view.key_saved);
        assert!(ready(&root).is_err());
        assert_eq!(get(&root).unwrap().config.model, "test-vision");
    }
}
