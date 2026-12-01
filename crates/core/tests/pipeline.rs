//! End-to-end checks against the real `omp` CLI. They self-skip when `omp` is
//! absent (CI runners) or the probe endpoint is unreachable.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use omp_manager_core::models::{ModelConfig, ModelsFile, Provider};
use omp_manager_core::{actions, omp, probe, store};

fn omp_available() -> bool {
    Command::new("omp")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn scratch_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "omp-manager-e2e-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

const BASE: &str = r#"providers:
  alpha:
    baseUrl: http://127.0.0.1:9/v1
    api: openai-completions
    apiKey: sk-alpha
    models:
      - id: alpha-1
        name: Alpha One
  beta:
    baseUrl: http://127.0.0.1:9/v1
    api: openai-completions
    apiKey: sk-beta
"#;

fn provider(id: &str, api: &str, model: Option<&str>) -> Provider {
    Provider {
        id: id.into(),
        name: Some(id.into()),
        base_url: Some("http://127.0.0.1:9/v1".into()),
        api: Some(api.into()),
        api_key: Some(format!("sk-{id}")),
        models: model
            .map(|m| {
                vec![ModelConfig {
                    id: m.into(),
                    ..ModelConfig::default()
                }]
            })
            .unwrap_or_default(),
        ..Provider::default()
    }
}

#[test]
fn save_delete_and_rollback_against_real_omp() {
    if !omp_available() {
        eprintln!("skipping: omp not on PATH");
        return;
    }
    let dir = scratch_dir();
    // SAFETY: this test is the only one touching the process environment.
    unsafe { std::env::set_var("PI_CODING_AGENT_DIR", &dir) };
    let path = dir.join("models.yml");
    fs::write(&path, BASE).unwrap();

    let before = omp::catalog().expect("catalog before");
    assert!(before.providers.iter().any(|p| p == "alpha"));

    // Save a provider with a model: omp must see it afterwards.
    actions::save_provider(&path, &provider("gamma", "openai-completions", Some("gamma-1")))
        .expect("save gamma");
    let after = omp::catalog().expect("catalog after save");
    assert!(after.has_selector("gamma", "gamma-1"));
    assert!(after.providers.iter().any(|p| p == "alpha"));

    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("gamma"));
    assert!(text.contains("alpha"));

    let backups: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains(".bak-"))
        .collect();
    assert!(!backups.is_empty(), "save must leave a backup");

    // A schema-broken provider must be rolled back, leaving the file intact.
    let snapshot = fs::read_to_string(&path).unwrap();
    let err = actions::save_provider(&path, &provider("broken", "not-a-real-api", Some("broken-1")))
        .unwrap_err();
    assert!(!err.is_empty());
    assert_eq!(fs::read_to_string(&path).unwrap(), snapshot);
    assert!(ModelsFile::parse(&snapshot).unwrap().provider("broken").is_none());

    // Delete removes exactly one provider.
    actions::delete_provider(&path, "alpha").expect("delete alpha");
    let final_cfg = ModelsFile::load(&path).unwrap().unwrap();
    let ids: Vec<_> = final_cfg.providers().into_iter().map(|p| p.id).collect();
    assert!(!ids.iter().any(|i| i == "alpha"));
    assert!(ids.iter().any(|i| i == "gamma"));

    // Deleting something absent is an error, not a silent success.
    assert!(actions::delete_provider(&path, "nope").is_err());

    assert!(store::backup_path(&path).to_string_lossy().contains(".bak-"));
}

#[test]
fn probe_classifies_unauthorized() {
    // A reachable gateway with no credentials: 401 is the expected result.
    // Unreachable from CI, where this test has nothing to assert.
    match probe::fetch_models("http://192.168.8.6:3425/v1", "sk-definitely-invalid") {
        Ok(_) => eprintln!("skipping: endpoint accepted a bogus key"),
        Err(probe::ProbeError::Unauthorized) => {}
        Err(e @ probe::ProbeError::Network(_) | e @ probe::ProbeError::Timeout) => {
            eprintln!("skipping: endpoint unreachable ({e:?})")
        }
        Err(e) => panic!("unexpected probe result: {e:?}"),
    }
}

#[test]
fn probe_reports_network_failure_for_dead_endpoint() {
    match probe::fetch_models("http://127.0.0.1:9/v1", "sk-x") {
        Err(probe::ProbeError::Network(_)) | Err(probe::ProbeError::Timeout) => {}
        other => panic!("expected network error, got {other:?}"),
    }
}
