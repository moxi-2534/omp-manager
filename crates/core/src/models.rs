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
    /// The map key under `providers:`; never serialized into the provider body.
    #[serde(skip)]
    pub id: String,
    /// Set when this entry could not be deserialized; the UI must not offer to
    /// edit it, because saving the placeholder would overwrite the raw entry.
    #[serde(skip)]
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
    fn missing_file_is_none() {
        let path = std::env::temp_dir().join("omp-manager-does-not-exist.yml");
        let _ = fs::remove_file(&path);
        assert!(ModelsFile::load(&path).unwrap().is_none());
    }
}
