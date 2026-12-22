# Lumen CMS v0.1.0 — 首个公开 Beta

AI 原生 CMS：自托管、单二进制、开箱即用。MIT 协议。

## 亮点
- **内置 AI**：对话生成完整插件与页面（静态检查→沙箱试运行→逐项审批→热安装）、
  AI 翻译多语言工作流、SEO/GEO 生成、RAG 知识检索、变更审核（AI 写入先审后发）
- **沙箱插件**：独立进程 Lumen JS 引擎，能力逐项审批、每次调用复检；
  菜单/页面/路由/设置/小部件/区块/字段类型/定时任务全贡献面，禁用零残留；
  Ed25519 签名插件市场与远程注册表
- **成品前台**：主题 SSR、多语言路由与 hreflang、SEO/GEO 内置、表单模块、
  第一方分析与 UTM 归因、GA4/GTM/Meta Pixel + Cookie 同意
- **Agent 接口**：三平面 API + MCP Server/Client，一份 Tool Registry 四个出口
- **内容引擎**：内容模型/19 字段、草稿-发布双快照、版本、定时、媒体库、
  Yjs 实时协作、语义检索
- **安全**：Argon2id、限流锁定、TOTP、Passkey、OIDC、HttpOnly Cookie + CSRF、
  5 角色 RBAC、API Key 配额、审计
- **部署**：Docker 一键起、安装向导、全站备份恢复；SQLite 默认，PostgreSQL/S3/Redis 可选

## 快速开始
```bash
git clone https://github.com/levenzsh-cloud/cms.git
cd cms && docker compose up -d   # http://localhost:8000/admin
```

## 已知限制（Beta）
- 后台界面暂为中文（英文界面在路上）
- 媒体文件本体不在 JSON 备份内，需同步数据卷
- Passkey 仅 ES256；协作编辑为 HTTP 中继（约 800ms 同步）
- Docker 镜像需自行构建（预编译镜像/二进制在路上）
