# omp-manager
[oh-my-pi](https://github.com/can1357/oh-my-pi)（`omp`）的桌面管理面板：管理 `models.yml` 里的自定义 provider，不再手写 YAML。

技术栈：Tauri 2 + React 19 + Tailwind 4 + shadcn/ui（Radix），后端是 Rust。

## 能力

- 列出所有自定义 provider：ID、名称、接口地址、协议、模型数
- 新增、编辑、复制、删除 provider（删除需二次确认）
- 从 `{baseUrl}/models` 拉取模型列表，勾选后写入
- 连通检测：先测 chat，再测 tool 调用，结果按 401 / 404 / 无 tool 支持 / 超时分类
- 高级 YAML 编辑器：直接改整份文件
- 每次保存先备份、原子写入，再用 `omp models --json` 校验；`omp` 拒绝时自动回滚
- 保存时保留 `compat`、`headers`、`modelOverrides` 等未建模字段

只读写用户级 `~/.omp/agent/models.yml`；内置 provider、profile、项目级 `.omp/` 都不在范围内。

## 运行

需要 Rust（1.100+）、Node 22+、pnpm、Visual Studio C++ Build Tools，以及 Windows 上的 WebView2 运行时。

```bash
pnpm install
pnpm build                        # 前端产物进 dist/，Rust 构建会嵌入它
scripts\msvc.bat cargo build -p omp-manager
./target/debug/omp-manager.exe
```

Git Bash 下 `link` 会遮住 MSVC 的 `link.exe`，所以本地构建统一走 `scripts\msvc.bat`（GitHub Actions 上不需要）。

## 测试

```bash
scripts\msvc.bat cargo test -p omp-manager-core
```

19 个单元测试加 3 个端到端测试。端到端测试会真的调用 `omp`；`omp` 不在 PATH 时自动跳过。探测测试连不上局域网网关时也跳过，所以 CI 上不会红。

## 结构

```
crates/core     后端逻辑，无 GUI 依赖：models.yml 读写、备份/回滚、omp CLI 桥接、HTTP 探测
src-tauri       Tauri 命令层与窗口配置
src             React 前端；src/components/ui 是 shadcn/ui 组件
docs/adr        架构决策记录
```

`crates/core` 不依赖 Tauri，换 UI 框架时不用重写。

## 设计决策

- [ADR-0001](docs/adr/0001-thin-shell-cli-as-source-of-truth.md)：只做 `omp` CLI 的薄壳，不重实现它的 schema
- [ADR-0002](docs/adr/0002-tauri-react-shadcn-instead-of-gpui.md)：从 GPUI 换成 Tauri + React；GPUI 版本留在 `archive/gpui-v1` 分支

## 许可

MIT