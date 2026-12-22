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
    // 会话：Bearer 优先（API/Agent），否则 HttpOnly Cookie（后台浏览器）
    let cookie_header = request.header("cookie").unwrap_or("").to_string();
    let cookie_val = |name: &str| cookie_header.split(';')
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == name).map(|(_, v)| v.to_string());
    let bearer = request.bearer_token().unwrap_or("").to_string();
    let via_cookie = bearer.is_empty() && cookie_val("cms-session").is_some();
    let token = if bearer.is_empty() {
        cookie_val("cms-session").unwrap_or_default()
    } else { bearer };
    // CSRF：Cookie 鉴权的写请求必须带双提交 token（Bearer 不受影响）
    if via_cookie && method != "GET" && path.starts_with("/admin-api/") {
        let csrf_cookie = cookie_val("cms-csrf").unwrap_or_default();
        let csrf_header = request.header("x-csrf-token").unwrap_or("");
        if csrf_cookie.is_empty() || csrf_cookie != csrf_header {
            return (StatusCode::FORBIDDEN,
                Json(json!({"error": {"code": "csrf_failed",
                    "message": "CSRF 校验失败，请刷新页面重试"}}))).into_response();
        }
    }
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
    // 登录类响应下发 HttpOnly 会话 Cookie + CSRF 双提交 Cookie
    let session_token = resp.body["token"].as_str().unwrap_or("").to_string();
    let mut response = match resp.text {
        Some((ct, text)) => (status, text.with_header("content-type", ct)).into_response(),
        None => (status, Json(resp.body)).into_response(),
    };
    if !session_token.is_empty() {
        let csrf = crate::full::rand_hex(16);
        let secure = std::env::var("CMS_COOKIE_SECURE").as_deref() == Ok("1");
        response = response
            .with_cookie(laravel::cookie::Cookie::new("cms-session", session_token)
                .path("/").http_only(true).secure(secure).forever())
            .with_cookie(laravel::cookie::Cookie::new("cms-csrf", csrf)
                .path("/").http_only(false).secure(secure).forever());
    }
    if path.ends_with("/auth/logout") {
        response = response
            .without_cookie(laravel::cookie::Cookie::new("cms-session", "").path("/"))
            .without_cookie(laravel::cookie::Cookie::new("cms-csrf", "").path("/"));
    }
    response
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
    let file = crate::cms::workspace_root()
        .join("app").join("public").join("build").join(name);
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

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// GET /forms/{slug} —— 公开表单页（可 iframe 嵌入任意网站）
pub async fn form_page(request: Request) -> Response {
    let slug = request.path().trim_start_matches("/forms/").to_string();
    let cms = cms();
    let form = {
        let db = cms.db.lock().unwrap();
        db["forms"].as_array().cloned().unwrap_or_default()
            .into_iter().find(|f| f["slug"] == slug && f["enabled"] != false)
    };
    let Some(form) = form else {
        return (StatusCode::NOT_FOUND, "form not found").into_response();
    };
    let mut fields_html = String::new();
    for f in form["fields"].as_array().cloned().unwrap_or_default() {
        let key = esc(f["key"].as_str().unwrap_or(""));
        let label = esc(f["label"].as_str().unwrap_or(&key));
        let req = if f["required"] == true { " required" } else { "" };
        let star = if f["required"] == true { " *" } else { "" };
        let input = match f["type"].as_str().unwrap_or("text") {
            "textarea" => format!("<textarea name=\"{key}\" rows=4{req}></textarea>"),
            "select" => {
                let opts: String = f["options"].as_array().cloned().unwrap_or_default()
                    .iter().map(|o| {
                        let o = esc(o.as_str().unwrap_or(""));
                        format!("<option>{o}</option>")
                    }).collect();
                format!("<select name=\"{key}\"{req}><option value=\"\"></option>{opts}</select>")
            }
            "checkbox" => format!("<input type=\"checkbox\" name=\"{key}\" value=\"yes\">"),
            t => format!("<input type=\"{}\" name=\"{key}\"{req}>",
                if ["email", "tel", "number", "date", "url"].contains(&t) { t } else { "text" }),
        };
        fields_html += &format!(
            "<label>{label}{star}{input}</label>");
    }
    let name = esc(form["name"].as_str().unwrap_or("表单"));
    let desc = esc(form["description"].as_str().unwrap_or(""));
    let html = format!(r#"<!DOCTYPE html><html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>{name}</title>
<style>body{{font-family:system-ui,sans-serif;max-width:560px;margin:40px auto;padding:0 20px;color:#18181b}}
label{{display:block;margin:14px 0;font-size:14px;font-weight:500}}
input,textarea,select{{display:block;width:100%;margin-top:6px;padding:9px 12px;border:1px solid #d4d4d8;border-radius:8px;font-size:14px;box-sizing:border-box}}
button{{background:#4f46e5;color:#fff;border:0;padding:10px 22px;border-radius:8px;font-size:14px;cursor:pointer}}
.hp{{position:absolute;left:-9999px}}#msg{{margin-top:14px;font-size:14px}}</style></head>
<body><h1 style="font-size:24px">{name}</h1><p style="color:#71717a">{desc}</p>
<form id="f">{fields_html}<input class="hp" name="_hp" tabindex="-1" autocomplete="off">
<button type="submit">提交</button><div id="msg"></div></form>
<script>document.getElementById('f').addEventListener('submit',async e=>{{e.preventDefault();
const data=Object.fromEntries(new FormData(e.target).entries());
data.page=document.referrer||location.href;
const r=await fetch(location.pathname+'/submit',{{method:'POST',headers:{{'content-type':'application/json'}},body:JSON.stringify(data)}});
const d=await r.json().catch(()=>({{}}));
document.getElementById('msg').textContent=r.ok?(d.message||'提交成功'):(d.message||'提交失败，请检查必填项');
if(r.ok)e.target.reset();}});</script></body></html>"#);
    (StatusCode::OK, html).into_response()
        .with_header("content-type", "text/html; charset=utf-8")
}

/// POST /forms/{slug}/submit —— 公开提交（蜜罐防垃圾 + 必填校验）
pub async fn form_submit(request: Request) -> Response {
    let slug = request.path().trim_start_matches("/forms/")
        .trim_end_matches("/submit").to_string();
    let body: Value = request.json().unwrap_or_else(|_| json!({}));
    // 蜜罐：机器人填了隐藏字段，假装成功
    if !body["_hp"].as_str().unwrap_or("").is_empty() {
        return (StatusCode::OK, json!({"ok": true}).to_string()).into_response()
            .with_header("content-type", "application/json");
    }
    let cms = cms();
    let mut db = cms.db.lock().unwrap();
    let Some(form) = db["forms"].as_array().cloned().unwrap_or_default()
        .into_iter().find(|f| f["slug"] == slug && f["enabled"] != false) else {
        return (StatusCode::NOT_FOUND, json!({"message": "表单不存在"}).to_string())
            .into_response().with_header("content-type", "application/json");
    };
    let mut data = json!({});
    for f in form["fields"].as_array().cloned().unwrap_or_default() {
        let key = f["key"].as_str().unwrap_or("");
        let val = body[key].as_str().unwrap_or("").trim().to_string();
        if f["required"] == true && val.is_empty() {
            return (StatusCode::UNPROCESSABLE_ENTITY,
                json!({"message": format!("{} 必填", f["label"].as_str().unwrap_or(key))}).to_string())
                .into_response().with_header("content-type", "application/json");
        }
        if f["type"] == "email" && !val.is_empty() && !val.contains('@') {
            return (StatusCode::UNPROCESSABLE_ENTITY,
                json!({"message": "邮箱格式不正确"}).to_string())
                .into_response().with_header("content-type", "application/json");
        }
        data[key] = json!(val.chars().take(5000).collect::<String>());
    }
    if db["formSubmissions"].is_null() { db["formSubmissions"] = json!([]); }
    let id = crate::full::next_id_pub(&mut db);
    db["formSubmissions"].as_array_mut().unwrap().push(json!({
        "id": id, "formSlug": slug, "data": data,
        "page": body["page"].as_str().unwrap_or(""),
        "status": "new", "createdAt": crate::full::now(),
    }));
    let msg = form["successMessage"].as_str().unwrap_or("提交成功").to_string();
    drop(db);
    cms.save();
    (StatusCode::OK, json!({"ok": true, "message": msg}).to_string()).into_response()
        .with_header("content-type", "application/json")
}
