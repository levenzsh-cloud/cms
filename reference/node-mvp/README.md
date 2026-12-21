# Lumen CMS · MVP-0

AI 原生无头 CMS 的协议参考实现：**一切皆插件 + 信任微内核**。
零依赖，只需 Node.js ≥ 18。

## 快速开始

```bash
npm test        # 11 项测试：内核 / 沙箱 / 发布流 / MCP / 恶意插件 / 示例插件
npm start       # http://localhost:3210
npm run dump    # 打印插件组装树（等价 dsh --dump-config）
npm run mcp     # MCP stdio 模式（CMS_MCP_TOKEN=demo-write）
```

打开后台后可以：看插件 fiber 状态、启停插件（需切到 admin 角色）、
打开 SEO/询盘插件页点动作、AI 生成页面、发布文章（admin，触发 SEO 钩子）、
查看组装树与审计日志。右上角切换 admin / editor / viewer 验证权限复检。

## 架构

```
信任微内核 src/kernel.js     注册表 / fiber / effect 账本 / 事件五模式 / 能力复检 / 审计
第一方 bundle src/app.js     core.content / core.tools / core.ai（与第三方同契约）
沙箱插件 plugins/*/          独立子进程 + vm，无 require/process/fs/net
  seo-audit                  发布前 waterfall 钩子 + Tool + Schema 页面
  inquiry                    外贸询盘 Tool + 看板页（数据在插件私有 KV）
  evil-test                  恶意样本：死循环 / 越权 / 逃逸，验证超时 kill 与拒绝
示例插件 examples/            默认不启用，照着写自己的（见 examples/README.md）
Schema UI src/schema-ui.js   DSL v1 校验/编译（规格见上级文档）
HTTP src/server.js           后台渲染 / Delivery API / Tool API / MCP
```

核心不变量：
- 功能没有特权核心：内容、AI、MCP、后台都是插件 bundle。
- 信任有特权核心：验签、能力复检、沙箱 supervisor、审计在微内核，不可替换。
- 有效权限 = 插件批准能力 ∩ 用户权限，每次调用逐项复检。
- 一切注册是可逆 effect：禁用插件后钩子/Tool/页面零残留。
- 一份 Tool Registry，四个出口：后台 / Agent / MCP / 插件 SDK。

## 写一个插件

在 `plugins/<name>/` 放两个文件，重启即加载：

`plugin.json`：
```json
{
  "id": "acme.hello", "version": "1.0.0", "entry": "index.js",
  "requires": ["ctx.tools"],
  "permissions": ["content:read"],
  "contributes": {
    "tools": [{"name": "hello.greet", "risk": "read", "cap": "content:read",
               "description": "打招呼"}],
    "hooks": [{"event": "entry.afterPublish", "name": "afterPublish"}],
    "pages": []
  }
}
```

`index.js`（沙箱内运行，只有 ctx）：
```js
module.exports = {
  tools: {
    "hello.greet": async (params, ctx) => {
      const {items} = await ctx.content.list({type: "article"});
      return {message: "你好，站内有 " + items.length + " 篇文章"};
    },
  },
  hooks: {
    afterPublish: async (entry, ctx) => { await ctx.log("已发布 " + entry.title); },
  },
};
```

ctx 能力：`ctx.content.list/get/create/update`、`ctx.kv.get/set`（插件私有）、
`ctx.ai.generate`、`ctx.tools.call`、`ctx.log`。全部经宿主能力网关复检。

## MCP

```bash
curl -X POST http://localhost:3210/mcp \
  -H 'Authorization: Bearer demo-write' -H 'Content-Type: application/json' \
  -d '{"id":1,"method":"tools/list"}'
```
Token：`demo-read` / `demo-write` / `demo-admin`（演示用，生产走 OAuth 2.1）。

## 路线

MVP-0 协议参考实现（本版）→ MVP-1 移植 Laravel Rust + React + Lumen
（同一 IPC 协议）→ MVP-2 真实 AI / 变更集 / RAG / 市场 → MVP-3 垂直 bundle。
详见 `docs/MVP-PLAN.md`。
