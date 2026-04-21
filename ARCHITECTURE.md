# APL-CLI 项目架构说明文档

## 1. 项目概述

APL-CLI 是一个用 Rust 编写的 Apollo 配置中心命令行工具，版本 `0.3.1`，二进制名称为 `apl`。它的核心场景是在 AI 辅助编程中，让开发者和 AI Agent 能直接从终端读取/管理 Apollo 动态配置，避免依赖占位符或默认值。

- 语言：Rust (edition 2021)
- 许可证：MIT
- 仓库：https://github.com/RickSuuu/apl-cli

## 2. 目录结构

```
apl-cli/
├── .agents/
│   └── skills/
│       └── apl-cli-release/
│           └── SKILL.md            # AI Agent 发版自动化 Skill
├── .github/
│   └── workflows/
│       └── release.yml             # CI：tag 触发 → 多平台编译 → GitHub Release
├── skills/
│   └── apl-cli/
│       ├── SKILL.md                # AI Agent 使用 apl 的 Skill 定义（独立版本号）
│       └── references/
│           └── setup.md            # Skill 引用的安装引导文档
├── src/
│   ├── main.rs                     # 程序入口
│   ├── cli.rs                      # 命令行参数定义（clap derive）
│   ├── config.rs                   # 配置文件加载与多源优先级合并
│   ├── client.rs                   # Apollo Open API HTTP 客户端（含限流）
│   ├── models.rs                   # API 请求/响应数据模型
│   ├── output.rs                   # 输出格式化（text 表格 / JSON）
│   ├── commands.rs                 # 所有子命令的业务逻辑实现
│   └── upgrade.rs                  # 版本检查、自动升级、Skill 同步
├── Cargo.toml                      # Rust 项目配置与依赖
├── Cargo.lock                      # 依赖锁定文件
├── install.sh                      # 一键安装脚本（macOS/Linux）
├── .gitignore
├── LICENSE
├── README.md
└── README.zh-CN.md
```

## 3. 核心模块详解

### 3.1 `main.rs` — 入口

职责极简：
1. 用 `clap::Parser` 解析命令行参数
2. 调用 `commands::execute()` 执行对应子命令
3. 非 `upgrade` 命令执行后，调用 `upgrade::check_version_hint()` 做后台版本检查提示

错误处理统一在此层：打印红色错误信息并以 exit code 1 退出。

### 3.2 `cli.rs` — 命令行定义

基于 `clap` derive 宏定义所有 CLI 参数和子命令：

- 全局参数（所有子命令共享）：`--portal-url`, `--token`, `--env`, `--app-id`, `--cluster`, `--qps`, `--format`
- 子命令枚举 `Commands`：
  | 子命令 | 功能 |
  |--------|------|
  | `Init` | 生成 `.apollo-cli.toml` 配置文件 |
  | `Show` | 显示当前配置（token 脱敏），支持按字段查询 |
  | `Envs` | 列出所有环境和集群 |
  | `Ns` | 列出所有 Namespace |
  | `Get` | 读取配置，支持单 key、多 key（`--keys`）、全量 |
  | `Set` | 创建或更新配置项（PRO 环境禁写） |
  | `Delete` | 删除配置项（PRO 环境禁写） |
  | `Publish` | 发布 Namespace 变更（PRO 环境禁写） |
  | `Upgrade` | 升级到最新版本 |

- 输出格式 `OutputFormat`：`Text`（表格）和 `Json`

### 3.3 `config.rs` — 配置管理

两层抽象：

1. **`AplConfig`**：对应 `.apollo-cli.toml` 文件的序列化/反序列化结构体，提供 `load()` / `save()` / `exists()` 方法。

2. **`Resolved`**：完全解析后的配置，所有必填字段已填充。优先级链：
   ```
   CLI 参数 > 环境变量（clap env 特性） > 配置文件 > 默认值
   ```
   - `portal_url`、`token`、`app_id` 为必填，缺失时报错并提示 `apl init`
   - `env` 默认 `UAT`，`cluster` 默认 `default`，`operator` 默认 `apollo`
   - `is_pro()` 方法判断是否为生产环境（PRO/PROD/PRODUCTION），用于写操作拦截

### 3.4 `client.rs` — HTTP 客户端

`ApolloClient` 封装了与 Apollo Open API 的所有交互：

- 基于 `reqwest::blocking::Client`，10 秒超时
- 内置客户端限流：使用 `governor` 库的 GCRA 算法，默认 10 QPS
- API 分为读和写两组：
  - 读：`env_clusters()`, `list_namespaces()`, `get_namespace()`, `get_item()`, `try_get_item()`
  - 写：`create_item()`, `update_item()`, `delete_item()`, `publish()`
- 统一的错误格式化：401/403/404 有专门的友好提示
- `try_get_item()` 在 404 时返回 `None` 而非报错，用于 set 命令判断 key 是否已存在

### 3.5 `models.rs` — 数据模型

纯数据结构，使用 `serde` 的 `camelCase` 重命名与 Apollo API JSON 对齐：

- 响应模型：`EnvCluster`, `NamespaceInfo`, `ConfigItem`, `ReleaseInfo`
- 请求模型：`CreateItemRequest`, `UpdateItemRequest`, `PublishRequest`

### 3.6 `output.rs` — 输出格式化

根据 `OutputFormat` 枚举决定输出方式：

- `Text`：使用 `colored` 库输出带颜色的对齐表格
- `Json`：使用 `serde_json::to_string_pretty` 输出结构化 JSON（AI Agent 推荐格式）

提供 4 个输出函数：`namespaces()`, `items()`, `single_item()`, `env_clusters()`

### 3.7 `commands.rs` — 命令实现

所有子命令的业务逻辑集中在此，核心设计：

- `execute()` 函数做命令分发
- 写操作（set/delete/publish）有两层保护：
  1. `guard_pro_write()` — PRO 环境直接拦截
  2. `confirm()` — 交互式确认提示（`--yes` 可跳过）
- `set` 命令的智能行为：
  - 自动判断 key 是否存在（`try_get_item`）
  - 已存在且值相同则跳过
  - `--comment` 仅对新建 key 生效，更新时保留 Portal 原有备注
  - 使用 `createIfNotExists=true` 参数实现 upsert
- `show` 命令支持按字段名查询单个配置值，token 自动脱敏

### 3.8 `upgrade.rs` — 版本管理与 Skill 同步

功能最复杂的模块，包含三大功能：

1. **版本检查提示** (`check_version_hint`)：
   - 每 24 小时检查一次 GitHub Release
   - 结果缓存在 `~/.apl-cli/version-cache.json`
   - 发现新版本时在 stderr 输出一行提示

2. **升级命令** (`cmd_upgrade`)：
   - 从 GitHub Release 下载对应平台的 tar.gz
   - 解压后替换当前二进制（带备份和回滚机制）
   - 支持 4 个平台：Linux/macOS × x86_64/aarch64

3. **Skill 同步** (`sync_skill`)：
   - 升级后自动从 GitHub 仓库拉取最新 Skill 文件
   - 通过 GitHub Tree API 发现远程 `skills/` 目录下的所有 Skill
   - 比较本地和远程的 Skill 版本号（frontmatter 中的 `version:`）
   - 仅在远程版本更新时同步，同步整个 Skill 目录（不只是 SKILL.md）
   - 搜索 `~/.agents/skills/` 和 `./.agents/skills/` 两个位置

GitHub Token 获取策略：优先读 `GITHUB_TOKEN` 环境变量，其次尝试 `gh auth token` 命令。

## 4. 依赖关系

| 依赖 | 用途 |
|------|------|
| `clap` (derive + env) | 命令行参数解析，支持环境变量绑定 |
| `reqwest` (blocking, json, rustls-tls) | HTTP 客户端，使用 rustls 避免 OpenSSL 依赖 |
| `serde` + `serde_json` | JSON 序列化/反序列化 |
| `toml` | TOML 配置文件读写 |
| `anyhow` | 统一错误处理 |
| `colored` | 终端彩色输出 |
| `dialoguer` | 交互式确认提示 |
| `governor` | 客户端限流（GCRA 算法） |
| `tempfile` | 升级时的临时目录 |

Release profile 启用了 `strip`、`lto`、`opt-level = "z"` 以最小化二进制体积。

## 5. 配置优先级

```
CLI 参数 (--portal-url, --token, ...)
    ↓ 覆盖
环境变量 (APOLLO_PORTAL_URL, APOLLO_TOKEN, ...)
    ↓ 覆盖
配置文件 (.apollo-cli.toml)
    ↓ 覆盖
默认值 (env=UAT, cluster=default, operator=apollo, qps=10)
```

## 6. CI/CD 流程

推送 `v*` tag 触发 `.github/workflows/release.yml`：

1. 并行编译 4 个目标平台（Linux aarch64 使用 cross 交叉编译）
2. 打包为 `apl-<target>.tar.gz`
3. 上传 artifact 后创建 GitHub Release 并附加二进制

## 7. AI Agent 集成

项目提供两个 Skill：

1. **`skills/apl-cli/SKILL.md`**（v0.2.3）— 使用 Skill：指导 AI Agent 如何使用 `apl` 命令读写 Apollo 配置，包含命令参考、使用规则和典型工作流。
2. **`.agents/skills/apl-cli-release/SKILL.md`**（v0.1.1）— 发版 Skill：自动化版本发布流程，包括版本号计算、changelog 生成、tag 推送和 GitHub Release 创建。

## 8. 数据流

```
用户/Agent 输入命令
    ↓
cli.rs (clap 解析参数)
    ↓
commands.rs (命令分发 + 业务逻辑)
    ↓
config.rs (合并多源配置 → Resolved)
    ↓
client.rs (限流 → HTTP 请求 → Apollo Open API)
    ↓
models.rs (JSON ↔ Rust 结构体)
    ↓
output.rs (格式化输出 text/json)
    ↓
stdout (用户/Agent 消费)
```


## 9. 架构问题与改进建议

### 9.1 模块职责不清 — `commands.rs` 过于臃肿

`commands.rs` 承担了命令分发、业务逻辑、用户交互（确认提示）、输出格式化辅助（`print_item_refs`）等多重职责。随着命令增多，这个文件会持续膨胀。

建议：将每个子命令拆分为独立模块（如 `commands/get.rs`、`commands/set.rs`），`commands/mod.rs` 只做分发。`print_item_refs` 应移入 `output.rs`。

### 9.2 硬编码散落 — 缺少统一常量管理

GitHub 仓库地址、默认 QPS、默认环境名等常量分散在 `upgrade.rs`、`config.rs`、`cli.rs` 多个文件中。`DEFAULT_RATE_LIMIT_QPS` 在 `config.rs` 定义为 10，`cli.rs` 的 `default_value = "10"` 又重复了一遍，两处不同步就是 bug。

建议：集中到一个 `constants.rs` 或在 `config.rs` 中统一导出，其他模块引用。

### 9.3 错误处理粗糙 — 全靠 `anyhow` 字符串

整个项目只用 `anyhow::bail!` 和 `.context()` 做错误处理，没有自定义错误类型。这导致：
- 无法在调用方对不同错误做程序化区分（比如区分网络错误 vs 认证错误 vs 配置缺失）
- 错误信息全靠字符串拼接，重构时容易遗漏
- `client.rs` 的 `fmt_error` 把 HTTP 状态码翻译成字符串后再 `bail!`，上层无法根据状态码做重试等逻辑

建议：定义 `enum AplError`（至少区分 `ConfigMissing`、`Unauthorized`、`Forbidden`、`NotFound`、`NetworkError`、`RateLimited`），实现 `std::error::Error`，在需要的地方用 `thiserror` 派生。

### 9.4 同步阻塞 HTTP — 扩展性受限

使用 `reqwest::blocking` 做所有 HTTP 调用。当前场景够用，但如果未来需要并发请求（比如批量 get 多个 namespace），阻塞模型会成为瓶颈。

建议：短期可以不改，但如果后续有批量操作需求，考虑迁移到 `tokio` + `reqwest` async。

### 9.5 `upgrade.rs` 职责过重

这个文件同时包含：版本缓存管理、GitHub API 调用、二进制下载替换、tar 解压、Skill 同步（含 GitHub Tree API 遍历、版本比较、文件下载写入）。接近 300 行，是项目中最复杂的模块。

建议：至少拆分为：
- `upgrade.rs` — 二进制升级逻辑
- `version_check.rs` — 版本缓存与检查
- `skill_sync.rs` — Skill 同步逻辑

### 9.6 Skill 同步的健壮性不足

`sync_skill` 中：
- 下载单个文件失败时只是 `continue` 静默跳过，可能导致 Skill 目录处于半更新状态（部分文件是新版，部分是旧版）
- 没有原子性保证：如果中途断网，本地 Skill 可能损坏
- `SKILL.md` 的版本号解析依赖 YAML frontmatter 的简单字符串匹配，不是真正的 YAML 解析

建议：先下载到临时目录，全部成功后再整体替换。版本解析考虑用轻量 YAML 库。

### 9.7 平台支持不完整 — 缺少 Windows

`install.sh` 只支持 macOS/Linux，`detect_target()` 也没有 Windows 分支，CI 也不编译 Windows 目标。对于 CLI 工具来说，缺少 Windows 支持会限制用户群。

建议：CI 增加 `x86_64-pc-windows-msvc` 目标，`upgrade` 命令增加 Windows 路径处理（`.exe` 后缀等）。

### 9.8 缺少测试覆盖

整个项目只有 `upgrade.rs` 中 3 个单元测试（`is_newer`、`parse_semver`、`parse_skill_version`）。核心业务逻辑（配置合并、命令执行、输出格式化、PRO 环境拦截）完全没有测试。

建议：
- `config.rs`：测试优先级合并逻辑、`is_pro()` 判断
- `output.rs`：测试 JSON/Text 输出格式
- `commands.rs`：至少对 `guard_pro_write`、`mask_token`、`confirm` 逻辑做单元测试
- `client.rs`：可以用 `mockito` 或 `wiremock` 做 HTTP mock 测试

### 9.9 `chrono_free_title()` 返回固定字符串

`commands.rs` 中 `chrono_free_title()` 永远返回 `"apl-cli-release"`，每次发布的 title 都一样，在 Apollo Portal 中无法区分不同次发布。函数名暗示是为了避免引入 chrono 依赖，但可以用 `std::time::SystemTime` 生成时间戳。

建议：改为 `format!("apl-cli-release-{}", timestamp)` 或直接用 UNIX 时间戳。

### 9.10 配置文件路径固定为当前目录

`AplConfig::path()` 硬编码返回当前目录的 `.apollo-cli.toml`。如果用户在子目录执行命令就找不到配置。

建议：向上递归查找 `.apollo-cli.toml`（类似 `.gitignore` 的查找逻辑），或支持 `--config` 参数指定路径。
