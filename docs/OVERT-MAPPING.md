# OvertCMS 功能分析与重实现映射

参考对象：`OvertCMS/overt-cms-core`（Apache-2.0，纯 Go 无头 CMS，Admin 92 / Agent 39 / Delivery 21 条 API 路径）与
`OvertCMS/templates`（React Default Admin + Astro client 模板 dock/docs/ledger，Template Standard v1）。
本项目参考其**功能与协议形态**重新实现，不复制代码与品牌；差异化保留：Lumen 插件沙箱、Schema UI 生成式后台、
Tool Registry 四出口（Admin / AI / MCP / 插件）、一切皆插件 + 信任微内核。

## 1. 它强在哪（值得学）

1. **三平面隔离**：Delivery（只读已发布）/ Agent（API key + MCP）/ Admin（真人认证）共用一个领域引擎，
   平面只是协议与认证适配器。→ 我们用 Laravel Rust 路由组 + 同一 `full.rs` 引擎实现。
2. **Instruction-first Schema**：Site/PostType/Component/Field/SelectOption 全带给 AI 的 `instruction`，
   贯穿校验错误、MCP、agent prompt、覆盖率统计。→ 原样采纳字段模型。
3. **19 种字段类型 + 约束**：string/text/slug/rich_html/number/boolean/date/datetime/time/url/select/
   reference/image/audio/video/file/object/list/json；required 分 draft/publish 两级；aiWritable 字段级 AI 权限。
4. **Entry 双快照五状态**：draftData/publishedData 分离；draft→scheduled→published→archived→trashed；
   版本历史 + diff + 恢复；ETag 乐观锁；幂等回执；预览 token；slug 变更自动 301。
5. **完整后台**：Dashboard、内容列表（状态页签/动态筛选/批量/树形）、条目编辑器（动态字段/富文本块/
   版本/预览/多语言）、媒体库、Schema Studio、Team、AI Agents、API Keys、Visibility(SEO/AEO)、
   Operations（Webhook/重定向/审计/API Explorer）、Site Settings、Account & Security、命令面板。
6. **Visibility 产物**：robots/sitemap/rss/llms.txt/llms-full.txt 按设置生成，含 AI 爬虫策略。
7. **模板协议**：admin/client 解耦，client 自带 schema.json + seed.ndjson，schema apply 幂等，
   seed 预览离线构建，codegen 生成 TS 类型，registry 清单。
8. **Agent 平面**：scoped API key 预设（public_read/agent_drafter/agent_publisher/schema_admin）、
   agent 写熔断开关、`.well-known/agent-cms.json` 发现、agent prompt 生成、MCP 14 个 cms_* 工具。

## 2. 功能映射与实现状态

| Overt 功能 | 我们的实现 | 状态 |
|---|---|---|
| 组织/多站点/站点回收站 | organization + sites[]（软删除/恢复） | ✅ |
| PostType（collection/singleton）/Component/19 字段/约束/instruction | postTypes/components + 校验引擎（必填/类型/长度/范围/选项/引用） | ✅ |
| Entry 双快照/五状态/定时发布下线/版本/diff/恢复/回收站 | entries + versions[]，schedule 到期惰性生效 | ✅ |
| 批量操作/筛选/排序/搜索/引用选项 | batch 端点、q/status/locale/filter、options 端点 | ✅ |
| 多语言 locale + 翻译组 | locale 字段 + 同 slug 多 locale | ✅（基础） |
| 媒体库（上传/元数据/焦点/引用保护） | media[]，dataUrl 上传、alt/caption/credit/focalPoint、删除引用检查 | ✅（本地存储） |
| 用户/邀请/5 角色 RBAC/allowedPostTypes | users/invitations，owner>admin>editor>writer>viewer | ✅ |
| 认证 setup/login/session/改密/找回 | setup token 首装、会话 token（哈希存储）、改密、重置 token | ✅ |
| MFA TOTP / Passkey / OIDC SSO / step-up | — | ⏳ 后置（需 WebAuthn/OIDC 集成） |
| API Key 预设/scope/过期/撤销/配额 | 预设+scope+过期+撤销+lastUsed；IP/RPM/日配额字段保留 | ✅（限流后置） |
| Agent 写熔断、agent prompt、发现清单 | agentWritesPaused、/agent/v1/prompt、/.well-known/agent-cms.json | ✅ |
| MCP 工具 | Tool Registry 全量工具 + cms_* 别名工具，API key 鉴权 | ✅ |
| 重定向（自动 301 + CRUD） | slug 变更自动生成、CRUD、delivery 暴露 | ✅ |
| Webhook + 投递记录/测试/重放 | webhooks + deliveries（同步投递记录，签名头） | ✅（异步重试后置） |
| 审计日志 + 导出 | auditLogs 全写操作 + NDJSON 导出 | ✅ |
| Visibility SEO/AEO + 产物预览 | visibility 设置 + robots/sitemap/rss/llms 生成与预览 | ✅ |
| Delivery 平面（列表/详情/singleton/site/redirects/media） | /delivery/v1/*，仅 publishedData | ✅ |
| 导入导出 NDJSON / schema pull·apply | export/import（dryRun）、schema 端点、模板 apply+seed | ✅ |
| 模板包（manifest/registry/seed 预览） | templates/ 目录 + template.json 校验 + 安装端点；内置 blog/docs 模板 | ✅（基础） |
| Codegen TS 类型 | schema → cms.d.ts 生成端点 | ✅ |
| 实时协作 Yjs/presence | — | ⏳ 后置（需 WS + CRDT 服务端） |
| 富文本 TipTap + cms-block | 后台富文本编辑（contentEditable 工具栏）+ 块插入 | ✅（轻量版） |
| 命令面板/深色模式 | Cmd+K、主题切换 | ✅ |
| 插件系统（它没有） | Lumen 沙箱插件 + Schema UI 页面 + 能力复检 | ✅ 我们独有 |
| AI 生成页面/插件（它没有） | ai.generate_page + 生成式 UI | ✅ 我们独有 |
| Postgres/Redis/S3/多副本 | JSON 文件持久化（DB 接入后置） | ⏳ |

## 3. 后台页面对照

Dashboard / 内容列表 / 条目编辑器 / 媒体库 / Schema Studio（模型+组件+字段构建器）/ Team /
AI Agents / API Keys / Visibility / Operations（Webhook/重定向/审计）/ Site Settings /
Account / Plugins（我们独有）/ AI 生成（我们独有）。
后台为 schema 驱动：导航与表单全部由 postTypes/fields 生成，不假设内容模型。
