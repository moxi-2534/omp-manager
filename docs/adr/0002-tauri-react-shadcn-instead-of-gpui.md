# 0002: Tauri + React + shadcn/ui instead of GPUI

Status: accepted

v1 shipped on gpui-kit (GPUI) and was replaced by Tauri 2.13 with a React 19 + Tailwind 4 + shadcn/ui (Radix) frontend; the GPUI implementation is kept on the `archive/gpui-v1` branch. The deciding factor was the next release's shape — a settings browser, mode management and usage panels are form- and layout-heavy, where HTML/CSS is several times faster to build and can be tested end-to-end with a browser driver, while GPUI needed hand-written layouts, had a 0.x API that changed weekly, and its Windows rendering path was not covered by upstream CI. The Rust backend is unchanged: `crates/core` still owns `models.yml`, the `omp` CLI bridge and the HTTP probes, and the Tauri layer is a thin command surface over it, so only the view was rewritten. The cost accepted: the executable now needs the WebView2 runtime and a Node/pnpm toolchain for the frontend build.

Consequences: local builds need `pnpm build` before `cargo build -p omp-manager` (the Rust build embeds `dist/`); CI installs Node in every job; UI behaviour is verifiable through the WebView's debugging port.
