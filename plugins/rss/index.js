"use strict";
/* RSS 订阅插件：独立后台菜单 + 独立页面 + 公开订阅路由。
   运行在 Lumen 沙箱，只能通过 ctx 能力读已发布内容。 */
function esc(s) {
  return String(s == null ? "" : s)
    .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}
async function publishedArticles(ctx) {
  const { items } = await ctx.content.list({ type: "article" });
  return items.filter((a) => a.status === "published");
}
module.exports = {
  tools: {
    /* 后台页面数据：订阅源概览 */
    "plugin.rss.summary": async (params, ctx) => {
      const items = await publishedArticles(ctx);
      return {
        total: items.length,
        feedUrl: "/p/acme.rss/feed.xml",
        latest: items.length ? items[items.length - 1].title : "—",
      };
    },
    /* 后台页面数据：最近条目 */
    "plugin.rss.items": async (params, ctx) => {
      const items = await publishedArticles(ctx);
      return { items: items.slice(-10).reverse().map((a) => ({
        title: a.title, slug: a.slug, status: a.status,
      })) };
    },
    /* 公开路由 /p/acme.rss/feed.xml 的处理器：返回 RSS 2.0 XML */
    "plugin.rss.feed": async (params, ctx) => {
      const items = await publishedArticles(ctx);
      const now = new Date().toUTCString();
      const entries = items.slice().reverse().map((a) => [
        "    <item>",
        "      <title>" + esc(a.title) + "</title>",
        "      <link>/article/" + esc(a.slug) + "</link>",
        "      <guid isPermaLink=\"false\">article-" + a.id + "</guid>",
        "      <description>" + esc(a.summary || a.body || a.title) + "</description>",
        "    </item>",
      ].join("\n")).join("\n");
      const body = [
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<rss version=\"2.0\">",
        "  <channel>",
        "    <title>Lumen CMS</title>",
        "    <link>/</link>",
        "    <description>由 RSS 插件生成的订阅源</description>",
        "    <lastBuildDate>" + now + "</lastBuildDate>",
        entries,
        "  </channel>",
        "</rss>",
      ].join("\n");
      return { contentType: "application/rss+xml; charset=utf-8", body };
    },
  },
};
