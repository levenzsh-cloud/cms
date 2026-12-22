use laravel::prelude::*;

use crate::http::handlers::cms;

pub fn routes(route: &mut Router) {
    // 后台（WordPress 式 /admin）
    route.get("/admin", cms::admin);
    route.get("/admin/{*path}", cms::admin);
    // 后台构建产物（必须在前台 catch-all 之前）
    route.get("/build/{*path}", cms::build_asset);
    // 前台主题 SSR
    route.get("/", cms::frontend);
    route.get("/theme-assets/{*path}", cms::theme_asset);
    route.get("/{*path}", cms::frontend);

    route.fallback(async || laravel::abort(404));
}
