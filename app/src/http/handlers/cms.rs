use cms_kernel::Actor;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{json, Value};

use crate::cms::cms;

fn role(request: &Request) -> String {
    request
        .header("x-role")
        .unwrap_or("editor")
        .to_string()
}

fn ok(result: Value) -> Json<Value> {
    Json(json!({"ok": true, "result": result}))
}
fn err(message: String) -> Json<Value> {
    Json(json!({"ok": false, "error": message}))
}

/// React 后台（Inertia）：插件状态、Schema 页面、内容、AI 生成
pub async fn admin(request: Request) -> Page {
    let cms = cms();
    let composition = cms.kernel.dump_composition();
    let entries = cms.db.lock().unwrap()["entries"].clone();
    let generated = cms.db.lock().unwrap()["generatedPages"].clone();
    inertia::render(
        "Admin",
        props! {
            composition => composition,
            entries => entries,
            generatedPages => generated,
            role => role(&request),
            laravelVersion => laravel::VERSION,
        },
    )
}

pub async fn composition() -> Json<Value> {
    Json(cms().kernel.dump_composition())
}

pub async fn audit() -> Json<Value> {
    let log = cms().kernel.audit_log();
    Json(json!(log.iter().rev().take(100).collect::<Vec<_>>()))
}

/// POST /api/tools/{name}
pub async fn tool_call(request: Request) -> Json<Value> {
    let path = request.path().to_string();
    let name = path
        .trim_start_matches("/api/tools/")
        .trim_start_matches("api/tools/")
        .to_string();
    let body: Value = request.json().unwrap_or_else(|_| json!({}));
    let params = body["params"].clone();
    let actor = Actor::user(&role(&request));
    match cms().kernel.call_tool(&name, params, &actor).await {
        Ok(result) => ok(result),
        Err(e) => err(e),
    }
}

/// POST /api/plugins/{id}/{enable|disable}
pub async fn plugin_toggle(request: Request) -> Json<Value> {
    let actor = Actor::user(&role(&request));
    if !actor.user_caps.contains(&"plugin:manage".to_string()) {
        return err("需要 plugin:manage 能力（admin）".to_string());
    }
    let path = request.path().to_string();
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    // ["api", "plugins", "{id}", "{action}"]
    let (id, action) = (parts.get(2).copied().unwrap_or(""), parts.get(3).copied().unwrap_or(""));
    let kernel = cms().kernel.clone();
    let done = match action {
        "disable" => kernel.disable_plugin(id),
        "enable" => kernel.enable_plugin(id),
        _ => false,
    };
    if done {
        ok(json!({"state": format!("{:?}", kernel.fiber_state(id))}))
    } else {
        err(format!("插件操作失败 {id} {action}"))
    }
}

/// GET /api/content/{type} —— Delivery API（仅已发布）
pub async fn delivery(request: Request) -> Json<Value> {
    let path = request.path().to_string();
    let ty = path.rsplit('/').next().unwrap_or("").to_string();
    let items: Vec<Value> = cms().db.lock().unwrap()["entries"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e["type"].as_str() == Some(&ty) && e["status"] == "published")
        .collect();
    Json(json!({"items": items}))
}

/// POST /api/ai/generate-page
pub async fn generate_page(request: Request) -> Json<Value> {
    let body: Value = request.json().unwrap_or_else(|_| json!({}));
    let actor = Actor::user(&role(&request));
    match cms()
        .kernel
        .call_tool("ai.generate_page", json!({"prompt": body["prompt"]}), &actor)
        .await
    {
        Ok(result) => ok(result),
        Err(e) => err(e),
    }
}

/// POST /mcp —— MCP Server（JSON-RPC，Bearer token scope）
pub async fn mcp(request: Request) -> Json<Value> {
    let token = request.bearer_token().unwrap_or("").to_string();
    let body: Value = request.json().unwrap_or_else(|_| json!({}));
    Json(cms().handle_mcp(&body, &token).await)
}

/// GET /api/page-schema?key=plugin/page
pub async fn page_schema(request: Request) -> Json<Value> {
    let url = request.full_url().to_string();
    let key = url
        .split("key=")
        .nth(1)
        .map(|s| s.split('&').next().unwrap_or(""))
        .unwrap_or("")
        .replace("%2F", "/")
        .replace("%2f", "/");
    match cms().kernel.page(&key) {
        Some(schema) => Json(schema),
        None => err(format!("页面不存在 {key}")),
    }
}

/// 三平面入口：/admin-api/v1/*、/agent/v1/*、/delivery/v1/* 及根级产物。
/// Bearer token = 会话 token 或 API key；x-role 仅作本地演示回退（无用户时）。
pub async fn plane(request: Request) -> Response {
    let method = format!("{:?}", request.method()).to_uppercase();
    let path = request.path().to_string();
    let full_url = request.full_url().to_string();
    let mut query = std::collections::HashMap::new();
    if let Some(qs) = full_url.split('?').nth(1) {
        for pair in qs.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                query.insert(
                    k.replace("%5B", "[").replace("%5D", "]"),
                    v.replace('+', " ").replace("%20", " "),
                );
            }
        }
    }
    let body: Value = request.json().unwrap_or_else(|_| json!({}));
    let token = request.bearer_token().unwrap_or("").to_string();
    let cms = cms();
    let mut auth = crate::full::authenticate(&cms, &token);
    if auth.user.is_none() && auth.api_key.is_none() {
        if std::env::var("CMS_ALLOW_ROLE_HEADER").as_deref() == Ok("1") {
            if let Some(role) = request.header("x-role") {
            // 本地演示模式：仅 CMS_ALLOW_ROLE_HEADER=1 时生效（dev.sh 设置，生产勿开）
            auth.role = role.to_string();
            auth.actor = format!("demo:{role}");
            auth.caps = cms_kernel::role_caps(role).iter().map(|s| s.to_string()).collect();
            auth.user = Some(json!({"id": 0, "email": "demo@local", "role": role,
                                    "displayName": "演示用户", "status": "active"}));
            }
        }
    }
    let idem = request.header("idempotency-key").map(|s| s.to_string());
    let resp = crate::full::dispatch(&cms, &method, &path, &query, &body, &auth,
                                     idem.as_deref()).await;
    let status = StatusCode::from_u16(resp.status).unwrap_or(StatusCode::OK);
    match resp.text {
        Some((ct, text)) => (status, text.with_header("content-type", ct)).into_response(),
        None => (status, Json(resp.body)).into_response(),
    }
}

/// 插件路由：/p/{pluginId}/{path} → 插件工具（WordPress register_rest_route 等价物）。
/// public 路由免登录，但仍走 插件能力 ∩ 工具能力；非 public 需 Bearer <redacted>。
/// 工具返回 {contentType, body} 时按原文输出（如 RSS XML），否则 JSON。
pub async fn plugin_route(request: Request) -> Response {
    let method = format!("{:?}", request.method()).to_uppercase();
    let path = request.path().to_string();
    let key = path.trim_start_matches("/p/").trim_start_matches("p/").to_string();
    let cms = cms();
    let Some((owner, route, plugin_perms)) = cms.kernel.route(&key) else {
        return (StatusCode::NOT_FOUND, "插件路由不存在").into_response();
    };
    if route.method.to_uppercase() != method {
        return (StatusCode::METHOD_NOT_ALLOWED, "方法不允许").into_response();
    }
    let tool_cap = cms.kernel.dump_composition()["tools"].as_array()
        .and_then(|tools| tools.iter().find(|t| t["name"] == route.tool))
        .and_then(|t| t["cap"].as_str().map(|s| s.to_string()))
        .unwrap_or_default();
    let actor = if route.public {
        Actor {
            label: format!("public-route:{owner}"),
            role: "viewer".to_string(),
            user_caps: vec![tool_cap],
            plugin_caps: Some(plugin_perms),
        }
    } else {
        let token = request.bearer_token().unwrap_or("").to_string();
        let auth = crate::full::authenticate(&cms, &token);
        if auth.user.is_none() && auth.api_key.is_none() {
            return (StatusCode::UNAUTHORIZED, "需要登录").into_response();
        }
        let mut actor = Actor::user(&auth.role);
        actor.user_caps = auth.caps.clone();
        actor.plugin_caps = Some(plugin_perms);
        actor
    };
    let body: Value = request.json().unwrap_or_else(|_| json!({}));
    let mut params = if body.is_object() { body } else { json!({}) };
    params["path"] = json!(key);
    params["method"] = json!(method);
    match cms.kernel.call_tool(&route.tool, params, &actor).await {
        Ok(result) => {
            if let (Some(ct), Some(body)) = (result["contentType"].as_str(), result["body"].as_str()) {
                (StatusCode::OK, body.to_string())
                    .into_response()
                    .with_header("content-type", ct)
            } else {
                Json(result).into_response()
            }
        }
        Err(e) => (StatusCode::FORBIDDEN, e).into_response(),
    }
}

/// GET /media-files/{name} —— 媒体文件静态服务（落盘存储，防路径穿越，长缓存）
pub async fn media_file(request: Request) -> Response {
    let path = request.path().to_string();
    let name = path.trim_start_matches("/media-files/").trim_start_matches("media-files/");
    if name.is_empty() || name.contains('/') || name.contains("..") {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }
    let file = crate::full::media_dir().join(name);
    match std::fs::read(&file) {
        Ok(bytes) => {
            let ct = match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
                "png" => "image/png", "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif", "webp" => "image/webp", "svg" => "image/svg+xml",
                "avif" => "image/avif", "mp4" => "video/mp4", "webm" => "video/webm",
                "mp3" => "audio/mpeg", "pdf" => "application/pdf",
                _ => "application/octet-stream",
            };
            (StatusCode::OK, bytes).into_response()
                .with_header("content-type", ct)
                .with_header("cache-control", "public, max-age=31536000, immutable")
        }
        Err(_) => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}

/// GET / 与前端页面（主题 SSR）
/// GET /build/{*path} —— 后台前端构建产物（app/public/build）。
/// 必须显式注册在前台 catch-all 之前，否则主题路由会吞掉 JS/CSS，后台白屏。
pub async fn build_asset(request: Request) -> Response {
    let path = request.path().to_string();
    let name = path.trim_start_matches("/build/").trim_start_matches("build/");
    if name.contains("..") || name.starts_with('/') {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }
    let file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("public").join("build").join(name);
    match std::fs::read(&file) {
        Ok(bytes) => {
            let ct = match name.rsplit('.').next().unwrap_or("") {
                "js" | "mjs" => "text/javascript; charset=utf-8",
                "css" => "text/css; charset=utf-8",
                "json" | "map" => "application/json",
                "svg" => "image/svg+xml",
                "png" => "image/png",
                "woff2" => "font/woff2",
                "woff" => "font/woff",
                _ => "application/octet-stream",
            };
            (StatusCode::OK, bytes).into_response()
                .with_header("content-type", ct)
                .with_header("cache-control", "public, max-age=31536000, immutable")
        }
        Err(_) => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}

pub async fn frontend(request: Request) -> Response {
    let path = request.path().trim_start_matches('/').to_string();
    let db = cms().db.lock().unwrap().clone();
    // Markdown twin（GEO）：/product/{slug}.md
    if path.ends_with(".md") {
        return match crate::theme::render_markdown(&db, &path) {
            Some(md) => (StatusCode::OK, md).into_response()
                .with_header("content-type", "text/markdown; charset=utf-8")
                .with_header("cache-control", "public, max-age=60"),
            None => (StatusCode::NOT_FOUND, "not found").into_response(),
        };
    }
    let (status, html) = crate::theme::render_frontend(&db, &path);
    let code = if status == 404 { StatusCode::NOT_FOUND } else { StatusCode::OK };
    (code, html).into_response()
        .with_header("content-type", "text/html; charset=utf-8")
        .with_header("cache-control", "public, max-age=60")
}

/// GET /theme-assets/{name}
pub async fn theme_asset(request: Request) -> Response {
    let path = request.path().to_string();
    let name = path.trim_start_matches("/theme-assets/").trim_start_matches("theme-assets/");
    let db = cms().db.lock().unwrap().clone();
    match crate::theme::theme_asset(&db, name) {
        Some((ct, bytes)) => (StatusCode::OK, bytes).into_response()
            .with_header("content-type", &ct)
            .with_header("cache-control", "public, max-age=3600"),
        None => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}

/// POST /inquiry —— 前台询盘表单（落 KV inquiries，后台询盘插件可见）
pub async fn inquiry(request: Request) -> Response {
    let body: Value = request.json().unwrap_or_else(|_| json!({}));
    let get = |k: &str| body[k].as_str().unwrap_or("").to_string();
    let (name, email, message) = (get("name"), get("email"), get("message"));
    if name.is_empty() || !email.contains('@') || message.is_empty() {
        return (StatusCode::UNPROCESSABLE_ENTITY, "name/email/message required").into_response();
    }
    let cms = cms();
    {
        let mut db = cms.db.lock().unwrap();
        if db["kv"]["inquiries"].is_null() {
            db["kv"]["inquiries"] = json!([]);
        }
        let id = crate::full::next_id_pub(&mut db);
        db["kv"]["inquiries"].as_array_mut().unwrap().push(json!({
            "id": id, "name": name, "email": email, "company": get("company"),
            "country": get("country"), "message": message,
            "locale": get("locale"), "page": get("page"),
            "attribution": body["attribution"].clone(),
            "channel": crate::full::channel_of(
                body["attribution"]["lastTouch"]["utm"]["source"].as_str().unwrap_or(""),
                body["attribution"]["lastTouch"]["referrer"].as_str().unwrap_or("")),
            "source": "website-form", "status": "new",
            "createdAt": crate::full::now(),
        }));
    }
    cms.save();
    (StatusCode::OK, json!({"ok": true}).to_string()).into_response()
        .with_header("content-type", "application/json")
}

/// POST /collect —— 第一方埋点采集（pageview/product_view/whatsapp_click）
pub async fn collect(request: Request) -> Response {
    let body: Value = request.json().unwrap_or_else(|_| json!({}));
    let event = body["event"].as_str().unwrap_or("");
    if !["pageview", "product_view", "whatsapp_click", "inquiry_start"].contains(&event) {
        return (StatusCode::UNPROCESSABLE_ENTITY, "unknown event").into_response();
    }
    let cms = cms();
    {
        let mut db = cms.db.lock().unwrap();
        if db["analyticsEvents"].is_null() {
            db["analyticsEvents"] = json!([]);
        }
        let id = crate::full::next_id_pub(&mut db);
        let utm = json!({
            "source": body["utm"]["source"].as_str().unwrap_or(""),
            "medium": body["utm"]["medium"].as_str().unwrap_or(""),
            "campaign": body["utm"]["campaign"].as_str().unwrap_or(""),
            "term": body["utm"]["term"].as_str().unwrap_or(""),
            "content": body["utm"]["content"].as_str().unwrap_or(""),
        });
        db["analyticsEvents"].as_array_mut().unwrap().push(json!({
            "id": id, "event": event,
            "path": body["path"].as_str().unwrap_or("/"),
            "locale": body["locale"].as_str().unwrap_or(""),
            "referrer": body["referrer"].as_str().unwrap_or(""),
            "utm": utm,
            "visitor": body["visitor"].as_str().unwrap_or(""),
            "session": body["session"].as_str().unwrap_or(""),
            "at": crate::full::now(),
        }));
        // 保留最近 20000 条
        if let Some(events) = db["analyticsEvents"].as_array_mut() {
            if events.len() > 20000 {
                let drop = events.len() - 20000;
                events.drain(..drop);
            }
        }
    }
    cms.save();
    (StatusCode::OK, "{\"ok\":true}").into_response()
        .with_header("content-type", "application/json")
}
