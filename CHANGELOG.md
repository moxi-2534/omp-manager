# Changelog

本项目在**每次提交**时更新本文件：把改动记到 `## [Unreleased]` 下面；发布时把该段改名为目标版本。

不是每次改动都要提交 —— UI 频繁调整可以攒几处再一起提交，但只要提交，就要在本文件留一行。

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。分类只用 `Added` / `Changed` / `Fixed` / `Removed`。

## [Unreleased]

### Added

- 发布流水线：tag 推送后自动从本文件抽取对应版本章节作为 Release 正文，末尾附 Full Changelog 对比链接；带 `-` 的预发布 tag（如 `v0.2.0-rc.1`）自动标为 prerelease。

## [0.1.0] - 2026-12-05

### Added

- Tauri 2 + React 19 + Tailwind 4 + shadcn/ui 的 provider 管理面板（GPUI 版本归档在 `archive/gpui-v1`）。
- 列表：自定义 provider 的 ID、名称、接口地址、协议、模型数；解析不了的条目只允许删除。
- 新增、编辑、复制、删除 provider，删除走确认弹窗。
- 从 `{baseUrl}/models` 拉取模型列表，兼容 `data[]`、`models[]` 和裸数组。
- 连通检测：chat 与 tool 调用两级，结果按 401 / 404 / 无 tool 支持 / 超时分类。
- 高级 YAML 编辑器，直接编辑整份 `models.yml`。
- 每次保存先备份、原子写入，再用 `omp models --json` 校验，`omp` 拒绝时自动回滚；未建模字段（`compat`、`headers`、`modelOverrides`）在保存后保持不变。
- CI：Windows 构建与测试并上传产物，macOS 与 Ubuntu 仅 `cargo check`。

### Fixed

- IPC 载荷不带 `id` 导致保存后 key 变成空串、删除找不到目标。
- 编辑表单回填上一次打开时残留的值。
- 编辑会抹掉 `compat`、`headers` 等未建模字段。
- macOS 与 Linux 构建因缺少 `icon.png` 失败。
