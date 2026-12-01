//! Non-GUI logic: reading and writing omp's `models.yml`, calling the `omp`
//! CLI for validation, HTTP probes, and the Chinese UI strings.

pub mod actions;
pub mod i18n;
pub mod models;
pub mod omp;
pub mod probe;
pub mod store;

pub use models::{LoadError, ModelConfig, ModelsFile, Provider};
