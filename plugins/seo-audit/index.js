"use strict";
/* SEO 审计插件：运行在沙箱进程，只能通过 ctx 能力访问宿主 */
function score(entry) {
  let s = 40;
  if (entry.title && entry.title.length >= 6) s += 20;
  if (entry.title && entry.title.length >= 10) s += 10;
  if (entry.body && entry.body.length > 2) s += 15;
  return Math.min(98, s + (entry.id % 7));
}
module.exports = {
  hooks: {
    /* waterfall：发布前变换条目（补 SEO 分），返回新 payload */
    beforePublish: async (entry, ctx) => {
      const seoScore = score(entry);
      await ctx.log("beforePublish " + entry.title + " -> " + seoScore);
      return Object.assign({}, entry, {seoScore});
    },
  },
  tools: {
    "plugin.seo.summary": async (params, ctx) => {
      const {items} = await ctx.content.list({type: "article"});
      const scored = items.filter(a => a.seoScore != null);
      return {total: scored.length,
        avgScore: scored.length ? scored.reduce((x, a) => x + a.seoScore, 0) / scored.length : 0,
        unscored: items.length - scored.length};
    },
    "plugin.seo.audit": async (params, ctx) => {
      const entry = await ctx.content.get({id: params.id});
      if (!entry) throw new Error("条目不存在");
      return ctx.content.update({id: entry.id, patch: {seoScore: score(entry)}});
    },
    "plugin.seo.audit_batch": async (params, ctx) => {
      const {items} = await ctx.content.list({type: "article"});
      let n = 0;
      for (const a of items) if (a.seoScore == null) {
        await ctx.content.update({id: a.id, patch: {seoScore: score(a)}}); n++;
      }
      return {audited: n};
    },
  },
};
