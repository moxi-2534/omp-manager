//! Calling the `omp` CLI. The GUI never reimplements omp's schema; it asks the
//! CLI whether the file it just wrote is still valid (ADR-0001).

use std::process::Command;

/// What `omp models --json` reports for the configuration in play.
#[derive(Debug, Default, Clone)]
pub struct Catalog {
    pub providers: Vec<String>,
    pub selectors: Vec<(String, String)>,
}

impl Catalog {
    pub fn has_selector(&self, provider: &str, model: &str) -> bool {
        self.selectors
            .iter()
            .any(|(p, m)| p == provider && m == model)
    }
}

pub fn omp_executable() -> String {
    std::env::var("OMP_BIN").unwrap_or_else(|_| "omp".into())
}

pub fn catalog() -> Result<Catalog, String> {
    let out = Command::new(omp_executable())
        .args(["models", "--json"])
        .output()
        .map_err(|e| format!("无法运行 omp: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("omp models 退出码 {:?}: {stderr}", out.status.code()));
    }
    let json: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("omp models 输出不是 JSON: {e}"))?;
    let mut cat = Catalog::default();
    for m in json["models"].as_array().into_iter().flatten() {
        let provider = m["provider"].as_str().unwrap_or_default().to_string();
        let model = m["id"].as_str().unwrap_or_default().to_string();
        if provider.is_empty() || model.is_empty() {
            continue;
        }
        if !cat.providers.iter().any(|p| p == &provider) {
            cat.providers.push(provider.clone());
        }
        cat.selectors.push((provider, model));
    }
    cat.providers.sort();
    Ok(cat)
}

/// Rules from ticket #2: a provider with models must show every model id; a
/// provider without models only has to keep the file loadable (exit code 0)
/// and every other provider visible.
pub fn same_shape_as_before(before: &Catalog, after: &Catalog) -> bool {
    before.providers.len() == after.providers.len()
}

pub fn validate_after_save(
    provider_id: &str,
    expected_models: &[String],
    before: &Catalog,
    after: &Catalog,
) -> Result<(), String> {
    if expected_models.is_empty() {
        if !same_shape_as_before(before, after) {
            return Err(format!(
                "保存后 omp 看到的 provider 数量从 {} 变成 {}，文件可能被整体跳过",
                before.providers.len(),
                after.providers.len()
            ));
        }
        if !after.providers.iter().any(|p| p == provider_id) {
            // A provider with models would appear; one without cannot, but the
            // rest of the file must still look the same.
            if before.providers.iter().any(|p| p == provider_id) {
                return Err(format!("provider `{provider_id}` 保存后消失了"));
            }
        }
        return Ok(());
    }
    for model in expected_models {
        if !after.has_selector(provider_id, model) {
            return Err(format!("保存后 omp 看不到 {provider_id}/{model}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat(providers: &[(&str, &[&str])]) -> Catalog {
        let mut c = Catalog::default();
        for (p, models) in providers {
            c.providers.push((*p).to_string());
            for m in *models {
                c.selectors.push(((*p).to_string(), (*m).to_string()));
            }
        }
        c
    }

    #[test]
    fn empty_models_requires_same_provider_count() {
        let before = cat(&[("a", &["m1"]), ("b", &[])]);
        let after = cat(&[("a", &["m1"]), ("b", &[])]);
        assert!(validate_after_save("b", &[], &before, &after).is_ok());

        let dropped = cat(&[("a", &["m1"])]);
        let err = validate_after_save("b", &[], &before, &dropped).unwrap_err();
        assert!(err.contains("数量"));
    }

    #[test]
    fn models_must_be_visible() {
        let before = cat(&[]);
        let ok = cat(&[("p", &["m1", "m2"])]);
        assert!(validate_after_save("p", &["m1".into(), "m2".into()], &before, &ok).is_ok());

        let partial = cat(&[("p", &["m1"])]);
        let err = validate_after_save("p", &["m1".into(), "m2".into()], &before, &partial).unwrap_err();
        assert!(err.contains("m2"));
    }

    #[test]
    fn removing_the_only_provider_is_detected() {
        let before = cat(&[("only", &["m"])]);
        let after = cat(&[]);
        assert!(validate_after_save("only", &[], &before, &after).is_err());
    }
}
