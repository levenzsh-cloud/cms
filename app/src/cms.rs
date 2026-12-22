//! CMS 组装：信任微内核 + 第一方 bundle + Lumen 沙箱插件 + MCP。
//! 一切功能都是插件；内核只管装配与信任（架构 §14）。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use cms_kernel::sandbox::{Gateway, SandboxPlugin};
use cms_kernel::schema_ui;
use cms_kernel::{Actor, Kernel, Manifest, PluginCtx};
use serde_json::{json, Value as Json};

pub struct Cms {
pub kernel: Arc<Kernel>,
pub db: Arc<Mutex<Json>>,
pub storage: Arc<crate::storage::Storage>,
}

static CMS: OnceLock<Arc<Cms>> = OnceLock::new();

pub fn cms() -> Arc<Cms> {
CMS.get_or_init(|| Arc::new(Cms::init())).clone()
}

pub fn workspace_root() -> PathBuf {
if let Ok(r) = std::env::var("CMS_ROOT") {
return PathBuf::from(r);
}
// app/ 的上一级即 workspace 根（plugins/、target/ 在此）
PathBuf::from(env!("CARGO_MANIFEST_DIR"))
.parent()
.unwrap()
.to_path_buf()
}

fn plugin_host_bin() -> String {
if let Ok(p) = std::env::var("CMS_PLUGIN_HOST") {
return p;
}
if let Ok(exe) = std::env::current_exe() {
if let Some(dir) = exe.parent() {
let sibling = dir.join("cms-plugin-host");
if sibling.exists() {
return sibling.to_string_lossy().to_string();
}
}
}
workspace_root()
.join("target/debug/cms-plugin-host")
.to_string_lossy()
.to_string()
}

fn seed_db() -> Json {
json!({
"entries": [
{"id": 1, "type": "article", "title": "人体工学椅选购指南", "status": "published", "seoScore": 86, "body": "…", "rev": 3},
{"id": 2, "type": "article", "title": "外贸独立站 SEO 入门", "status": "published", "seoScore": 64, "body": "…", "rev": 2},
{"id": 3, "type": "article", "title": "WhatsApp 获客实操", "status": "draft", "seoScore": null, "body": "…", "rev": 1},
{"id": 4, "type": "product", "title": "ATLAS X1 人体工学椅", "status": "published", "sku": "CHAIR-X1", "stock": 320, "rev": 5},
{"id": 5, "type": "product", "title": "升降桌 Pro", "status": "published", "sku": "DESK-PRO", "stock": 18, "rev": 2}
],
"kv": {}, "settings": {}, "generatedPages": [], "nextId": 100
})
}

impl Cms {
fn init() -> Self {
let root = workspace_root();
let storage = Arc::new(crate::storage::Storage::from_env(&root));
eprintln!("[cms] storage: {}", storage.describe());
let mut db_value = storage.load(&root).unwrap_or_else(seed_db);
crate::full::ensure_db(&mut db_value);
crate::ai::ensure_ai(&mut db_value);
let db = Arc::new(Mutex::new(db_value));
let kernel = Kernel::new();
let cms = Self {
kernel: kernel.clone(),
db: db.clone(),
storage,
};
cms.save();
// 后台任务线程：定时发布/下线 + webhook 重试队列（30s 周期）
{
let db = cms.db.clone();
let storage = cms.storage.clone();
let kernel = cms.kernel.clone();
std::thread::spawn(move || loop {
std::thread::sleep(std::time::Duration::from_secs(30));
let changed = {
let mut guard = db.lock().unwrap();
crate::full::process_due_jobs(&mut guard)
};
if changed {
let snapshot = db.lock().unwrap().clone();
storage.save(&snapshot);
}
// 插件定时任务：到期调用工具，能力 = 插件获批权限
let now = std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
for cron in kernel.crons() {
    let key = cron["key"].as_str().unwrap_or("").to_string();
    let every = cron["everyMinutes"].as_u64().unwrap_or(60).max(1) as i64 * 60;
    let last = {
        let guard = db.lock().unwrap();
        guard["settings"]["cronState"][&key]["lastRun"].as_i64().unwrap_or(0)
    };
    if now - last < every { continue; }
    let perms: Vec<String> = cron["permissions"].as_array().cloned()
        .unwrap_or_default().iter()
        .filter_map(|v| v.as_str().map(|x| x.to_string())).collect();
    let actor = cms_kernel::Actor {
        label: format!("cron:{key}"),
        role: "system".into(),
        user_caps: perms.clone(),
        plugin_caps: Some(perms),
    };
    let tool = cron["tool"].as_str().unwrap_or("").to_string();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all().build();
    let result = match rt {
        Ok(rt) => rt.block_on(kernel.call_tool(&tool, json!({"cron": key}), &actor))
            .map(|_| "ok".to_string()).unwrap_or_else(|e| e),
        Err(e) => e.to_string(),
    };
    {
        let mut guard = db.lock().unwrap();
        guard["settings"]["cronState"][&key] = json!({
            "lastRun": now, "lastResult": result, "tool": tool,
        });
        let snapshot = guard.clone();
        drop(guard);
        storage.save(&snapshot);
    }
}
});
}
cms.register_bundles();
cms.load_sandbox_plugins();
cms.restore_generated_plugins();
cms.restore_mcp_servers();
cms.sync_plugin_blocks();
cms
}

pub fn save(&self) {
let snapshot = self.db.lock().unwrap().clone();
self.storage.save(&snapshot);
}

fn register_bundles(&self) {
let kernel = self.kernel.clone();
let db = self.db.clone();
let save_db = db.clone();
let storage = self.storage.clone();
let save = Arc::new(move || {
let snapshot = save_db.lock().unwrap().clone();
storage.save(&snapshot);
});

// ---- 第一方 bundle：内容引擎 ----
let (db1, save1, kernel1) = (db.clone(), save.clone(), kernel.clone());
kernel.register_plugin(
manifest("core.content", &["ctx.content"], &[], &["content:read", "content:write", "content:publish"]),
"native",
Arc::new(move |ctx: &mut PluginCtx| {
ctx.define_event("entry.beforeSave", "waterfall");
ctx.define_event("entry.beforePublish", "waterfall");
ctx.define_event("entry.afterPublish", "emit");
ctx.define_event("entry.afterSave", "parallel");
ctx.provide("ctx.content");

let db = db1.clone();
ctx.register_tool("content.list", "read", "content:read", "列出条目",
Arc::new(move |params, _actor| {
let db = db.clone();
Box::pin(async move {
let ty = params["type"].as_str().map(|s| s.to_string());
let items: Vec<Json> = db.lock().unwrap()["entries"]
.as_array().cloned().unwrap_or_default()
.into_iter()
.filter(|e| ty.is_none() || e["postType"].as_str() == ty.as_deref())
.map(|e| crate::full::flatten(&e))
.collect();
Ok(json!({"items": items}))
})
}));
let db = db1.clone();
ctx.register_tool("content.get", "read", "content:read", "读取条目",
Arc::new(move |params, _actor| {
let db = db.clone();
Box::pin(async move {
let id = params["id"].as_i64();
Ok(db.lock().unwrap()["entries"].as_array().cloned().unwrap_or_default()
.into_iter().find(|e| e["id"].as_i64() == id)
.map(|e| crate::full::flatten(&e))
.unwrap_or(Json::Null))
})
}));
let (db, save, kernel) = (db1.clone(), save1.clone(), kernel1.clone());
ctx.register_tool("content.create", "write", "content:write", "创建条目（草稿）",
Arc::new(move |params, actor| {
let (db, save, kernel) = (db.clone(), save.clone(), kernel.clone());
Box::pin(async move {
if crate::full::changeset_review_enabled(&db.lock().unwrap()) {
let out = {
let mut guard = db.lock().unwrap();
crate::full::queue_changeset(&mut guard, &actor.label, json!({
"kind": "create", "type": params["type"].as_str().unwrap_or("article"),
"title": params["title"].as_str().unwrap_or("未命名"),
"body": params["body"].as_str().unwrap_or(""), "data": params["data"]}))
};
save();
return Ok(out);
}
let ty = params["type"].as_str().unwrap_or("article").to_string();
let title = params["title"].as_str().unwrap_or("未命名").to_string();
let flat = json!({"type": ty, "title": title, "status": "draft",
"body": params["body"].as_str().unwrap_or("")});
let flat = kernel.dispatch("entry.beforeSave", flat).await?;
let entry = {
let mut guard = db.lock().unwrap();
let id = guard["nextId"].as_i64().unwrap_or(1000);
guard["nextId"] = json!(id + 1);
let mut data = json!({"title": flat["title"], "body": flat["body"]});
if let Some(obj) = params["data"].as_object() {
for (k, v) in obj { data[k] = v.clone(); }
}
let entry = json!({
"id": id, "siteSlug": "default", "postType": ty,
"slug": crate::full::slugify(&title), "locale": "zh-CN",
"status": "draft", "draftData": data, "publishedData": null,
"version": 1, "authorId": null,
"createdAt": crate::full::now(), "updatedAt": crate::full::now(),
"publishedAt": null, "scheduledAt": null, "unpublishAt": null,
"trashedAt": null, "versions": []});
guard["entries"].as_array_mut().unwrap().push(entry.clone());
entry
};
save();
let out = crate::full::flatten(&entry);
let _ = kernel.dispatch("entry.afterSave", out.clone()).await;
Ok(out)
})
}));
let (db, save) = (db1.clone(), save1.clone());
ctx.register_tool("content.update", "write", "content:write", "更新条目",
Arc::new(move |params, actor| {
let (db, save) = (db.clone(), save.clone());
Box::pin(async move {
let id = params["id"].as_i64();
if crate::full::changeset_review_enabled(&db.lock().unwrap()) {
let out = {
let mut guard = db.lock().unwrap();
let before = guard["entries"].as_array().cloned().unwrap_or_default()
.into_iter().find(|e| e["id"].as_i64() == id)
.map(|e| e["draftData"].clone()).unwrap_or(Json::Null);
crate::full::queue_changeset(&mut guard, &actor.label, json!({
"kind": "update", "entryId": id, "patch": params["patch"], "before": before}))
};
save();
return Ok(out);
}
let out = {
let mut guard = db.lock().unwrap();
let entry = guard["entries"].as_array_mut().unwrap()
.iter_mut().find(|e| e["id"].as_i64() == id)
.ok_or_else(|| format!("条目不存在 {id:?}"))?;
if let Some(patch) = params["patch"].as_object() {
for (k, v) in patch {
entry["draftData"][k] = v.clone();
}
}
entry["version"] = json!(entry["version"].as_i64().unwrap_or(1) + 1);
entry["updatedAt"] = json!(crate::full::now());
crate::full::flatten(entry)
};
save();
Ok(out)
})
}));
let (db, save, kernel) = (db1.clone(), save1.clone(), kernel1.clone());
ctx.register_tool("content.publish", "publish", "content:publish", "发布条目",
Arc::new(move |params, actor| {
let (db, save, kernel) = (db.clone(), save.clone(), kernel.clone());
Box::pin(async move {
let id = params["id"].as_i64();
if crate::full::changeset_review_enabled(&db.lock().unwrap()) {
let out = {
let mut guard = db.lock().unwrap();
let before = guard["entries"].as_array().cloned().unwrap_or_default()
.into_iter().find(|e| e["id"].as_i64() == id)
.map(|e| json!({"title": e["draftData"]["title"], "status": e["status"]}))
.unwrap_or(Json::Null);
crate::full::queue_changeset(&mut guard, &actor.label, json!({
"kind": "publish", "entryId": id, "before": before}))
};
save();
return Ok(out);
}
let entry = db.lock().unwrap()["entries"].as_array().cloned().unwrap_or_default()
.into_iter().find(|e| e["id"].as_i64() == id)
.ok_or_else(|| format!("条目不存在 {id:?}"))?;
let mut payload = crate::full::flatten(&entry);
payload["_role"] = json!(actor.role);
let checked = kernel.dispatch("entry.beforePublish", payload).await?;
let out = {
let mut guard = db.lock().unwrap();
let stored = guard["entries"].as_array_mut().unwrap()
.iter_mut().find(|e| e["id"].as_i64() == id).unwrap();
if let Some(obj) = checked.as_object() {
for (k, v) in obj {
if !["id","type","status","slug","rev","_role"].contains(&k.as_str()) {
stored["draftData"][k] = v.clone();
}
}
}
stored["status"] = json!("published");
stored["publishedData"] = stored["draftData"].clone();
stored["publishedAt"] = json!(crate::full::now());
stored["version"] = json!(stored["version"].as_i64().unwrap_or(1) + 1);
crate::full::flatten(stored)
};
save();
let _ = kernel.dispatch("entry.afterPublish", out.clone()).await;
Ok(out)
})
}));
let db = db1.clone();
ctx.register_tool("content.search", "read", "content:read", "语义检索已发布内容（RAG）",
Arc::new(move |params, _actor| {
let db = db.clone();
Box::pin(async move {
let query = params["query"].as_str().unwrap_or("");
let top_k = params["topK"].as_u64().unwrap_or(5).min(20) as usize;
let guard = db.lock().unwrap();
let model = guard["ragIndex"]["model"].as_str().unwrap_or("local-hash");
if model != "local-hash" {
// 索引由外部 embedding 模型构建时，工具侧无向量化能力则提示走后台检索
return Ok(json!({"hits": [], "note": "索引使用外部 embedding 模型，请通过后台知识检索查询，或重建为本地索引"}));
}
let hits = crate::full::rag_search(&guard, &crate::full::local_embed(query), top_k);
Ok(json!({"hits": hits}))
})
}));
let db = db1.clone();
ctx.register_tool("product.list", "read", "content:read", "产品列表",
Arc::new(move |_params, _actor| {
let db = db.clone();
Box::pin(async move {
let items: Vec<Json> = db.lock().unwrap()["entries"].as_array().cloned().unwrap_or_default()
.into_iter().filter(|e| e["postType"] == "product")
.map(|e| json!({
"name": e["draftData"]["title"], "sku": e["draftData"]["sku"],
"stock": e["draftData"]["stock"],
"status": if e["status"] == "published" { "已上架"} else { "草稿"},
})).collect();
Ok(json!({"items": items}))
})
}));
let db = db1.clone();
ctx.register_tool("product.summary", "read", "content:read", "产品汇总",
Arc::new(move |_params, _actor| {
let db = db.clone();
Box::pin(async move {
let ps: Vec<Json> = db.lock().unwrap()["entries"].as_array().cloned().unwrap_or_default()
.into_iter().filter(|e| e["postType"] == "product").collect();
Ok(json!({
"total": ps.len(),
"lowStock": ps.iter().filter(|p| p["draftData"]["stock"].as_i64().unwrap_or(0) < 20).count(),
"published": ps.iter().filter(|p| p["status"] == "published").count(),
}))
})
}));
let (db, save) = (db1.clone(), save1.clone());
ctx.register_tool("settings.save", "write", "settings:write", "保存设置",
Arc::new(move |params, _actor| {
let (db, save) = (db.clone(), save.clone());
Box::pin(async move {
if let Some(obj) = params.as_object() {
let mut guard = db.lock().unwrap();
for (k, v) in obj {
guard["settings"][k] = v.clone();
}
}
save();
Ok(json!({"ok": true}))
})
}));
Ok(())
}),
);

// ---- 第一方 bundle：AI（provider seam；MVP-1 模拟实现，接口对齐 Laravel AI SDK）----
let (db2, save2, kernel2) = (db.clone(), save.clone(), kernel.clone());
kernel.register_plugin(
manifest("core.ai", &["ctx.ai"], &["ctx.content", "ctx.tools"], &["ai:generate"]),
"native",
Arc::new(move |ctx: &mut PluginCtx| {
ctx.provide("ctx.ai");
let (db_ai, save_ai) = (db2.clone(), save2.clone());
ctx.register_tool("ai.generate", "write", "ai:generate", "AI 文本生成（已配置服务商走真实调用）",
Arc::new(move |params, _actor| {
let (db, save) = (db_ai.clone(), save_ai.clone());
Box::pin(async move {
let prompt = params["prompt"].as_str()
.or_else(|| params["task"].as_str()).unwrap_or("").to_string();
let system = params["system"].as_str().unwrap_or("你是 CMS 内容助手，回答简洁准确。").to_string();
let provider = {
let guard = db.lock().unwrap();
crate::ai::active_provider(&guard, params["providerId"].as_str())
};
match provider {
Some(provider) => {
let messages = json!([
{"role": "system", "content": system},
{"role": "user", "content": prompt}]);
let result = crate::ai::chat(&provider, &messages).await?;
{
let mut guard = db.lock().unwrap();
crate::ai::record_usage(&mut guard, &result, "ai.generate");
}
save();
Ok(json!({"text": result.text, "provider": result.provider_name,
"model": result.model,
"usage": {"promptTokens": result.prompt_tokens,
"completionTokens": result.completion_tokens}}))
}
None => Ok(json!({
"text": format!("（未配置 AI 服务商，模拟）已处理：{}", prompt.chars().take(80).collect::<String>()),
"provider": null, "mock": true})),
}
})
}));
let (db, save, kernel) = (db2.clone(), save2.clone(), kernel2.clone());
ctx.register_tool("ai.generate_page", "write", "ai:generate", "聊天生成 Schema 页面",
Arc::new(move |params, _actor| {
let (db, save, kernel) = (db.clone(), save.clone(), kernel.clone());
Box::pin(async move {
let prompt = params["prompt"].as_str().unwrap_or("").to_string();
let tools = tool_infos(&kernel);
let tool_names: Vec<String> = tools.keys().cloned().collect();
let provider = {
let guard = db.lock().unwrap();
crate::ai::active_provider(&guard, params["providerId"].as_str())
};
let mut source = "mock";
let mut schema = schema_ui::generate_schema(&prompt);
if let Some(provider) = provider {
let system = format!(
"你是 CMS 后台页面生成器。只输出 JSON，不要解释。Schema 结构：\
{{\"schemaVersion\":1,\"id\":\"ai-page\",\"title\":\"标题\",\"slot\":\"admin.page\",\
\"data\":{{\"summary\":{{\"query\":\"工具名\",\"params\":{{}}}}}},\
\"layout\":{{\"type\":\"stack\",\"children\":[...]}}}}。\
可用组件：stack/grid/card/text/divider/alert/stat-row/progress/list/table/chart/button。\
绑定用 $data.<data键>.<字段>。可用工具：{}。\
table 组件：{{\"type\":\"table\",\"source\":\"$data.x.items\",\"columns\":[{{\"field\":\"name\",\"label\":\"名称\"}}]}}。\
stat-row：{{\"type\":\"stat-row\",\"items\":[{{\"label\":\"总数\",\"value\":\"$data.x.total\"}}]}}。\
text：{{\"type\":\"text\",\"value\":\"文字\"}}，alert：{{\"type\":\"alert\",\"value\":\"提示\"}}。",
tool_names.join(", "));
let messages = json!([
{"role": "system", "content": system},
{"role": "user", "content": prompt}]);
match crate::ai::chat(&provider, &messages).await {
Ok(result) => {
{
let mut guard = db.lock().unwrap();
crate::ai::record_usage(&mut guard, &result, "ai.generate_page");
}
let cleaned = result.text.trim()
.trim_start_matches("```json").trim_start_matches("```")
.trim_end_matches("```").trim().to_string();
if let Ok(parsed) = serde_json::from_str::<Json>(&cleaned) {
if schema_ui::validate(&parsed, &tools).is_ok() {
schema = parsed;
source = "llm";
}
}
}
Err(e) => {
eprintln!("[cms] AI 生成页面失败，回退模拟: {e}");
}
}
}
let nodes = schema_ui::validate(&schema, &tools)
.map_err(|issues| format!("生成页面未通过校验: {issues:?}"))?;
db.lock().unwrap()["generatedPages"].as_array_mut().unwrap()
.push(json!({"schema": schema.clone(), "source": source}));
save();
Ok(json!({"schema": schema, "source": source,
"validation": {"ok": true, "nodes": nodes}}))
})
}));
Ok(())
}),
);

// ---- 工具注册表 seam（注册顺序故意错开，验证 pending→active）----
kernel.register_plugin(
manifest("core.tools", &["ctx.tools"], &[], &[]),
"native",
Arc::new(|ctx: &mut PluginCtx| {
ctx.provide("ctx.tools");
Ok(())
}),
);
}

fn gateway(&self) -> Gateway {
let kernel = self.kernel.clone();
let db = self.db.clone();
let storage = self.storage.clone();
Arc::new(move |manifest: Manifest, method: String, params: Json, role: String| {
let (kernel, db, storage) = (kernel.clone(), db.clone(), storage.clone());
Box::pin(async move {
let actor = Actor {
label: format!("plugin:{}", manifest.id),
role: role.clone(),
user_caps: cms_kernel::role_caps(&role).iter().map(|s| s.to_string()).collect(),
plugin_caps: Some(manifest.permissions.clone()),
};
match method.as_str() {
"kv.get" => Ok(db.lock().unwrap()["kv"][&manifest.id][params["key"].as_str().unwrap_or("")].clone()),
"kv.set" => {
{
let mut guard = db.lock().unwrap();
if guard["kv"][&manifest.id].is_null() {
guard["kv"][&manifest.id] = json!({});
}
guard["kv"][&manifest.id][params["key"].as_str().unwrap_or("")] =
params["value"].clone();
}
{
let snapshot = db.lock().unwrap().clone();
storage.save(&snapshot);
}
Ok(json!({"ok": true}))
}
"log" => {
kernel.audit(&format!("plugin:{}", manifest.id), "log",
params["msg"].as_str().unwrap_or(""), true);
Ok(json!({"ok": true}))
}
"tools.call" => {
kernel.call_tool(
params["name"].as_str().unwrap_or(""),
params["params"].clone(),
&actor,
).await
}
_ => kernel.call_tool(&method, params, &actor).await,
}
})
})
}

fn load_sandbox_plugins(&self) {
let plugins_dir = workspace_root().join("plugins");
let Ok(entries) = std::fs::read_dir(&plugins_dir) else { return };
let mut dirs: Vec<PathBuf> = entries
.filter_map(|e| e.ok().map(|e| e.path()))
.filter(|p| p.join("plugin.json").exists())
.collect();
dirs.sort();
for dir in dirs {
let Ok(manifest_src) = std::fs::read_to_string(dir.join("plugin.json")) else { continue };
let manifest = match serde_json::from_str::<Manifest>(&manifest_src) {
Ok(m) => m,
Err(e) => { eprintln!("[cms] 插件 manifest 解析失败 {}: {e}", dir.display()); continue; }
};
let entry = manifest.entry.clone().unwrap_or_else(|| "index.js".to_string());
let Ok(code) = std::fs::read_to_string(dir.join(entry)) else { continue };
self.register_sandbox_plugin(manifest, code, "sandbox");
}
}

/// 启动时恢复已安装的 AI 生成插件（存在数据库里）
fn restore_generated_plugins(&self) {
let installed: Vec<Json> = {
let db = self.db.lock().unwrap();
db["generatedPlugins"].as_array().cloned().unwrap_or_default()
.into_iter().filter(|p| p["status"] == "installed").collect()
};
for p in installed {
if let Ok(manifest) = serde_json::from_value::<Manifest>(p["manifest"].clone()) {
let code = p["code"].as_str().unwrap_or("").to_string();
self.register_sandbox_plugin(manifest, code, "ai-generated");
}
}
}

/// 注册一个沙箱插件（目录插件 / AI 生成插件共用同一条路）
pub fn register_sandbox_plugin(&self, manifest: Manifest, code: String, trust: &str) {
let sandbox = SandboxPlugin::new(
manifest.clone(),
code,
plugin_host_bin(),
self.gateway(),
);
let kernel = self.kernel.clone();
let lifecycle_manifest = manifest.clone();
self.kernel.register_plugin(
manifest.clone(),
trust,
Arc::new(move |ctx: &mut PluginCtx| {
for t in &manifest.contributes.tools {
let sandbox = sandbox.clone();
let name = t.name.clone();
ctx.register_tool(&t.name, &t.risk, &t.cap, &t.description,
Arc::new(move |params, actor| {
let (sandbox, name) = (sandbox.clone(), name.clone());
Box::pin(async move {
sandbox.invoke("tool", &name, params, &actor.role).await
})
}));
}
for h in &manifest.contributes.hooks {
let sandbox = sandbox.clone();
let (event, name) = (h.event.clone(), h.name.clone());
let mode = kernel.event_mode(&event).unwrap_or_else(|| "emit".to_string());
ctx.on(&event, Arc::new(move |payload, next| {
let (sandbox, name, mode) = (sandbox.clone(), name.clone(), mode.clone());
Box::pin(async move {
let role = payload["_role"].as_str().unwrap_or("editor").to_string();
let out = sandbox.invoke("hook", &name, payload.clone(), &role).await?;
if mode == "waterfall" {
next(if out.is_null() { payload } else { out }).await
} else {
Ok(out)
}
})
}));
}
for page in &manifest.contributes.pages {
let mut tools = tool_infos(&kernel);
for t in &manifest.contributes.tools {
tools.insert(t.name.clone(), schema_ui::ToolInfo { risk: t.risk.clone() });
}
match schema_ui::validate(page, &tools) {
Ok(_) => ctx.register_page(page.clone()),
Err(issues) => kernel.audit(
"kernel", "page.reject",
&format!("{}/{} {issues:?}", manifest.id, page["id"].as_str().unwrap_or("")),
false,
),
}
}
// 菜单：page 必须指向本插件已贡献且校验通过的页面
let valid_pages: std::collections::HashSet<String> = manifest.contributes.pages.iter()
.filter(|pg| schema_ui::validate(pg, &{
let mut tools = tool_infos(&kernel);
for t in &manifest.contributes.tools {
tools.insert(t.name.clone(), schema_ui::ToolInfo { risk: t.risk.clone() });
}
tools
}).is_ok())
.filter_map(|pg| pg["id"].as_str().map(|s| s.to_string())).collect();
for menu in &manifest.contributes.menus {
if valid_pages.contains(&menu.page) {
ctx.register_menu(menu.clone());
} else {
kernel.audit("kernel", "menu.reject",
&format!("{}/{} 页面 {} 不存在或未通过校验", manifest.id, menu.id, menu.page), false);
}
}
// 路由：tool 必须是本插件自己的工具（不能借路由调用别人/核心工具）
for route in &manifest.contributes.routes {
if manifest.contributes.tools.iter().any(|t| t.name == route.tool) {
ctx.register_route(route.clone());
} else {
kernel.audit("kernel", "route.reject",
&format!("{}/{} 工具 {} 不是本插件工具", manifest.id, route.path, route.tool), false);
}
}
if let Some(schema) = &manifest.contributes.settings {
ctx.register_settings(schema.clone());
}
for block in &manifest.contributes.blocks {
ctx.register_block(block.clone());
}
for ft in &manifest.contributes.field_types {
ctx.register_field_type(ft.clone());
}
for cron in &manifest.contributes.cron {
ctx.register_cron(cron.clone());
}
for widget in &manifest.contributes.widgets {
if valid_pages.contains(&widget.page) {
ctx.register_widget(widget.clone());
} else {
kernel.audit("kernel", "widget.reject",
&format!("{}/{} 页面 {} 不存在或未通过校验", manifest.id, widget.id, widget.page), false);
}
}
let sandbox = sandbox.clone();
ctx.effect("sandbox-process", move || sandbox.kill_blocking());
Ok(())
}),
);
self.run_lifecycle_hooks(&lifecycle_manifest);
}

/// 生命周期：首次注册跑 install，版本变化跑 upgrade（迁移），
/// 结果记 settings.pluginVersions；钩子能力 = 插件获批权限。
fn run_lifecycle_hooks(&self, manifest: &Manifest) {
let (previous, hook, kind) = {
let db = self.db.lock().unwrap();
let previous = db["settings"]["pluginVersions"][&manifest.id]["version"]
    .as_str().unwrap_or("").to_string();
if previous.is_empty() {
    (previous, manifest.lifecycle.install.clone(), "install")
} else if previous != manifest.version {
    (previous, manifest.lifecycle.upgrade.clone(), "upgrade")
} else {
    return;
}
};
let kernel = self.kernel.clone();
let db = self.db.clone();
let storage = self.storage.clone();
let manifest = manifest.clone();
std::thread::spawn(move || {
let result = if hook.is_empty() {
    "no-hook".to_string()
} else {
    let actor = cms_kernel::Actor {
        label: format!("lifecycle:{}:{}", manifest.id, kind),
        role: "system".into(),
        user_caps: manifest.permissions.clone(),
        plugin_caps: Some(manifest.permissions.clone()),
    };
    match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(rt) => rt.block_on(kernel.call_tool(&hook, json!({
            "fromVersion": previous, "toVersion": manifest.version,
        }), &actor)).map(|_| "ok".to_string()).unwrap_or_else(|e| e),
        Err(e) => e.to_string(),
    }
};
{
    let mut guard = db.lock().unwrap();
    guard["settings"]["pluginVersions"][&manifest.id] = json!({
        "version": manifest.version, "lastHook": kind, "lastResult": result,
    });
    let snapshot = guard.clone();
    drop(guard);
    storage.save(&snapshot);
}
});
}

/// 沙箱试运行：起进程、调第一个 read 工具，验证不崩/不超时
pub async fn trial_plugin(&self, manifest: &Manifest, code: &str) -> Json {
let sandbox = SandboxPlugin::new(
manifest.clone(),
code.to_string(),
plugin_host_bin(),
self.gateway(),
);
let tool = manifest.contributes.tools.iter()
.find(|t| t.risk == "read")
.or_else(|| manifest.contributes.tools.first());
let result = match tool {
Some(t) => {
match sandbox.invoke("tool", &t.name, json!({}), "admin").await {
Ok(v) => json!({"ok": true, "tool": t.name,
"sample": v.to_string().chars().take(300).collect::<String>()}),
Err(e) => json!({"ok": false, "tool": t.name, "error": e}),
}
}
None => json!({"ok": false, "error": "没有可试运行的工具"}),
};
sandbox.kill().await;
result
}

/* ---- MCP Server（JSON-RPC）---- */
pub async fn handle_mcp(&self, body: &Json, token: &str) -> Json {
let caps: Option<Vec<String>> = match token {
"demo-read" => Some(cms_kernel::role_caps("viewer").iter().map(|s| s.to_string()).collect()),
"demo-write" => Some(cms_kernel::role_caps("editor").iter().map(|s| s.to_string()).collect()),
"demo-admin" => Some(cms_kernel::role_caps("admin").iter().map(|s| s.to_string()).collect()),
_ => {
let auth = crate::full::authenticate(self, token);
if auth.api_key.is_some() || auth.user.is_some() {
let mut caps = auth.caps.clone();
// entry:* 能力映射到旧 content:* 工具能力
if caps.iter().any(|c| c == "entry:read" || c == "*") { caps.push("content:read".into()); }
if caps.iter().any(|c| c == "entry:create" || c == "*") { caps.push("content:write".into()); }
if caps.iter().any(|c| c == "entry:publish" || c == "*") { caps.push("content:publish".into()); }
if caps.iter().any(|c| c == "*") {
caps.extend(cms_kernel::role_caps("owner").iter().map(|s| s.to_string()));
}
Some(caps)
} else { None }
}
};
let id = body["id"].clone();
let reply = |result: Json| json!({"jsonrpc": "2.0", "id": id, "result": result});
let fail = |code: i64, message: &str| {
json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
};
let Some(caps) = caps else {
return fail(-32001, "未授权：需要有效的 MCP token（demo-read / demo-write / demo-admin）");
};
let actor = Actor {
label: "mcp-client".to_string(),
role: "editor".to_string(),
user_caps: caps.clone(),
plugin_caps: None,
};
match body["method"].as_str().unwrap_or("") {
"server/discover" => reply(json!({
"protocolVersions": ["2026-07-28", "2025-11-25"],
"serverInfo": {"name": "lumen-cms", "version": "0.1.0"},
"capabilities": {"tools": {}, "resources": {}, "prompts": {}}
})),
"tools/list" => {
let comp = self.kernel.dump_composition();
let tools: Vec<Json> = comp["tools"].as_array().cloned().unwrap_or_default()
.into_iter()
.filter(|t| caps.contains(&t["cap"].as_str().unwrap_or("").to_string()))
.map(|t| json!({
"name": t["name"],
"description": "",
"inputSchema": {"type": "object", "properties": {}},
"_meta": {"risk": t["risk"], "owner": t["owner"]}
}))
.collect();
reply(json!({"tools": tools}))
}
"tools/call" => {
let raw_name = body["params"]["name"].as_str().unwrap_or("");
let name = match raw_name {
"cms_query_entries" => "content.list",
"cms_get_entry" => "content.get",
"cms_create_entry" => "content.create",
"cms_update_entry" => "content.update",
"cms_transition_entry" => "content.publish",
other => other,
};
match self.kernel.call_tool(name, body["params"]["arguments"].clone(), &actor).await {
Ok(value) => reply(json!({
"content": [{"type": "text", "text": value.to_string()}],
"structuredContent": value
})),
Err(e) => fail(-32003, &e),
}
}
"resources/list" => reply(json!({"resources": [
{"uri": "cms://content-types", "name": "内容类型"},
{"uri": "cms://composition", "name": "插件组装树"}
]})),
"resources/read" => {
let uri = body["params"]["uri"].as_str().unwrap_or("");
let data = match uri {
"cms://composition" => Some(self.kernel.dump_composition()),
"cms://content-types" => Some(self.db.lock().unwrap()["postTypes"].clone()),
_ => None,
};
match data {
Some(d) => reply(json!({"contents": [{
"uri": uri, "mimeType": "application/json", "text": d.to_string()
}]})),
None => fail(-32002, "资源不存在"),
}
}
"prompts/list" => reply(json!({"prompts": [
{"name": "draft-article", "description": "起草文章"},
{"name": "seo-review", "description": "SEO 审查"}
]})),
"prompts/get" => reply(json!({"messages": [{
"role": "user",
"content": {"type": "text",
"text": format!("请使用 CMS 工具完成：{}", body["params"]["name"].as_str().unwrap_or(""))}
}]})),
other => fail(-32601, &format!("未知方法 {other}")),
}
}
}

fn manifest(id: &str, provides: &[&str], requires: &[&str], permissions: &[&str]) -> Manifest {
Manifest {
id: id.to_string(),
version: "0.1.0".to_string(),
provides: provides.iter().map(|s| s.to_string()).collect(),
requires: requires.iter().map(|s| s.to_string()).collect(),
permissions: permissions.iter().map(|s| s.to_string()).collect(),
..Default::default()
}
}

pub fn tool_infos(kernel: &Kernel) -> HashMap<String, schema_ui::ToolInfo> {
let comp = kernel.dump_composition();
comp["tools"]
.as_array()
.cloned()
.unwrap_or_default()
.into_iter()
.map(|t| {
(
t["name"].as_str().unwrap_or("").to_string(),
schema_ui::ToolInfo {
risk: t["risk"].as_str().unwrap_or("read").to_string(),
},
)
})
.collect()
}

/* ---- MCP Client：接外部 MCP 服务器，工具进注册表 ---- */

pub fn mcp_url_allowed(url: &str) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("MCP 服务器 URL 必须以 http(s):// 开头".into());
    }
    if std::env::var("CMS_ALLOW_PRIVATE_MCP").is_ok() {
        return Ok(());
    }
    let host = url.split("://").nth(1).unwrap_or("")
        .split('/').next().unwrap_or("")
        .rsplit('@').next().unwrap_or("")
        .split(':').next().unwrap_or("");
    let private = host == "localhost"
        || host.starts_with("127.") || host.starts_with("10.")
        || host.starts_with("192.168.") || host.starts_with("169.254.")
        || host == "::1"
        || (host.starts_with("172.")
            && host.split('.').nth(1).and_then(|n| n.parse::<u32>().ok())
                .map(|n| (16..=31).contains(&n)).unwrap_or(false));
    if private {
        return Err("拒绝连接内网地址的 MCP 服务器（本地开发可设 CMS_ALLOW_PRIVATE_MCP=1）".into());
    }
    Ok(())
}

pub async fn mcp_rpc(url: &str, token: &str, method: &str, params: Json)
    -> Result<Json, String>
{
    mcp_url_allowed(url)?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build().map_err(|e| e.to_string())?;
    let mut req = client.post(url)
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .json(&json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}));
    if !token.is_empty() {
        req = req.bearer_auth(token);
    }
    let resp = req.send().await.map_err(|e| format!("MCP 连接失败：{e}"))?;
    let text = resp.text().await.map_err(|e| e.to_string())?;
    // 兼容纯 JSON 与 SSE 两种响应
    let payload: Json = serde_json::from_str(&text).unwrap_or_else(|_| {
        for line in text.lines() {
            if let Some(data) = line.strip_prefix("data:") {
                if let Ok(v) = serde_json::from_str(data.trim()) {
                    return v;
                }
            }
        }
        json!({})
    });
    if let Some(err) = payload.get("error") {
        return Err(format!("MCP 错误：{err}"));
    }
    Ok(payload["result"].clone())
}

pub async fn mcp_discover(url: &str, token: &str) -> Result<Vec<Json>, String> {
    let _ = mcp_rpc(url, token, "initialize", json!({
        "protocolVersion": "2025-03-26",
        "capabilities": {},
        "clientInfo": {"name": "lumen-cms", "version": "0.2.0"},
    })).await?;
    let result = mcp_rpc(url, token, "tools/list", json!({})).await?;
    Ok(result["tools"].as_array().cloned().unwrap_or_default())
}

impl Cms {
    /// 把外部 MCP 服务器的工具注册进工具表（以插件形态，禁用即移除）
    pub fn register_mcp_server(&self, server: &Json, tools: Vec<Json>) {
        let slug = server["slug"].as_str().unwrap_or("ext").to_string();
        let plugin_id = format!("mcp.{slug}");
        self.kernel.remove_plugin(&plugin_id);
        let manifest = Manifest {
            id: plugin_id,
            name: server["name"].as_str().unwrap_or("外部 MCP").to_string(),
            description: format!("外部 MCP 服务器：{}",
                server["url"].as_str().unwrap_or("")),
            version: "1.0.0".into(),
            ..Default::default()
        };
        let url = server["url"].as_str().unwrap_or("").to_string();
        let token = server["token"].as_str().unwrap_or("").to_string();
        let tools = Arc::new(tools);
        self.kernel.register_plugin(manifest, "external-mcp",
            Arc::new(move |ctx: &mut PluginCtx| {
                for tool in tools.iter() {
                    let raw_name = tool["name"].as_str().unwrap_or("").to_string();
                    if raw_name.is_empty() { continue; }
                    let desc = tool["description"].as_str().unwrap_or("").to_string();
                    let (url, token, slug) = (url.clone(), token.clone(), slug.clone());
                    ctx.register_tool(
                        &format!("ext.{slug}.{raw_name}"),
                        "write", "ai:generate",
                        &format!("[外部 MCP] {desc}"),
                        Arc::new(move |params, _actor| {
                            let (url, token, raw_name) =
                                (url.clone(), token.clone(), raw_name.clone());
                            Box::pin(async move {
                                let result = mcp_rpc(&url, &token, "tools/call",
                                    json!({"name": raw_name, "arguments": params})).await
                                    .map_err(|e| e)?;
                                Ok(result)
                            })
                        }));
                }
                Ok(())
            }));
    }

    pub fn sync_plugin_blocks(&self) {
        let blocks = self.kernel.blocks();
        let mut db = self.db.lock().unwrap();
        if db["settings"].is_null() { db["settings"] = json!({}); }
        db["settings"]["pluginBlocks"] = json!(blocks);
    }

    fn restore_mcp_servers(&self) {
        let servers: Vec<Json> = {
            let db = self.db.lock().unwrap();
            db["mcpServers"].as_array().cloned().unwrap_or_default()
                .into_iter().filter(|s| s["enabled"].as_bool().unwrap_or(true))
                .collect()
        };
        if servers.is_empty() { return; }
        let cms = self.kernel.clone();
        let db = self.db.clone();
        // 启动时异步重连，不阻塞服务
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all().build().unwrap();
            for server in servers {
                let url = server["url"].as_str().unwrap_or("").to_string();
                let token = server["token"].as_str().unwrap_or("").to_string();
                match rt.block_on(mcp_discover(&url, &token)) {
                    Ok(tools) => {
                        // 复用 register 逻辑需要 Cms 引用，这里直接操作 kernel
                        let slug = server["slug"].as_str().unwrap_or("ext").to_string();
                        let manifest = Manifest {
                            id: format!("mcp.{slug}"),
                            name: server["name"].as_str().unwrap_or("外部 MCP").to_string(),
                            version: "1.0.0".into(),
                            ..Default::default()
                        };
                        cms.remove_plugin(&manifest.id);
                        let tool_count = tools.len();
                        let (url2, token2) = (url.clone(), token.clone());
                        let tools = Arc::new(tools);
                        cms.register_plugin(manifest, "external-mcp",
                            Arc::new(move |ctx: &mut PluginCtx| {
                                for tool in tools.iter() {
                                    let raw_name = tool["name"].as_str()
                                        .unwrap_or("").to_string();
                                    if raw_name.is_empty() { continue; }
                                    let desc = tool["description"].as_str()
                                        .unwrap_or("").to_string();
                                    let (url, token, slug) = (url2.clone(),
                                        token2.clone(), slug.clone());
                                    ctx.register_tool(
                                        &format!("ext.{slug}.{raw_name}"),
                                        "write", "ai:generate",
                                        &format!("[外部 MCP] {desc}"),
                                        Arc::new(move |params, _actor| {
                                            let (url, token, raw_name) = (url.clone(),
                                                token.clone(), raw_name.clone());
                                            Box::pin(async move {
                                                mcp_rpc(&url, &token, "tools/call",
                                                    json!({"name": raw_name,
                                                           "arguments": params})).await
                                            })
                                        }));
                                }
                                Ok(())
                            }));
                        let mut guard = db.lock().unwrap();
                        if let Some(s) = guard["mcpServers"].as_array_mut()
                            .and_then(|a| a.iter_mut()
                                .find(|x| x["slug"] == server["slug"]))
                        {
                            s["status"] = json!("connected");
                            s["toolCount"] = json!(tool_count);
                        }
                    }
                    Err(e) => {
                        eprintln!("[cms] MCP 服务器重连失败 {}：{e}",
                            server["name"].as_str().unwrap_or(""));
                        let mut guard = db.lock().unwrap();
                        if let Some(s) = guard["mcpServers"].as_array_mut()
                            .and_then(|a| a.iter_mut()
                                .find(|x| x["slug"] == server["slug"]))
                        {
                            s["status"] = json!("error");
                            s["error"] = json!(e);
                        }
                    }
                }
            }
        });
    }
}
