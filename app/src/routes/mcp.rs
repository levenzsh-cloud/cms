use laravel::prelude::*;

use crate::http::handlers::cms;

/// MCP 不走 web 中间件组（无 session / CSRF），自带 Bearer token scope 校验
pub fn routes(route: &mut Router) {
    route.post("/mcp", cms::mcp);
}
