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
plugins/             沙箱插件：seo-audit / inquiry / evil-test（恶意样本）
examples/            示例插件（multilingual-check，默认不启用）
reference/           MVP-0 Node 协议参考实现（历史）
```

核心不变量：

- 功能没有特权核心：内容、AI、MCP、后台都是插件 bundle，与第三方同契约。
- 信任有特权核心：能力复检、沙箱 supervisor、审计在微内核，不可替换。
- 有效权限 = 插件批准能力 ∩ 用户权限，每次调用逐项复检。
- 一切注册是可逆 effect：禁用插件后钩子 / Tool / 页面零残留。
- 插件 JS 在 Lumen 沙箱进程运行，看不到 fs / net / process / require，
  唯一出口是 ctx 能力代理；死循环由 supervisor 超时 kill 并自动恢复。
- 一份 Tool Registry，四个出口：后台 / Agent / MCP / 插件 SDK。

## 运行

需要 Rust ≥ 1.99、Node ≥ 22。

```bash
cargo build --workspace          # 内核 + 插件宿主 + 应用
cd app && npm install && npm run build
cp .env.example .env             # 首次运行必须
../target/debug/cms-app key:generate   # 生成 APP_KEY（加密 cookie/session）
../target/debug/cms-app serve    # http://localhost:8000
cargo test -p cms-kernel         # 微内核测试（在仓库根目录）
```

后台可切换 admin / editor / viewer 验证权限；发布文章触发 SEO 插件钩子；
禁用插件看其页面与 Tool 消失；输入「做一个产品库存看板」AI 生成页面。

MCP：`POST /mcp`，`Authorization: Bearer demo-write`（demo-read / demo-admin）。

## 写插件

`plugins/<name>/plugin.json` + `index.js`，重启加载。插件代码运行在
Lumen 沙箱，只有 `ctx`：`ctx.content.*`、`ctx.kv.*`（插件私有）、
`ctx.ai.generate`、`ctx.tools.call`、`ctx.log`，全部经宿主能力复检。
参考 `plugins/seo-audit` 与 `examples/multilingual-check`。
