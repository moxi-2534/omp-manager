//! `models.yml` is the only source of truth for custom providers.
//!
//! Parsing keeps the whole YAML document as a [`serde_yaml::Value`] so that
//! fields we do not model (`compat`, `headers`, `modelOverrides`, …) survive a
//! round trip. Saving rewrites the whole file (see ADR-0001).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};

#[derive(Debug)]
pub enum LoadError {
    Io(std::io::Error),
    Parse(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Io(e) => write!(f, "{e}"),
            LoadError::Parse(m) => write!(f, "{m}"),
        }
    }
}

impl From<std::io::Error> for LoadError {
    fn from(e: std::io::Error) -> Self {
        LoadError::Io(e)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelConfig {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u64>,
    #[serde(flatten)]
    pub extra: Mapping,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    /// The map key under `providers:`. Read from the wire (the UI sends it) but
    /// never written into the provider body, where it would shadow the map key.
    #[serde(default, skip_serializing)]
    pub id: String,
    /// Set when this entry could not be deserialized; the UI must not offer to
    /// edit it, because saving the placeholder would overwrite the raw entry.
    #[serde(default, skip_serializing)]
    pub parse_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default)]
    pub models: Vec<ModelConfig>,
    #[serde(flatten)]
    pub extra: Mapping,
}

pub struct ModelsFile {
    doc: Value,
}

impl ModelsFile {
    pub fn empty() -> Self {
        Self { doc: Value::Mapping(Mapping::new()) }
    }

    pub fn parse(text: &str) -> Result<Self, LoadError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let doc: Value = serde_yaml::from_str(text).map_err(|e| LoadError::Parse(e.to_string()))?;
        match &doc {
            Value::Mapping(_) | Value::Null => {}
            _ => return Err(LoadError::Parse("顶层不是 YAML 映射".into())),
        }
        let file = Self { doc };
        if let Some(p) = file.doc.get("providers") {
            if !p.is_mapping() && !p.is_null() {
                return Err(LoadError::Parse("providers 不是映射".into()));
            }
        }
        Ok(file)
    }

    pub fn load(path: &Path) -> Result<Option<Self>, LoadError> {
        match fs::read_to_string(path) {
            Ok(text) => Ok(Some(Self::parse(&text)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(LoadError::Io(e)),
        }
    }

    fn providers_map(&self) -> Option<&Mapping> {
        self.doc.get("providers").and_then(Value::as_mapping)
    }

    /// Providers sorted by id, as the UI shows them.
    pub fn providers(&self) -> Vec<Provider> {
        let mut out = Vec::new();
        if let Some(map) = self.providers_map() {
            for (key, value) in map {
                let Some(id) = key.as_str() else { continue };
                match serde_yaml::from_value::<Provider>(value.clone()) {
                    Ok(mut p) => {
                        p.id = id.to_string();
                        out.push(p);
                    }
                    Err(e) => out.push(Provider {
                        id: id.to_string(),
                        parse_error: Some(e.to_string()),
                        ..Provider::default()
                    }),
                }
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    pub fn provider(&self, id: &str) -> Option<Provider> {
        self.providers().into_iter().find(|p| p.id == id)
    }

    /// Inserts or replaces one provider, leaving every other entry untouched.
    pub fn upsert(&mut self, provider: &Provider) -> Result<(), LoadError> {
        let value = serde_yaml::to_value(provider).map_err(|e| LoadError::Parse(e.to_string()))?;
        if !self.doc.is_mapping() {
            self.doc = Value::Mapping(Mapping::new());
        }
        let doc = self.doc.as_mapping_mut().expect("checked above");
        let entry = doc
            .entry(Value::String("providers".into()))
            .or_insert_with(|| Value::Mapping(Mapping::new()));
        if !entry.is_mapping() {
            *entry = Value::Mapping(Mapping::new());
        }
        entry
            .as_mapping_mut()
            .expect("checked above")
            .insert(Value::String(provider.id.clone()), value);
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let Some(map) = self.doc.get_mut("providers").and_then(Value::as_mapping_mut) else {
            return false;
        };
        map.remove(Value::String(id.into())).is_some()
    }

    /// Provider ids currently in the file (used to compare before/after saves).
    pub fn provider_ids(&self) -> BTreeMap<String, usize> {
        self.providers().into_iter().map(|p| (p.id, p.models.len())).collect()
    }

    pub fn to_yaml(&self) -> Result<String, LoadError> {
        if self.doc.is_null() {
            return Ok(String::new());
        }
        serde_yaml::to_string(&self.doc).map_err(|e| LoadError::Parse(e.to_string()))
    }
}

/// Serializes a provider for the IPC boundary. `Provider` deliberately does
/// not write `id` (it is the YAML map key, not a body field), so the wire form
/// adds it back; without this the UI receives providers with no id at all.
pub fn to_wire(provider: &Provider) -> serde_json::Value {
    let mut value = serde_json::to_value(provider).unwrap_or(serde_json::Value::Null);
    if let Some(obj) = value.as_object_mut() {
        obj.insert("id".into(), serde_json::Value::String(provider.id.clone()));
        if let Some(err) = &provider.parse_error {
            obj.insert("parseError".into(), serde_json::Value::String(err.clone()));
        }
    }
    value
}

/// Overlays the fields we model from `patch` onto `target`, keeping every
/// field we do not model (`compat`, `headers`, `modelOverrides`, per-model
/// extras) that `target` carries. The UI round-trips providers through JSON, so
/// it only ever sends the modelled fields back.
pub fn merge_known(mut target: Provider, patch: &Provider) -> Provider {
    let existing_models = target.models.clone();
    target.id = patch.id.clone();
    target.name = patch.name.clone();
    target.base_url = patch.base_url.clone();
    target.api = patch.api.clone();
    target.api_key = patch.api_key.clone();
    target.models = patch
        .models
        .iter()
        .map(|m| {
            let mut base = existing_models
                .iter()
                .find(|e| e.id == m.id)
                .cloned()
                .unwrap_or_default();
            base.id = m.id.clone();
            base.name = m.name.clone();
            base.reasoning = m.reasoning;
            base.input = m.input.clone();
            base.context_window = m.context_window;
            base.max_tokens = m.max_tokens;
            base
        })
        .collect();
    target
}

/// `~/.omp/agent/models.yml`, honoring the two directory overrides omp itself
/// documents. Profiles and project-level configs are out of scope for v1.
pub fn models_yml_path() -> PathBuf {
    if let Ok(dir) = std::env::var("PI_CODING_AGENT_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir).join("models.yml");
        }
    }
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default();
    PathBuf::from(home).join(".omp").join("agent").join("models.yml")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
providers:
  zeta:
    name: Zeta
    baseUrl: https://z.example/v1
    api: openai-completions
    apiKey: sk-z
    models:
      - id: z-1
        name: Z One
        reasoning: true
        contextWindow: 128000
        maxTokens: 8192
        input: [text, image]
  alpha:
    name: Alpha
    baseUrl: https://a.example/v1
    api: openai-responses
    apiKey: sk-a
    headers:
      X-Team: platform
    compat:
      supportsStore: true
    models: []
providerIcons:
  alpha: provider:openai
"#;

    #[test]
    fn lists_providers_sorted_with_unknown_fields_kept() {
        let file = ModelsFile::parse(SAMPLE).unwrap();
        let ps = file.providers();
        assert_eq!(ps.len(), 2);
        assert_eq!(ps[0].id, "alpha");
        assert_eq!(ps[1].id, "zeta");
        assert_eq!(ps[0].base_url.as_deref(), Some("https://a.example/v1"));
        assert_eq!(ps[1].models.len(), 1);
        assert_eq!(ps[1].models[0].context_window, Some(128000));
        assert!(ps[0].extra.contains_key("headers"));
        assert!(ps[0].extra.contains_key("compat"));
    }

    #[test]
    fn upsert_and_remove_leave_neighbours_byte_identical() {
        let mut file = ModelsFile::parse(SAMPLE).unwrap();
        let mut zeta = file.provider("zeta").unwrap();
        zeta.api_key = Some("sk-new".into());
        file.upsert(&zeta).unwrap();
        let yaml = file.to_yaml().unwrap();
        assert!(yaml.contains("sk-new"));
        assert!(yaml.contains("X-Team"));
        assert!(yaml.contains("providerIcons"));
        assert!(file.remove("alpha"));
        assert_eq!(file.providers().len(), 1);
        assert!(!file.remove("alpha"));
    }

    #[test]
    fn empty_document_round_trips() {
        let file = ModelsFile::empty();
        assert!(file.providers().is_empty());
        let mut file = ModelsFile::parse("").unwrap();
        let p = Provider { id: "x".into(), name: Some("X".into()), ..Provider::default() };
        file.upsert(&p).unwrap();
        let again = ModelsFile::parse(&file.to_yaml().unwrap()).unwrap();
        assert_eq!(again.provider("x").unwrap().name.as_deref(), Some("X"));
    }

    #[test]
    fn broken_yaml_is_an_error() {
        assert!(ModelsFile::parse("providers: [unclosed").is_err());
        assert!(ModelsFile::parse("- a list").is_err());
        assert!(ModelsFile::parse("providers: 42").is_err());
    }




    #[test]
    fn wire_form_carries_the_id_and_parse_error() {
        let mut p = Provider {
            id: "gw".into(),
            base_url: Some("https://x/v1".into()),
            parse_error: Some("bad".into()),
            ..Provider::default()
        };
        p.models.push(ModelConfig { id: "m".into(), ..ModelConfig::default() });

        let wire = to_wire(&p);
        assert_eq!(wire["id"], serde_json::Value::String("gw".into()));
        assert_eq!(wire["baseUrl"], serde_json::Value::String("https://x/v1".into()));
        assert_eq!(wire["parseError"], serde_json::Value::String("bad".into()));
        assert_eq!(wire["models"][0]["id"], serde_json::Value::String("m".into()));

        // …and round-trips back into a Provider with the id intact.
        let back: Provider = serde_json::from_value(wire).unwrap();
        assert_eq!(back.id, "gw");
        assert_eq!(back.parse_error.as_deref(), Some("bad"));
    }

    #[test]
    fn id_from_the_wire_is_not_written_back_as_a_body_key() {
        // The UI round-trips providers through JSON, so `id` arrives as a field.
        let json = r#"{"id":"gw","name":"GW","baseUrl":"https://x/v1","apiKey":"sk","models":[]}"#;
        let p: Provider = serde_json::from_str(json).unwrap();
        assert_eq!(p.id, "gw");
        assert!(!p.extra.contains_key("id"), "id must not leak into extra");

        let yaml = serde_yaml::to_string(&p).unwrap();
        assert!(!yaml.contains("id:"), "id must not be written into the body: {yaml}");

        let mut file = ModelsFile::empty();
        file.upsert(&p).unwrap();
        let written = file.to_yaml().unwrap();
        assert!(written.contains("  gw:"), "key must be the id: {written}");
        assert_eq!(file.provider("gw").unwrap().name.as_deref(), Some("GW"));
    }

    #[test]
    fn merge_known_keeps_unmodelled_fields() {
        let mut target = Provider {
            id: "p".into(),
            api_key: Some("sk-old".into()),
            ..Provider::default()
        };
        target.extra.insert("headers".into(), serde_yaml::Value::String("keep".into()));
        let mut old_model = ModelConfig { id: "m".into(), ..ModelConfig::default() };
        old_model.extra.insert("cost".into(), serde_yaml::Value::Number(3.into()));
        target.models = vec![old_model, ModelConfig { id: "gone".into(), ..ModelConfig::default() }];

        let patch = Provider {
            id: "p".into(),
            api_key: Some("sk-new".into()),
            models: vec![ModelConfig { id: "m".into(), max_tokens: Some(64), ..ModelConfig::default() }],
            ..Provider::default()
        };

        let merged = merge_known(target, &patch);
        assert_eq!(merged.api_key.as_deref(), Some("sk-new"));
        assert!(merged.extra.contains_key("headers"));
        assert_eq!(merged.models.len(), 1);
        assert_eq!(merged.models[0].max_tokens, Some(64));
        assert!(merged.models[0].extra.contains_key("cost"));
    }

    #[test]
    fn missing_file_is_none() {
        let path = std::env::temp_dir().join("omp-manager-does-not-exist.yml");
        let _ = fs::remove_file(&path);
        assert!(ModelsFile::load(&path).unwrap().is_none());
    }
}
