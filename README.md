# Lumen CMS

AI 原生无头 CMS，Rust 实现：

- **内核服务**：[Laravel for Rust](https://github.com/laravel/rust-framework)（路由 / Inertia / ORM / 队列 / AI SDK）
- **插件运行时**：[Lumen](https://github.com/lucid-softworks/lumen) JS 引擎，插件跑在独立沙箱进程
- **后台**：React + Inertia，插件页面为声明式 Schema UI，宿主组件渲染
- **架构**：一切皆插件 + 信任微内核（见 `docs/` 与架构设计文档 §14）

## 结构

```
crates/kernel/       信任微内核：注册表 / fiber / effect 账本 / 事件五模式 /
                     能力复检 / Tool Registry / 沙箱 supervisor / Schema 校验
crates/plugin-host/  Lumen 插件沙箱进程（IPC JSON 行协议，超时 kill）
app/                 Laravel Rust 应用：完整 CMS 引擎（src/full.rs 三平面）、
                     第一方 bundle、React 后台、MCP Server
templates/           模板包：blog / docs / foreign-trade（manifest+schema+seed）
plugins/             沙箱插件：rss / seo-audit / inquiry / evil-test（恶意样本）
examples/            示例插件（multilingual-check，默认不启用）
reference/           MVP-0 Node 协议参考实现（历史）
```

核心不变量：

- 功能没有特权核心：内容、AI、MCP、后台都是插件 bundle，与第三方同契约。
- 信任有特权核心：能力复检、沙箱 supervisor、审计在微内核，不可替换。
- 有效权限 = 插件批准能力 ∩ 用户权限，每次调用逐项复检。
- 一切注册是可逆 effect：禁用插件后钩子 / Tool / 页面 / 菜单 / 路由零残留。
- 插件可像 WordPress 一样贡献后台一级菜单与独立页面（`contributes.menus` +
  `contributes.pages`，声明 label/icon/section/order），也可注册公开路由
  （`contributes.routes`，挂在 `/p/{插件id}/` 下转发到自己的工具，
  工具返回 `{contentType, body}` 原文输出）。示例见 `plugins/rss/`：
  侧边栏「RSS 订阅」菜单 + 独立页面 + 公开订阅源 `/p/acme.rss/feed.xml`。
- 插件 JS 在 Lumen 沙箱进程运行，看不到 fs / net / process / require，
  唯一出口是 ctx 能力代理；死循环由 supervisor 超时 kill 并自动恢复。
- 一份 Tool Registry，四个出口：后台 / Agent / MCP / 插件 SDK。

## 运行

需要 Rust ≥ 1.99、Node ≥ 22。一条命令（构建后端+前端、补 `.env`/`APP_KEY`、启动）：

```bash
./scripts/dev.sh                 # http://localhost:8000
```

手动等价步骤：

```bash
cargo build --workspace          # 内核 + 插件宿主 + 应用
cd app && npm install && npm run build
cp .env.example .env             # 首次运行必须
../target/debug/cms-app key:generate   # 生成 APP_KEY（加密 cookie/session）
../target/debug/cms-app serve    # http://localhost:8000
cargo test -p cms-kernel         # 微内核测试（在仓库根目录）
```

首次打开后台会引导创建 Owner 账号（可设 `CMS_SETUP_TOKEN` 保护首装），之后登录进入完整后台。

MCP：`POST /mcp`，`Authorization: Bearer demo-write`（demo-read / demo-admin）。

## 写插件

`plugins/<name>/plugin.json` + `index.js`，重启加载。插件代码运行在
Lumen 沙箱，只有 `ctx`：`ctx.content.*`、`ctx.kv.*`（插件私有）、
`ctx.ai.generate`、`ctx.tools.call`、`ctx.log`，全部经宿主能力复检。
参考 `plugins/seo-audit` 与 `examples/multilingual-check`。


## 完整 CMS 功能

功能面参考 OvertCMS（Apache-2.0）重新实现，映射见 `docs/OVERT-MAPPING.md`：
三平面（Admin/Agent/Delivery + MCP + sitemap/robots/rss/llms）、多站点、
PostType/块组件/19 种字段/instruction 覆盖率、条目双快照五状态/版本 diff/
批量/预览 token/自动 301、媒体库、Schema Studio、团队邀请、5 角色 RBAC、
API key 预设 + agent 熔断、Webhook/重定向/审计、Visibility SEO/AEO、
NDJSON 导入导出、模板一键安装、命令面板、深色模式。

## AI 服务商与数据库

- **AI 服务商**：后台「AI 服务商」页配置多个服务商（预设 DeepSeek/OpenAI/通义/
  Moonshot/Anthropic/Ollama/自定义 OpenAI 兼容），可测试连接、设默认、看用量；
  密钥只回掩码，支持 `apiKeyEnv` 引用环境变量；也可纯环境变量
  `AI_BASE_URL/AI_API_KEY/AI_MODEL`。配置后 `ai.generate`、AI 对话、
  AI 生成页面走真实 LLM（生成物仍过 Schema 校验器），未配置回退模拟。
- **数据库双后端**：默认 SQLite `app/storage/cms.db`；设
  `CMS_DATABASE_URL=postgres://user:pass@host:5432/db` 切 PostgreSQL，
  或 `sqlite:///path.db` 指定路径。实体落关系表（sites/post_types/components/
  entries/media/users/api_keys/redirects/webhooks/audit_logs，索引列 + data
  JSON/JSONB），杂项状态落 `cms_state`。旧 `cms.json` 首次启动自动迁移。

后置：MFA/Passkey/OIDC、Yjs 实时协作、Redis/S3。本地演示可用 `x-role: admin`
头调用工具 API，生产部署应移除该回退。

## AI 生成插件

后台「AI 服务商」页的「AI 生成插件」：聊天描述需求 → 生成 manifest + 代码 →
静态检查（能力白名单/禁用 API/页面 Schema）→ Lumen 沙箱试运行 →
逐项权限审批 → 热安装（工具/页面/MCP 即时生效）。可迭代修改、禁用、删除、
导出为目录插件包；已安装的生成插件存在数据库，重启自动恢复。
配置 LLM 服务商后由模型生成（校验失败自动修复一轮，再回退模拟模板）。

## 后台 UI（shadcn/ui）

后台基于 shadcn/ui（new-york 风格，zinc 中性色 + indigo 主色）全面设计：
组件源码在 `app/resources/js/components/ui/`（Button/Input/Select/Tabs/
Checkbox/Switch/Dialog/Command/Badge/Avatar/Card/Table 等，Radix 原语 +
cva 变体 + lucide 图标），设计令牌是 `app/resources/css/app.css` 里的
CSS 变量（深色跟随 .dark），配置见 `app/components.json`，可用 shadcn CLI
继续加组件。页面适配层 `app/resources/js/components/kit.tsx`
（Btn/TextInput/SelectBox/TabsBar/CommandPalette/Toasts，Toast 为 sonner）。
侧边栏按 概览/内容/AI 与接入/站点 分组，⌘K 命令面板带图标。
测试：`cd app && npx vitest run resources/js/components/kit.test.tsx`。
