# Lumen CMS

**AI 原生 CMS**——自托管、单二进制、开箱即用。WordPress 的易用与插件生态，
现代化的工程与 Agent 接口，内置 AI 与沙箱插件。建博客、企业站、文档站、
独立站、内容站都可以；行业能力由插件与主题提供。

- **内置 AI**：对话生成整站页面与完整插件（静态检查→沙箱试运行→逐项权限审批→热安装）、
  AI 翻译多语言工作流、SEO/GEO 生成、RAG 知识检索、变更审核（AI 写入先审后发）
- **沙箱插件**：插件 JS 跑在独立进程的 [Lumen](https://github.com/lucid-softworks/lumen)
  引擎里，无 fs/net/process，能力逐项审批、每次调用复检；可贡献菜单/页面/路由/
  设置/小部件/区块/字段类型/定时任务，禁用零残留；Ed25519 签名插件市场
- **成品前台**：主题 SSR（模板包）、多语言路由与 hreflang、SEO/GEO 内置
  （JSON-LD、sitemap、llms.txt、Markdown twin）、表单模块、第一方分析与归因
- **Agent 接口**：三平面 API（Admin / Agent / Delivery）+ MCP Server（对外）+
  MCP Client（接入外部工具），一份 Tool Registry 四个出口
- **内容引擎**：内容模型/19 种字段、草稿-发布双快照、版本历史、定时发布、
  媒体库、Yjs 实时协作、全文与语义检索
- **安全**：Argon2id、登录限流、TOTP 双因素、Passkey、OIDC SSO、5 角色 RBAC、
  API Key 配额、审计日志
- **部署**：Rust 单二进制（[Laravel for Rust](https://github.com/laravel/rust-framework)
  内核），默认 SQLite，PostgreSQL/S3/Redis 可选

## 快速开始

Docker 一键起（推荐）：

```bash
docker compose up -d   # http://localhost:8000，数据在 lumen-data 卷
```

或从源码（需要 Rust ≥ 1.99、Node ≥ 22）：

```bash
git clone https://github.com/levenzsh-cloud/cms.git
cd cms && ./scripts/dev.sh        # 构建并启动 http://localhost:8000
```

前台 `/`，后台 `/admin`。首次打开后台引导创建 Owner 账号
（可设 `CMS_SETUP_TOKEN` 保护首装）。

手动等价步骤：

```bash
cargo build --workspace
cd app && npm install && npm run build
cp .env.example .env              # 首次运行必须
../target/debug/cms-app key:generate
../target/debug/cms-app serve
cargo test -p cms-kernel          # 微内核测试
```

## AI 服务商

后台「AI 服务商」页配置（预设 DeepSeek/OpenAI/通义/Moonshot/Anthropic/Ollama/
自定义 OpenAI 兼容），可测试连接、设默认、看用量；密钥只回掩码，支持
`apiKeyEnv` 引用环境变量；也可纯环境变量 `AI_BASE_URL/AI_API_KEY/AI_MODEL`。
未配置时 AI 功能回退到明确标注的模拟实现。

## 写插件

`plugins/<name>/plugin.json` + `index.js`，重启加载；也可以在后台用 AI 对话生成。
插件只有 `ctx` 能力代理：`ctx.content.*`、`ctx.kv.*`、`ctx.ai.generate`、
`ctx.tools.call`、`ctx.log`，全部经宿主能力复检。完整指南见
[docs/PLUGIN-GUIDE.md](docs/PLUGIN-GUIDE.md)，示例见 `plugins/rss`、
`plugins/seo-audit`、`plugins/inquiry`、`plugins/cta-blocks`。

## 结构

```
crates/kernel/       信任微内核：注册表 / fiber / effect 账本 / 能力复检 /
                     Tool Registry / 沙箱 supervisor / Schema UI 校验
crates/plugin-host/  Lumen 插件沙箱进程（IPC JSON 行协议，超时 kill）
app/                 CMS 引擎（三平面 API）、React 后台、MCP Server/Client
themes/              主题包（trade-basic / blog-essay）
plugins/             官方插件（rss / seo-audit / inquiry / cta-blocks）
templates/           内容模板包（blog / docs / foreign-trade）
marketplace/         插件市场目录
docs/                插件指南、架构映射
```

核心不变量：功能没有特权核心（内容/AI/MCP/后台都是 bundle，与第三方同契约）；
信任有特权核心（能力复检、沙箱、审计在微内核，不可替换）；
有效权限 = 插件批准能力 ∩ 用户权限，每次调用逐项复检；
一切注册是可逆 effect，禁用插件零残留。

## 数据库

默认 SQLite `app/storage/cms.db`；`CMS_DATABASE_URL=postgres://…` 或
`sqlite:///path.db` 切换。媒体默认落盘 `app/storage/media/`，可配 S3；
页面缓存可配 Redis。旧 `cms.json` 首次启动自动迁移。

## 协议

[MIT](LICENSE)
