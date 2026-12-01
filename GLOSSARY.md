# omp-manager

A desktop manager for oh-my-pi (`omp`). It reads and writes omp's own configuration surface — providers, and later settings and modes — without reimplementing omp's schema.

## Language

### Providers

**内置 Provider**:
A model vendor defined in omp's bundled catalog (`anthropic`, `openai`, `deepseek`, …), whose credentials omp owns through its auth store.
_Avoid_: 官方 provider, 系统 provider

**自定义 Provider**:
A model vendor declared by the user under `providers:` in `models.yml`.
_Avoid_: 第三方 provider, 网关, gateway

**Coexist**:
omp's provider model: every **内置 Provider** and **自定义 Provider** lives in the configuration at once; there is no active-provider switch.
_Avoid_: 切换, switch

**连通检测**:
A real request issued against a **自定义 Provider** to decide whether endpoint, key, and model work together.
_Avoid_: 测试连接, ping

### Configuration scopes

**Profile**:
omp's native isolated config directory (`~/.omp/profiles/<name>/agent`), separating settings, credentials, and sessions.
_Avoid_: 配置, 账号, 工作区

**Mode**:
A planned lightweight overlay of MCP servers, skills, AGENTS instructions, and model roles that shares credentials and sessions; not part of v1.
_Avoid_: 场景, 工作区, 预设
