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

### Stack skills

`.claude/skills/<name>/` holds one skill per technology stack this project depends on. Read the matching skill before touching that stack's files.

| Stack | Skill | Read it before |
|---|---|---|
| shadcn/ui | `.claude/skills/shadcn/SKILL.md` | adding or editing anything under `src/components/ui/`, or composing UI in `src/*.tsx` |

**Adding a stack means adding a skill.** Whenever this project takes on a new technology, in the same change:

1. Look for an official or maintained skill for it (`skills.sh`, the vendor's repo under `skills/`, or a `SKILL.md` in its docs site).
2. Copy it into `.claude/skills/<name>/`, keeping `SKILL.md` and its `rules/` intact. Fix only import paths that differ from this repo's aliases.
3. Add a row to the table above with the trigger condition.
4. Note it under `## [Unreleased]` in `CHANGELOG.md`.

If no skill exists for a stack, write a short one: what the stack is, the version pinned in this repo, the commands that matter, and the mistakes already made here. Vendored skills are refreshed by re-copying from upstream; record the source commit so a diff is possible.

### Issue tracker

GitHub Issues in `moxi-2534/omp-manager`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` + `docs/adr/`. See `docs/agents/domain.md`.
