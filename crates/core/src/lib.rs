//! Backend logic for the Tauri app: reading and writing omp's `models.yml`,
//! calling the `omp` CLI for validation, and HTTP probes.

pub mod actions;
pub mod models;
pub mod omp;
pub mod probe;
pub mod store;

pub use models::{LoadError, ModelConfig, ModelsFile, Provider};
