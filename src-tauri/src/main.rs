use omp_manager_core::models::{self, ModelsFile, ModelConfig, Provider};
use omp_manager_core::probe::{self, ProbeError, StageResult, TestReport};
use omp_manager_core::{actions, omp};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LoadState {
    path: String,
    missing: bool,
    error: Option<String>,
    /// Wire form: `Provider` omits `id` when serialized for YAML, so the UI gets
    /// it from `models::to_wire`.
    providers: Vec<serde_json::Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TestOutcome {
    chat: String,
    chat_ok: bool,
    tools: Option<String>,
    tools_ok: bool,
}

fn path_string(path: &PathBuf) -> String {
    path.display().to_string()
}

#[tauri::command]
fn load_models() -> LoadState {
    let path = models::models_yml_path();
    match ModelsFile::load(&path) {
        Ok(None) => LoadState {
            path: path_string(&path),
            missing: true,
            error: None,
            providers: Vec::new(),
        },
        Ok(Some(file)) => LoadState {
            path: path_string(&path),
            missing: false,
            error: None,
            providers: file.providers().iter().map(models::to_wire).collect(),
        },
        Err(e) => LoadState {
            path: path_string(&path),
            missing: false,
            error: Some(e.to_string()),
            providers: Vec::new(),
        },
    }
}

#[tauri::command]
fn read_yaml() -> String {
    let path = models::models_yml_path();
    std::fs::read_to_string(path).unwrap_or_default()
}

#[tauri::command]
fn save_provider(provider: Provider) -> Result<(), String> {
    let path = models::models_yml_path();
    // The UI only knows the modelled fields, so start from the entry on disk and
    // overlay what it sent; otherwise a round trip would drop `compat`,
    // `headers`, `modelOverrides` and per-model extras.
    let existing = ModelsFile::load(&path)
        .map_err(|e| e.to_string())?
        .and_then(|file| file.provider(&provider.id));
    let merged = match existing {
        Some(target) => models::merge_known(target, &provider),
        None => provider,
    };
    actions::save_provider(&path, &merged)
}

#[tauri::command]
fn delete_provider(id: String) -> Result<(), String> {
    actions::delete_provider(&models::models_yml_path(), &id)
}

#[tauri::command]
fn save_yaml(yaml: String) -> Result<(), String> {
    actions::save_raw(&models::models_yml_path(), &yaml)
}

#[tauri::command]
fn fetch_models(base_url: String, api_key: String) -> Result<Vec<String>, String> {
    probe::fetch_models(&base_url, &api_key).map_err(|e: ProbeError| e.to_string())
}

#[tauri::command]
fn test_provider(provider: Provider, model: String) -> TestOutcome {
    let report: TestReport = probe::test_provider(&provider, &model);
    TestOutcome {
        chat: report.chat.to_string(),
        chat_ok: report.chat.is_ok(),
        tools: report.tools.as_ref().map(|s| s.to_string()),
        tools_ok: matches!(report.tools, Some(StageResult::Ok)),
    }
}

#[tauri::command]
fn default_model(model_id: String) -> ModelConfig {
    ModelConfig {
        id: model_id,
        context_window: Some(128_000),
        max_tokens: Some(8_192),
        input: Some(vec!["text".into()]),
        ..ModelConfig::default()
    }
}

#[tauri::command]
fn omp_available() -> bool {
    omp::catalog().is_ok()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            load_models,
            read_yaml,
            save_provider,
            delete_provider,
            save_yaml,
            fetch_models,
            test_provider,
            default_model,
            omp_available
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
