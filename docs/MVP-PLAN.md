# CMS MVP 规划与实现步骤

## 目标

先实现一个 MVP：**插件体系非常强大、底层协议先行设计完备、基础功能齐全，
其余功能全部通过插件实现**。验证「一切皆插件 + 信任微内核」的架构成立，
而不是堆业务功能。

## 分阶段路线

| 阶段 | 内容 | 状态 |
|---|---|---|
| MVP-0（本版） | 协议参考实现：微内核（注册表/fiber/effect/事件/能力）、插件沙箱进程、Tool Registry、内容引擎 bundle、Schema UI 后台、MCP Server、AI 生成页面（模拟模型）、示例插件、测试 | ✅ 本次交付 |
| MVP-1 | 移植到目标栈：Laravel Rust 内核服务 + React 后台渲染器 + Lumen plugin-host（同一 IPC 协议替换 Node 沙箱进程）、Postgres + pgvector | 下一步 |
| MVP-2 | 真实 AI provider 接入、Agent 变更集、RAG、MCP Client、插件签名与市场雏形 | |
| MVP-3 | 垂直 bundle（外贸：产品目录/询盘/WhatsApp）、多站点、SaaS 化 | |

为什么 MVP-0 用零依赖 Node 做参考实现：协议是资产，运行时是可替换件。
先用最快的载体把协议跑通、测透、冻结，再移植到 Rust/Lumen，
避免在两个年轻框架（Laravel Rust 0.4、Lumen embed 未稳定）上边学边改协议。

## MVP-0 范围

### 底层协议（先行冻结）
1. **插件 Manifest**：id/version/provides/requires/permissions/contributes
   （hooks/tools/pages/contentTypes/jobs/settingsSchema）。
2. **Seam 契约**：`ctx.content / ctx.tools / ctx.ai / ctx.mcp / ctx.ui /
   ctx.storage / ctx.jobs`，Definition/Provider/Consumer 三角色。
3. **Fiber 生命周期**：PENDING → LOADING → ACTIVE → UNLOADING → DISPOSED / FAILED；
   依赖未就绪不启动，依赖消失自动卸载。
4. **Effect 账本**：一切注册可逆，禁用插件零残留。
5. **事件五模式**：emit / waterfall / serial / bail / parallel。
6. **能力模型**：有效权限 = 插件批准能力 ∩ 用户权限，逐项复检 + 审计。
7. **插件 IPC 协议**：宿主 ↔ 沙箱进程 JSON-RPC（hook/tool 调用、能力回调），
   超时 kill、熔断、进程回收。将来 Lumen host 实现同一协议。
8. **Schema UI DSL v1**：见 `cms-schema-ui-dsl-v1.md`。
9. **Tool Registry**：一份能力四个出口（Agent / MCP / 插件 SDK / 后台）。
10. **Profile/Bundle/Patch 组装** + 组装树导出审计。

### 基础功能（第一方 bundle，与第三方同契约）
- 内容引擎：内容类型、条目 CRUD、草稿/发布、修订记录
- Delivery API：已发布内容只读接口
- 后台：Schema 页面渲染、插件管理（启停/状态/组装树）、审计日志
- AI：provider seam（模拟实现）、生成页面、Agent 工具调用入口
- MCP Server：tools/resources/prompts，HTTP JSON-RPC + scope 校验

### 示例插件（沙箱进程运行，证明扩展力）
- `seo-audit`：发布前 waterfall 钩子 + 审计 Tool + Schema 页面
- `inquiry`：询盘 Tool + 看板页面（外贸垂直方向的种子）
- `evil-test`：恶意插件（死循环/越权尝试），验证超时 kill 与权限拒绝
- `examples/multilingual-check`（默认不启用）：多语言覆盖检查 + AI 译稿进
  插件 KV 待审，演示第三方插件的最小能力声明（只有 content:read +
  ai:generate，无 content:write）；复制到 `plugins/` 即启用，测试套件覆盖。

### 明确不做（MVP-0）
真实模型调用、多租户、插件市场、媒体处理、GraphQL、iframe App UI。
这些都是往树上挂 bundle，不动协议。

## 验收标准
- `npm test` 全过：内核 effect 回滚、依赖 pending、事件五模式、
  能力拒绝、沙箱超时 kill、内容发布流、MCP tools/list+call、Schema 校验。
- `npm start` 后浏览器打开后台：能看插件页、点动作、启停插件、
  AI 生成页面、看组装树与审计日志。
- 禁用任一插件后，其钩子/Tool/页面立即消失且零残留。
