use laravel::prelude::*;

use crate::http::handlers::cms;

pub fn routes(route: &mut Router) {
    route.get("/composition", cms::composition);
    route.get("/page-schema", cms::page_schema);
    route.get("/audit", cms::audit);
    route.post("/tools/{name}", cms::tool_call);
    route.post("/plugins/{id}/{action}", cms::plugin_toggle);
    route.get("/content/{type}", cms::delivery);
    route.post("/ai/generate-page", cms::generate_page);
}
