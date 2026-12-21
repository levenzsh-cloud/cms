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
