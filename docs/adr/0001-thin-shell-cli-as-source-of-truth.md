# Thin shell over the omp CLI

Status: accepted

omp's configuration surface changes weekly (662 registered settings, 0.x releases, generated catalog), so omp-manager never reimplements it: the GUI reads `omp config list --json`, `omp models --json`, and the `~/.omp/agent` tree, and writes through `omp` commands or direct `models.yml` edits. Provider edits rewrite the whole `models.yml` rather than doing comment-preserving surgery, because the file is machine-shaped and text splicing breaks on hand-written YAML; every save takes a timestamped backup, writes atomically, then validates with `omp models --json` and restores the backup when omp rejects the file.

Considered options: parsing the provider catalog out of `omp.exe` (impossible — 279 MB single binary, catalog compiled in); reimplementing the schema (dies on the next omp release, and omp silently drops the whole custom `models.yml` on any schema error); surgical text replacement (keeps comments but is fragile); embedding the RPC session (not needed for v1).

Consequences: comments in `models.yml` are lost on save (accepted — the file has none today); `omp` must be on PATH for validation; unauthenticated built-in providers cannot be enumerated, so v1 manages only custom providers; presets, provider switching, routing, and usage stats already covered by cc-switch stay out of scope.
