# 快速上手

## 安装

Docker（推荐）：

```bash
git clone https://github.com/levenzsh-cloud/cms.git
cd cms && docker compose up -d
```

打开 http://localhost:8000（前台）与 http://localhost:8000/admin（后台）。
首次进入后台会走安装向导：创建 Owner 账号 → 站点名/语言/主题。

从源码（Rust ≥ 1.99、Node ≥ 22）：`./scripts/dev.sh`

## 第五分钟

1. **内容**：左侧「文章/产品」新建条目，顶栏 ZH/EN 切换语言版本，
   缺失译文点 EN 即可 AI 翻译。发布后前台立即可见。
2. **内容模型**：改字段、加模型（集合/单例），19 种字段类型，
   每个字段可写 AI 指引（instruction），AI 生成与翻译都读它。
3. **外观**：换主题、改品牌/主色、首页区块构建器。
4. **表单**：建表单 → 复制公开链接 `/forms/{slug}` 发给访客 → 收件箱处理。
5. **AI 服务商**：填 DeepSeek/OpenAI 等任一兼容接口的 Key，
   解锁 AI 翻译、SEO 生成、对话生成插件；不填也能用（模拟模式）。
6. **插件**：插件市场一键装，或在「AI 服务商」页对话生成一个属于你的插件——
   生成后逐项审批权限，沙箱里运行。
7. **Agent 接入**：「AI Agents / API Keys」发 Key，MCP 客户端连 `/mcp`；
   开启「变更审核」后 AI 写入先审后发。

## 部署到生产

- 反向代理（Caddy/Nginx）终止 HTTPS，转发到 8000；
  设置 `CMS_COOKIE_SECURE=1`、`CMS_RP_ID=你的域名`（Passkey）、
  `CMS_PUBLIC_URL=https://你的域名`（邮件链接）。
- 数据在 Docker 卷 `lumen-data`（SQLite + 媒体）；备份见「运维 → 备份恢复」，
  媒体目录需另行同步。规模上来后切 PostgreSQL：
  `CMS_DATABASE_URL=postgres://…`。
- 邮件：`CMS_SMTP_HOST/PORT/USER/PASS/FROM`（密码重置、表单通知）。
- 不要在生产设置 `CMS_ALLOW_ROLE_HEADER`。

## 升级

```bash
git pull && docker compose up -d --build
```

升级前在「运维 → 备份恢复」下载一份备份。
