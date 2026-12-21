# 示例插件

这里放的是**默认不启用**的示例插件，供你照着写自己的插件。
它们不在 `plugins/` 目录下，所以不会被自动加载；但主测试套件会
加载它们验证协议（`npm test` 第 11 项）。

## multilingual-check：多语言覆盖检查

外贸独立站场景：检查文章/产品是否缺英文版，缺的可以用 AI 生成
译稿。它演示了一个第三方插件的完整形态：

- **manifest 声明能力**：只要 `content:read` + `ai:generate`，
  没有 `content:write`——所以译稿只能存进插件私有 KV 待审，
  不能直接改内容。能力最小化就是这样落地的。
- **三个 Tool**：`i18n.coverage`（覆盖率报告）、`i18n.draft`
  （生成译稿）、`i18n.drafts`（列待审译稿）。同一份注册表，
  后台、Agent、MCP 都能调。
- **一个 Schema 页面**：「多语言覆盖」看板，纯 JSON，
  过校验器后由宿主 React（MVP-0 为服务端渲染）呈现。

### 启用它（两分钟）

```bash
cp -r examples/multilingual-check plugins/
npm start        # 打开 http://localhost:3210
```

后台会出现「多语言覆盖」页。种子数据里 5 条内容都没有英文版，
覆盖率应为 0%。切到 viewer 角色调 `i18n.draft` 会被能力网关拒绝
（viewer 没有 `ai:generate`）；editor/admin 可以生成译稿。

### 照着写你自己的

1. 复制这个目录，改 `plugin.json` 的 `id` 和 `contributes`。
2. `permissions` 只写你真正需要的能力——安装时管理员按这份清单批准。
3. `index.js` 里只有 `ctx`：`ctx.content.*`、`ctx.kv.*`、
   `ctx.ai.generate`、`ctx.tools.call`、`ctx.log`。
   没有 require/process/fs/net，写了也拿不到。
4. 页面写 Schema JSON，组件从宿主注册表选，动作只能调 Tool。
