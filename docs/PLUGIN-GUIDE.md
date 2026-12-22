# 插件开发指南

插件 = 一个目录，放在 `plugins/<name>/`，包含两个文件：

- `plugin.json` — manifest：声明权限与贡献点（菜单、页面、工具、钩子、公开路由）
- `index.js` — 插件代码，运行在 Lumen 沙箱进程里，只能通过 `ctx` 能力访问宿主

重启服务后自动加载。禁用插件时，它贡献的菜单、页面、路由、工具、钩子会一起消失（effect 账本，零残留）。
可直接照抄的完整示例：`plugins/rss/`（菜单 + 独立页面 + 公开路由）、
`plugins/seo-audit/`（发布前钩子 + 工具 + 页面）、`plugins/inquiry/`（插件私有 KV）。

## 与 WordPress 的对照

| WordPress | 本系统 |
|---|---|
| `add_menu_page()` | manifest `contributes.menus`（侧边栏自动长出一级菜单） |
| 菜单页面回调输出 HTML | `contributes.pages` 的 Schema UI 页面（宿主 shadcn 组件渲染，插件不注入同源 JS） |
| `register_rest_route` / rewrite | `contributes.routes`，挂在 `/p/{插件id}/` 下转发到插件自己的工具 |
| `add_filter` / `add_action` | `contributes.hooks`（如 `entry.beforePublish` waterfall） |
| 插件与核心同权限 | 能力模型：有效权限 = 插件获批能力 ∩ 触发用户权限，每次调用服务端复检 |

## 最小插件（带菜单和独立页面）

`plugins/hello/plugin.json`：

```json
{
  "id": "acme.hello",
  "name": "Hello",
  "description": "示例插件",
  "version": "1.0.0",
  "entry": "index.js",
  "provides": [],
  "requires": ["ctx.content", "ctx.tools"],
  "permissions": ["content:read"],
  "contributes": {
    "tools": [
      { "name": "plugin.hello.summary", "risk": "read", "cap": "content:read",
        "description": "概览数据" }
    ],
    "menus": [
      { "id": "hello", "label": "Hello", "icon": "sparkles",
        "section": "内容", "order": 80, "page": "hello-home" }
    ],
    "pages": [
      {
        "schemaVersion": 1, "id": "hello-home", "title": "Hello", "slot": "admin.page",
        "data": { "summary": { "query": "plugin.hello.summary", "params": {} } },
        "layout": { "type": "stack", "gap": "md", "children": [
          { "type": "stat-row", "items": [
            { "label": "文章总数", "value": "$data.summary.total" } ] }
        ] }
      }
    ]
  }
}
```

`plugins/hello/index.js`：

```js
"use strict";
module.exports = {
  tools: {
    "plugin.hello.summary": async (params, ctx) => {
      const { items } = await ctx.content.list({ type: "article" });
      return { total: items.length };
    },
  },
};
```

重启后，侧边栏「内容」分组下会出现「Hello」一级菜单，点开是独立页面。

## contributes 参考

- **menus**：`{id, label, icon, section, order, page}`。`page` 必须指向本插件
  `pages` 里校验通过的页面 id。`section` 是侧边栏分组名（不存在会自动新建，
  缺省「插件」），`order` 越小越靠前（缺省 50）。`icon` 从宿主图标表选：
  `rss / gauge / inbox / puzzle / chart / bell / calendar / mail / message /
  cart / globe / sparkles / settings`，未知图标回退为 puzzle。
- **pages**：Schema UI DSL v1（`{schemaVersion:1, id, title, slot:"admin.page",
  data:{key:{query,params}}, layout:{...}}`）。`data` 的 query 只能调工具
  （自己的或宿主的），动作只能调工具，绑定用 `$data / $state / $row` 点路径。
  Schema 永远是不可信输入：写了什么不构成权限，执行时服务端按能力交集复检。
- **tools**：`{name, risk, cap, description}`。工具同时出现在后台、内部 AI
  Agent 和 MCP Server 里（同一份 Tool Registry）。`cap` 必须在 `permissions` 里声明。
- **hooks**：`{event, name}`，代码里 `module.exports.hooks[name]` 实现。
  已有事件：`entry.beforePublish`（waterfall，返回变换后的条目）、
  `entry.afterPublish`、`entry.afterSave`。
- **routes**：`{path, tool, method, public}`，实际地址 `/p/{插件id}{path}`，
  只能指向插件自己的工具；工具返回 `{contentType, body}` 时原文输出
  （RSS 插件的 `/p/acme.rss/feed.xml` 就是这样）。公开路由仍走能力复检。

## 能力（permissions）

只声明真正需要的，安装/AI 生成时逐项审批。当前白名单：
`content:read`、`content:write`、`content:publish`（高风险）、`ai:generate`、
`inquiry:read`、`inquiry:write`、`settings:write`（高风险）。

## ctx API（沙箱内可用）

- `ctx.content.list({type})` / `get({id})` / `create(...)` / `update({id, patch})`
- `ctx.kv.get(key)` / `ctx.kv.set(key, value)` — 插件私有存储
- `ctx.ai.generate(...)` — 需 `ai:generate` 能力，计入用量
- `ctx.tools.call(name, params)` — 调其他工具，仍按能力交集复检
- `ctx.log(message)`

沙箱里没有 `require / process / fs / net / fetch`；死循环会被 supervisor
超时 kill 并自动重启，不影响主系统。

## AI 生成插件

后台「AI 服务商」页的「AI 生成插件」可以聊天生成整个插件：生成的
manifest 同样可以声明菜单和路由，走静态检查 → 沙箱试运行 →
逐能力审批 → 热安装，和手写插件同权同约束。AI 是作者，不是特权通道。

## 子菜单 / 设置页 / Dashboard 小部件

- **子菜单**：`contributes.menus` 条目加 `"parent": "<父菜单 id>"`（本插件内），侧边栏缩进显示在父菜单下。
- **设置页**：`contributes.settings = {fields:[{key,label,type,default,options?}]}`，
  type 支持 string/text/number/boolean/select。宿主自动生成表单并在插件菜单下加「设置」子项；
  值存插件 KV，插件里 `ctx.kv.get('settings')` 读取。保存时只接受 schema 声明字段并做类型校验。
- **小部件**：`contributes.widgets = [{id,title,page,order}]`，page 指向本插件 Schema 页，
  Dashboard 自动渲染为卡片。禁用插件时菜单/子菜单/设置/小部件一并撤销（effect 账本）。

## 内容区块与字段类型

`contributes.blocks`：编辑器正文区出现「+ 区块名」按钮，插入
`<!--cms-block:{pluginId}/{blockId} {json}-->` 占位；前台渲染时按
`template`（minijinja，自动转义）展开。字段声明 `{key,label,type,default}`，
type 支持 string/text/number。

`contributes.field_types`：自定义字段类型，`{id,label,base,options?,instruction}`，
base 支持 string/text/number/select/boolean/color。内容模型里选
`{pluginId}/{id}` 即可使用，编辑器按 base 渲染（color 带取色器）。

示例见 `plugins/cta-blocks/`（询盘 CTA、价格卡、品牌色、WhatsApp 号码）。


## 定时任务（contributes.cron）

```json
"cron": [{ "id": "daily-digest", "tool": "inquiry.digest",
           "every_minutes": 1440, "description": "每日生成询盘摘要" }]
```

宿主后台线程（30 秒周期）到期调用该工具，执行身份为
`cron:{pluginId}/{id}`，能力严格等于插件获批权限（插件 ∩ 系统）。
上次运行时间与结果记录在站点设置 `cronState`，禁用插件即停止调度。


## 生命周期与迁移（lifecycle）

```json
"lifecycle": { "install": "my.setup", "upgrade": "my.migrate",
               "uninstall": "my.cleanup" }
```

- `install`：插件首次注册时调用一次（初始化数据）
- `upgrade`：manifest.version 变化时调用，参数 `{fromVersion, toVersion}`（数据迁移）
- `uninstall`：后台删除插件前调用（清理自有数据），失败不阻断删除

钩子是普通插件工具，能力严格等于插件获批权限；执行结果记录在
站点设置 `pluginVersions`。禁用不触发 uninstall。
