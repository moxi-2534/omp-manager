//! Save/delete orchestration shared by the UI. Everything that touches
//! `models.yml` goes through here so the backup → write → validate → rollback
//! pipeline has exactly one implementation (ADR-0001).

use std::path::Path;

use crate::models::{ModelsFile, Provider};
use crate::{omp, store};

pub fn save_provider(path: &Path, provider: &Provider) -> Result<(), String> {
    let before = omp::catalog().map_err(|e| format!("保存前无法确认 omp 状态：{e}"))?;
    let mut file = ModelsFile::load(path)
        .map_err(|e| e.to_string())?
        .unwrap_or_else(ModelsFile::empty);
    file.upsert(provider).map_err(|e| e.to_string())?;
    let yaml = file.to_yaml().map_err(|e| e.to_string())?;
    let ids: Vec<String> = provider.models.iter().map(|m| m.id.clone()).collect();
    store::commit(path, &yaml, || {
        let after = omp::catalog()?;
        omp::validate_after_save(&provider.id, &ids, &before, &after)
    })
    .map_err(|e| e.to_string())
}

pub fn delete_provider(path: &Path, id: &str) -> Result<(), String> {
    let before = omp::catalog().map_err(|e| format!("删除前无法确认 omp 状态：{e}"))?;
    let mut file = ModelsFile::load(path)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "models.yml 不存在".to_string())?;
    if !file.remove(id) {
        return Err(format!("provider `{id}` 不存在"));
    }
    let yaml = file.to_yaml().map_err(|e| e.to_string())?;
    store::commit(path, &yaml, || {
        let after = omp::catalog()?;
        if after.providers.len() > before.providers.len() {
            return Err(format!(
                "删除后 omp 看到的 provider 变成了 {} 个",
                after.providers.len()
            ));
        }
        Ok(())
    })
    .map_err(|e| e.to_string())
}

/// The advanced editor: validate the YAML locally first, then with `omp`.
pub fn save_raw(path: &Path, yaml: &str) -> Result<(), String> {
    ModelsFile::parse(yaml).map_err(|e| format!("YAML 无效：{e}"))?;
    store::commit(path, yaml, || omp::catalog().map(|_| ())).map_err(|e| e.to_string())
}
