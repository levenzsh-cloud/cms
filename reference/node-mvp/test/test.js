"use strict";
const assert = require("assert");
const fs = require("fs");
const os = require("os");
const path = require("path");
const {Kernel, ROLE_CAPS} = require("../src/kernel");
const {createApp} = require("../src/app");

let n = 0;
async function t(name, fn) { await fn(); n++; console.log("ok -", name); }
const actor = (role) => ({label: "user:" + role, role, userCaps: ROLE_CAPS[role]});

(async () => {
  /* ---- 内核：依赖 pending / effect 回滚 / 事件模式 ---- */
  await t("依赖未就绪时 PENDING，服务出现后自动激活", async () => {
    const k = new Kernel();
    const consumer = await k.registerPlugin(
      {id: "consumer", version: "1", requires: ["ctx.x"]},
      (ctx) => { ctx.registerTool("x.use", {risk: "read", cap: "content:read", handler: async () => 1}); });
    assert.strictEqual(consumer.state, "PENDING");
    assert.strictEqual(k.tools.has("x.use"), false);
    await k.registerPlugin({id: "provider", version: "1", provides: ["ctx.x"]},
      (ctx) => ctx.provide("ctx.x", {}));
    assert.strictEqual(consumer.state, "ACTIVE");
    assert.strictEqual(k.tools.has("x.use"), true);
  });
  await t("禁用插件 effect 零残留，依赖者回落 PENDING", async () => {
    const k = new Kernel();
    await k.registerPlugin({id: "provider", version: "1", provides: ["ctx.x"]},
      (ctx) => ctx.provide("ctx.x", {}));
    const consumer = await k.registerPlugin(
      {id: "consumer", version: "1", requires: ["ctx.x"]},
      (ctx) => { ctx.registerTool("x.use", {risk: "read", cap: "content:read", handler: async () => 1});
                 ctx.on("some.event", async () => {}); ctx.registerPage({id: "p", title: "P"}); });
    assert.strictEqual(consumer.state, "ACTIVE");
    await k.disablePlugin("provider");
    assert.strictEqual(consumer.state, "PENDING");
    assert.strictEqual(k.tools.has("x.use"), false);
    assert.strictEqual(k.pages.has("consumer/p"), false);
    assert.strictEqual((k.events.get("some.event") || {listeners: []}).listeners.length, 0);
    await k.enablePlugin("provider");
    assert.strictEqual(consumer.state, "ACTIVE");
  });
  await t("事件五模式：waterfall 变换、bail 决策、serial 收集", async () => {
    const k = new Kernel();
    k.defineEvent("e.water", "waterfall"); k.defineEvent("e.bail", "bail"); k.defineEvent("e.serial", "serial");
    k.on("a", "e.water", async (p, next) => next({...p, a: 1}));
    k.on("b", "e.water", async (p, next) => next({...p, b: 2}));
    assert.deepStrictEqual(await k.dispatch("e.water", {}), {a: 1, b: 2});
    k.on("a", "e.bail", async () => undefined);
    k.on("b", "e.bail", async () => "deny");
    assert.strictEqual(await k.dispatch("e.bail", {}), "deny");
    k.on("a", "e.serial", async () => 1); k.on("b", "e.serial", async () => 2);
    assert.deepStrictEqual(await k.dispatch("e.serial", {}), [1, 2]);
  });

  /* ---- 应用：bundle + 沙箱插件 + MCP ---- */
  const tmpDb = path.join(os.tmpdir(), "cms-mvp-test-" + Date.now() + ".json");
  const app = await createApp({storeFile: tmpDb, pluginTimeoutMs: 800});
  const {kernel} = app;

  await t("组装树：核心 bundle 与沙箱插件全部 ACTIVE", async () => {
    const comp = kernel.dumpComposition();
    for (const id of ["core.content", "core.tools", "core.ai", "acme.seo-audit", "acme.inquiry"])
      assert.strictEqual(comp.plugins.find(p => p.id === id).state, "ACTIVE", id);
    assert.ok(comp.pages.includes("acme.seo-audit/seo-audit"));
    assert.ok(comp.tools.some(t2 => t2.name === "plugin.seo.audit"));
  });
  await t("沙箱插件 Tool 经能力网关读写内容", async () => {
    const summary = await kernel.callTool("plugin.seo.summary", {}, actor("editor"));
    assert.strictEqual(typeof summary.total, "number");
    const r = await kernel.callTool("plugin.seo.audit_batch", {}, actor("editor"));
    assert.ok(r.audited >= 0);
  });
  await t("发布流：editor 无 publish 能力被拒，admin 发布触发 SEO 钩子补分", async () => {
    await assert.rejects(() => kernel.callTool("content.publish", {id: 3}, actor("editor")), /无能力/);
    const e = await kernel.callTool("content.publish", {id: 3}, actor("admin"));
    assert.strictEqual(e.status, "published");
    assert.strictEqual(typeof e.seoScore, "number");
  });
  await t("恶意插件：越权发布被拒、沙箱无 require/process、死循环超时 kill 后可恢复", async () => {
    await assert.rejects(() => kernel.callTool("evil.steal", {}, actor("admin")), /未获能力/);
    const esc = await kernel.callTool("evil.escape", {}, actor("viewer"));
    assert.strictEqual(esc.require, "undefined");
    assert.strictEqual(esc.process, "undefined");
    await assert.rejects(() => kernel.callTool("evil.loop", {}, actor("editor")), /超时/);
    const again = await kernel.callTool("evil.escape", {}, actor("viewer"));
    assert.strictEqual(again.require, "undefined");
  });
  await t("AI 生成页面通过 Schema 校验", async () => {
    const r = await kernel.callTool("ai.generate_page", {prompt: "做一个产品库存看板"}, actor("editor"));
    assert.strictEqual(r.validation.ok, true);
    assert.strictEqual(r.schema.id, "ai-product-board");
  });
  await t("MCP：discover / tools 按 scope 过滤 / call / 未授权拒绝", async () => {
    const d = await app.handleMcp({id: 1, method: "server/discover"}, "demo-read");
    assert.ok(d.result.capabilities.tools);
    const list = await app.handleMcp({id: 2, method: "tools/list"}, "demo-read");
    const names = list.result.tools.map(x => x.name);
    assert.ok(names.includes("content.list"));
    assert.ok(!names.includes("content.publish"));
    const call = await app.handleMcp({id: 3, method: "tools/call",
      params: {name: "content.list", arguments: {type: "article"}}}, "demo-read");
    assert.ok(call.result.structuredContent.items.length > 0);
    const denied = await app.handleMcp({id: 4, method: "tools/call",
      params: {name: "content.publish", arguments: {id: 1}}}, "demo-read");
    assert.ok(denied.error);
    const noauth = await app.handleMcp({id: 5, method: "tools/list"}, "wrong");
    assert.ok(noauth.error);
  });
  await t("禁用 SEO 插件后 Tool 与页面消失，重新启用恢复", async () => {
    await kernel.disablePlugin("acme.seo-audit");
    assert.strictEqual(kernel.tools.has("plugin.seo.audit"), false);
    assert.strictEqual(kernel.pages.has("acme.seo-audit/seo-audit"), false);
    await kernel.enablePlugin("acme.seo-audit");
    assert.strictEqual(kernel.tools.has("plugin.seo.audit"), true);
    assert.strictEqual(kernel.pages.has("acme.seo-audit/seo-audit"), true);
  });

  await t("示例插件 multilingual-check：覆盖报告 / AI 译稿进 KV / viewer 被拒", async () => {
    const tmpDb2 = path.join(os.tmpdir(), "cms-mvp-test-ex-" + Date.now() + ".json");
    const ex = await createApp({storeFile: tmpDb2, pluginTimeoutMs: 800,
      pluginsDir: path.join(__dirname, "..", "examples")});
    try {
      const comp = ex.kernel.dumpComposition();
      assert.strictEqual(
        comp.plugins.find(p => p.id === "acme.multilingual-check").state, "ACTIVE");
      assert.ok(comp.pages.includes("acme.multilingual-check/i18n-coverage"));
      const cov = await ex.kernel.callTool("i18n.coverage", {}, actor("viewer"));
      assert.strictEqual(cov.total, 5);
      assert.strictEqual(cov.missingCount, 5); // 种子数据均无英文版
      assert.strictEqual(cov.coveragePercent, 0);
      await assert.rejects(
        () => ex.kernel.callTool("i18n.draft", {id: 4}, actor("viewer")), /无能力/);
      const draft = await ex.kernel.callTool("i18n.draft", {id: 4}, actor("editor"));
      assert.strictEqual(draft.status, "pending-review");
      const drafts = await ex.kernel.callTool("i18n.drafts", {}, actor("editor"));
      assert.strictEqual(drafts.total, 1);
      assert.strictEqual(drafts.items[0].entryId, 4);
    } finally {
      for (const s of ex.sandboxes.values()) s.kill();
      fs.rmSync(tmpDb2, {force: true});
    }
  });

  for (const s of app.sandboxes.values()) s.kill();
  fs.rmSync(tmpDb, {force: true});
  console.log("\n全部 " + n + " 项测试通过");
  process.exit(0);
})().catch(e => { console.error("FAIL", e); process.exit(1); });
