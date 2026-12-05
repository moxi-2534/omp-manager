# omp-manager

Desktop manager for [oh-my-pi](https://github.com/can1357/oh-my-pi) (`omp`): custom providers in `models.yml`, in one GUI.

Tauri 2 + React 19 + Tailwind 4 + shadcn/ui. The backend is a thin command surface over the `omp` CLI: it reads `omp models --json` and the `~/.omp` tree, and writes `models.yml` through a backup → atomic write → `omp` validation → rollback pipeline. It does not reimplement omp's settings schema.

## Layout

- `crates/core` — backend logic with no GUI dependency; all tests live here.
- `src-tauri` — Tauri commands, window and capabilities.
- `src` — React frontend; `src/components/ui` holds the shadcn/ui components.
- `scripts/msvc.bat` — runs a command inside the Visual Studio environment (Git's `link.exe` otherwise shadows MSVC's on PATH).

## Build

```bash
pnpm install && pnpm build          # frontend; the Rust build embeds dist/
scripts\msvc.bat cargo test -p omp-manager-core
scripts\msvc.bat cargo build -p omp-manager
```

## commit

### Edit ChangeLog

Every commit updates `CHANGELOG.md`: add the change under `## [Unreleased]`, using only the `Added` / `Changed` / `Fixed` / `Removed` categories.

Not every change needs a commit — UI work can be batched across several edits — but once you commit, the changelog gets a line. At release time `scripts/release-notes.mjs` turns the `Unreleased` block into the GitHub Release body, so a version with no section fails the release job on purpose.

## Agent skills

### Issue tracker

GitHub Issues in `moxi-2534/omp-manager`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` + `docs/adr/`. See `docs/agents/domain.md`.
