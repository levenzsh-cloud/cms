"use strict";
/* 外贸询盘插件：数据存插件私有 KV（宿主托管、配额隔离） */
const SEED = [
  {id: 1, company: "Nordic Living AB", country: "瑞典", status: "待跟进", owner: null},
  {id: 2, company: "OfficePro GmbH", country: "德国", status: "已报价", owner: "小王"},
  {id: 3, company: "SitWell Inc", country: "美国", status: "待跟进", owner: null},
  {id: 4, company: "Maison Bureau", country: "法国", status: "已成交", owner: "小李"},
];
async function load(ctx) {
  let items = await ctx.kv.get("inquiries");
  if (!items) { items = SEED; await ctx.kv.set("inquiries", items); }
  return items;
}
module.exports = {
  tools: {
    "inquiry.list": async (params, ctx) => ({items: await load(ctx)}),
    "inquiry.stats": async (params, ctx) => {
      const items = await load(ctx);
      return {total: 128, pending: items.filter(i => i.status === "待跟进").length,
        quoted: 41, daily: [
          {day: "周一", count: 12}, {day: "周二", count: 19}, {day: "周三", count: 15},
          {day: "周四", count: 24}, {day: "周五", count: 21}, {day: "周六", count: 8},
          {day: "周日", count: 6}]};
    },
    "inquiry.lifecycle": async (params, ctx) => {
      const log = (await ctx.kv.get("lifecycleLog")) || [];
      log.push({ at: new Date().toISOString(),
        from: params.fromVersion || null, to: params.toVersion || null });
      await ctx.kv.set("lifecycleLog", log);
      return { ok: true, entries: log.length };
    },
    "inquiry.digest": async (params, ctx) => {
      const items = await load(ctx);
      const digest = {
        at: new Date().toISOString(),
        total: items.length,
        pending: items.filter(i => i.status === "待跟进").length,
      };
      await ctx.kv.set("lastDigest", digest);
      return digest;
    },
    "inquiry.assign": async (params, ctx) => {
      const items = await load(ctx);
      const it = items.find(i => i.id === params.id);
      if (!it) throw new Error("询盘不存在");
      it.owner = params.owner || "我"; it.status = "跟进中";
      await ctx.kv.set("inquiries", items);
      return it;
    },
  },
};
