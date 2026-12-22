use laravel::prelude::*;

use crate::http::handlers::cms;

/// 无状态平面路由（无 session / CSRF）：MCP + 三平面 API + 根级产物。
/// 各平面自带 Bearer 鉴权（会话 token / API key / MCP token）。
pub fn routes(route: &mut Router) {
    route.post("/mcp", cms::mcp);
    // 插件路由（contributes.routes）：/p/{pluginId}/{path}
    route.get("/p/{*path}", cms::plugin_route);
    route.get("/media-files/{*path}", cms::media_file);
    route.post("/inquiry", cms::inquiry);
    route.post("/collect", cms::collect);
    route.get("/forms/{slug}", cms::form_page);
    route.post("/forms/{slug}/submit", cms::form_submit);
    route.post("/p/{*path}", cms::plugin_route);
    for prefix in ["/admin-api/v1", "/agent/v1", "/delivery/v1"] {
        route.get(&format!("{prefix}/{{*path}}"), cms::plane);
        route.post(&format!("{prefix}/{{*path}}"), cms::plane);
        route.patch(&format!("{prefix}/{{*path}}"), cms::plane);
        route.put(&format!("{prefix}/{{*path}}"), cms::plane);
        route.delete(&format!("{prefix}/{{*path}}"), cms::plane);
        route.get(prefix, cms::plane);
    }
    for artifact in ["/sitemap.xml", "/robots.txt", "/rss.xml", "/llms.txt",
                     "/llms-full.txt", "/.well-known/agent-cms.json"] {
        route.get(artifact, cms::plane);
    }
}
