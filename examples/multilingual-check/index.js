"use strict";
/* 示例插件：多语言覆盖检查（外贸独立站场景）
   演示一个第三方插件如何只靠 ctx 能力完成完整功能：
   读内容（content:read）→ 调 AI 生成译稿（ai:generate）→ 存插件私有 KV。
   它没有 content:write，所以译稿只能进自己的 KV，不能直接改内容——
   这正是能力模型想要的：先审后发，插件不越权。 */

function missingFields(entry) {
  const missing = [];
  if (!entry.titleEn) missing.push("titleEn");
  if (entry.type === "article" && !entry.bodyEn) missing.push("bodyEn");
  return missing;
}

async function allEntries(ctx) {
  const [articles, products] = await Promise.all([
    ctx.content.list({type: "article"}),
    ctx.content.list({type: "product"}),
  ]);
  return [...articles.items, ...products.items];
}

module.exports = {
  tools: {
    /* 覆盖率报告：后台页面和 MCP/Agent 都能调同一份 */
    "i18n.coverage": async (params, ctx) => {
      const entries = await allEntries(ctx);
      const missing = entries
        .map(e => ({id: e.id, title: e.title, type: e.type, status: e.status,
                    missing: missingFields(e)}))
        .filter(e => e.missing.length > 0);
      const covered = entries.length - missing.length;
      return {
        total: entries.length,
        covered,
        missingCount: missing.length,
        coveragePercent: entries.length
          ? Math.round((covered / entries.length) * 100) : 100,
        missing,
      };
    },

    /* 为一条内容生成英文译稿，存插件私有 KV，等待人工审阅。
       viewer 没有 ai:generate，调用会在能力网关被拒。 */
    "i18n.draft": async (params, ctx) => {
      const entry = await ctx.content.get({id: params.id});
      if (!entry) throw new Error("条目不存在 " + params.id);
      const locale = params.locale || "en";
      const result = await ctx.ai.generate({
        task: "translate",
        prompt: "把以下" + (entry.type === "product" ? "产品" : "文章") +
          "标题翻译成英文，只输出译文：" + entry.title,
      });
      const draft = {
        entryId: entry.id, locale, sourceTitle: entry.title,
        draftText: result.text, status: "pending-review",
        createdAt: new Date().toISOString(),
      };
      await ctx.kv.set("draft:" + entry.id + ":" + locale, draft);
      await ctx.log("已生成译稿 entry=" + entry.id + " locale=" + locale);
      return draft;
    },

    /* 列出待审译稿（演示 KV 里的状态如何读回） */
    "i18n.drafts": async (params, ctx) => {
      const entries = await allEntries(ctx);
      const drafts = [];
      for (const e of entries) {
        const d = await ctx.kv.get("draft:" + e.id + ":en");
        if (d) drafts.push(d);
      }
      return {items: drafts, total: drafts.length};
    },
  },
};
