# omp-manager

Desktop manager for [oh-my-pi](https://github.com/can1357/oh-my-pi) (`omp`): profiles, providers, and settings, in one GUI.

The app is a thin shell over the `omp` CLI. It reads state from `omp config list --json`, `omp models --json`, and the `~/.omp` tree, and writes through `omp config`, `models.yml`, and profile directories. It does not reimplement omp's settings schema.

## Agent skills

### Issue tracker

GitHub Issues in `moxi-2534/omp-manager`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` + `docs/adr/`. See `docs/agents/domain.md`.
