//! AI 插件生成流水线：生成（LLM/模拟）→ 静态检查 → 沙箱试运行 →
//! 权限审批 → 热安装。AI 是作者，不是特权通道：生成插件与第三方插件
//! 走同一套 manifest/能力/沙箱规则（架构 §13/§14）。

use serde_json::{json, Value as Json};

/// 生成插件可申请的能力白名单（审批时逐项展示）
pub const KNOWN_CAPS: &[(&str, &str)] = &[
    ("content:read", "读取内容条目"),
    ("content:write", "创建/更新内容条目"),
    ("content:publish", "发布内容（高风险）"),
    ("ai:generate", "调用 AI 生成（计入用量）"),
    ("inquiry:read", "读取询盘"),
    ("inquiry:write", "更新询盘"),
    ("settings:write", "修改站点设置（高风险）"),
];

const FORBIDDEN_CODE: &[&str] = &[
    "require(", "process.", "eval(", "Function(", "fetch(", "XMLHttpRequest",
    "WebSocket", "__host_cap", "globalThis", "import(", "child_process",
    "fs.", "net.", "Deno.", "Bun.",
];

pub fn cap_description(cap: &str) -> &'static str {
    KNOWN_CAPS.iter().find(|(c, _)| *c == cap).map(|(_, d)| *d).unwrap_or("未知能力")
}

/// 校验插件包：manifest 结构 + 能力白名单 + 代码静态检查 + 页面 Schema。
/// 返回 issues 列表（空 = 通过）。
pub fn validate_package(
    manifest: &Json,
    code: &str,
    tool_infos: &std::collections::HashMap<String, cms_kernel::schema_ui::ToolInfo>,
) -> Vec<String> {
    let mut issues = Vec::new();
    let id = manifest["id"].as_str().unwrap_or("");
    if id.is_empty()
        || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
        || !id.contains('.')
    {
        issues.push(format!("插件 id 不合法（需小写字母/数字/./- 且含命名空间）: {id}"));
    }
    if manifest["name"].as_str().unwrap_or("").is_empty() {
        issues.push("manifest 缺少 name".into());
    }
    let perms: Vec<String> = manifest["permissions"]
        .as_array().cloned().unwrap_or_default()
        .iter().filter_map(|p| p.as_str().map(|s| s.to_string())).collect();
    for p in &perms {
        if !KNOWN_CAPS.iter().any(|(c, _)| c == p) {
            issues.push(format!("申请了未知能力: {p}"));
        }
    }
    let tools = manifest["contributes"]["tools"].as_array().cloned().unwrap_or_default();
    if tools.is_empty() {
        issues.push("插件至少要贡献一个工具".into());
    }
    for t in &tools {
        let name = t["name"].as_str().unwrap_or("");
        if name.is_empty() || !name.contains('.') {
            issues.push(format!("工具名不合法: {name}"));
        }
        let cap = t["cap"].as_str().unwrap_or("");
        if !perms.iter().any(|p| p == cap) {
            issues.push(format!("工具 {name} 的能力 {cap} 未在 permissions 中声明"));
        }
        if !code.contains(name) {
            issues.push(format!("代码中未实现工具 {name}"));
        }
    }
    for h in manifest["contributes"]["hooks"].as_array().cloned().unwrap_or_default() {
        let name = h["name"].as_str().unwrap_or("");
        if !code.contains(name) {
            issues.push(format!("代码中未实现钩子 {name}"));
        }
    }
    if code.len() > 64 * 1024 {
        issues.push("代码超过 64KB 上限".into());
    }
    if !code.contains("module.exports") {
        issues.push("代码必须 module.exports = { tools: {...}, hooks: {...} }".into());
    }
    for bad in FORBIDDEN_CODE {
        if code.contains(bad) {
            issues.push(format!("代码包含禁用 API: {bad}"));
        }
    }
    // 页面 Schema 校验（含插件自有工具）
    let mut infos = tool_infos.clone();
    for t in &tools {
        if let Some(name) = t["name"].as_str() {
            infos.insert(name.to_string(), cms_kernel::schema_ui::ToolInfo {
                risk: t["risk"].as_str().unwrap_or("read").to_string(),
            });
        }
    }
    let pages = manifest["contributes"]["pages"].as_array().cloned().unwrap_or_default();
    for page in &pages {
        if let Err(errs) = cms_kernel::schema_ui::validate(page, &infos) {
            for e in errs {
                issues.push(format!("页面 Schema: {e}"));
            }
        }
    }
    // 菜单必须指向本插件页面；路由必须指向本插件工具
    let page_ids: Vec<&str> = pages.iter().filter_map(|p| p["id"].as_str()).collect();
    for menu in manifest["contributes"]["menus"].as_array().cloned().unwrap_or_default() {
        match menu["page"].as_str() {
            Some(page) if page_ids.contains(&page) => {}
            _ => issues.push(format!("菜单 {} 指向不存在的页面", menu["id"].as_str().unwrap_or("?"))),
        }
        if menu["label"].as_str().unwrap_or("").is_empty() {
            issues.push("菜单缺少 label".to_string());
        }
    }
    let tool_names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    for route in manifest["contributes"]["routes"].as_array().cloned().unwrap_or_default() {
        match route["tool"].as_str() {
            Some(tool) if tool_names.contains(&tool) => {}
            _ => issues.push(format!("路由 {} 指向非本插件工具", route["path"].as_str().unwrap_or("?"))),
        }
        if !route["path"].as_str().unwrap_or("").starts_with('/') {
            issues.push("路由 path 必须以 / 开头".to_string());
        }
    }
    issues
}

pub fn llm_system_prompt(existing_tools: &[String]) -> String {
    format!(
        "你是 CMS 插件生成器。只输出 JSON，不要解释，不要 markdown 代码块。结构：\
{{\"manifest\":{{...}},\"code\":\"JS 代码字符串\"}}。\n\
manifest 字段：id（小写命名空间，如 ai.inventory-alert）、name、version:\"1.0.0\"、\
description、permissions（只能从 content:read/content:write/content:publish/ai:generate/inquiry:read/inquiry:write/settings:write 选，尽量少）、\
requires:[\"ctx.content\",\"ctx.tools\"]、contributes:{{tools:[{{name:\"plugin.xxx.yyy\",risk:\"read|write\",cap:\"对应能力\",description}}],\
hooks:[{{event:\"entry.beforePublish\",name:\"beforePublish\"}}]（可选）、pages:[Schema 页面]（可选）、\
menus:[{{id:\"home\",label:\"菜单名\",icon:\"puzzle|rss|gauge|inbox|chart\",section:\"内容\",order:60,page:\"page-id\"}}]（可选，后台一级菜单）、\
routes:[{{path:\"/feed.xml\",tool:\"plugin.xxx.yyy\",method:\"GET\",public:true}}]（可选，公开路由 /p/插件id/feed.xml，工具返回 {{contentType,body}} 原文输出）}}。\n\
code 运行在沙箱，只能用 ctx：ctx.content.list({{type}})/get({{id}})/create/update、\
ctx.kv.get(key)/set(key,value)（插件私有存储）、ctx.ai.generate({{prompt}})、\
ctx.tools.call(name,params)、ctx.log(msg)。禁止 require/process/fetch/eval/globalThis。\n\
code 形式：module.exports = {{ tools: {{ \"plugin.xxx.yyy\": async (params, ctx) => {{...}} }}, hooks: {{...}} }};\n\
页面 Schema：{{\"schemaVersion\":1,\"id\":\"page-id\",\"title\":\"标题\",\"slot\":\"admin.page\",\
\"data\":{{\"summary\":{{\"query\":\"plugin.xxx.yyy\",\"params\":{{}}}}}},\
\"layout\":{{\"type\":\"stack\",\"children\":[{{\"type\":\"stat-row\",\"items\":[{{\"label\":\"总数\",\"value\":\"$data.summary.total\"}}]}},\
{{\"type\":\"table\",\"source\":\"$data.summary.items\",\"columns\":[{{\"field\":\"name\",\"label\":\"名称\"}}]}}]}}}}。\n\
已有工具（可通过 ctx.tools.call 调用）：{}。",
        existing_tools.join(", ")
    )
}

/// 无 LLM 时的模拟生成：按关键词选模板，产出真实可运行的插件包。
pub fn mock_generate(prompt: &str) -> (Json, String) {
    if prompt.contains("库存") || prompt.contains("inventory") {
        let manifest = json!({
            "id": "ai.inventory-alert", "name": "库存预警", "version": "1.0.0",
            "description": "统计低库存产品并在后台展示预警（AI 生成）",
            "permissions": ["content:read"],
            "requires": ["ctx.content", "ctx.tools"],
            "contributes": {
                "tools": [{"name": "plugin.inventory.summary", "risk": "read",
                           "cap": "content:read", "description": "低库存汇总"}],
                "hooks": [],
                "pages": [{
                    "schemaVersion": 1, "id": "inventory-alert", "title": "库存预警",
                    "slot": "admin.page",
                    "data": {"summary": {"query": "plugin.inventory.summary", "params": {}}},
                    "layout": {"type": "stack", "gap": "md", "children": [
                        {"type": "stat-row", "items": [
                            {"label": "产品总数", "value": "$data.summary.total"},
                            {"label": "低库存（<50）", "value": "$data.summary.lowStock"},
                            {"label": "总库存", "value": "$data.summary.totalUnits"}]},
                        {"type": "card", "title": "低库存产品", "children": [
                            {"type": "table", "source": "$data.summary.items", "columns": [
                                {"field": "name", "label": "产品"},
                                {"field": "sku", "label": "SKU"},
                                {"field": "stock", "label": "库存"}]}]}
                    ]}
                }]
            }
        });
        let code = r#""use strict";
module.exports = {
  tools: {
    "plugin.inventory.summary": async (params, ctx) => {
      const { items } = await ctx.content.list({ type: "product" });
      const low = items.filter(p => (p.stock || 0) < 50);
      return {
        total: items.length,
        lowStock: low.length,
        totalUnits: items.reduce((s, p) => s + (p.stock || 0), 0),
        items: low.map(p => ({ name: p.title, sku: p.sku || "-", stock: p.stock || 0 })),
      };
    },
  },
};
"#.to_string();
        (manifest, code)
    } else if prompt.contains("字数") || prompt.contains("阅读") || prompt.contains("word") {
        let manifest = json!({
            "id": "ai.reading-stats", "name": "阅读统计", "version": "1.0.0",
            "description": "统计文章字数与预计阅读时长（AI 生成）",
            "permissions": ["content:read"],
            "requires": ["ctx.content", "ctx.tools"],
            "contributes": {
                "tools": [{"name": "plugin.reading.stats", "risk": "read",
                           "cap": "content:read", "description": "文章字数统计"}],
                "hooks": [],
                "pages": [{
                    "schemaVersion": 1, "id": "reading-stats", "title": "阅读统计",
                    "slot": "admin.page",
                    "data": {"stats": {"query": "plugin.reading.stats", "params": {}}},
                    "layout": {"type": "stack", "gap": "md", "children": [
                        {"type": "stat-row", "items": [
                            {"label": "文章数", "value": "$data.stats.total"},
                            {"label": "总字数", "value": "$data.stats.totalWords"},
                            {"label": "平均阅读分钟", "value": "$data.stats.avgMinutes"}]},
                        {"type": "card", "title": "文章明细", "children": [
                            {"type": "table", "source": "$data.stats.items", "columns": [
                                {"field": "title", "label": "标题"},
                                {"field": "words", "label": "字数"},
                                {"field": "minutes", "label": "阅读分钟"}]}]}
                    ]}
                }]
            }
        });
        let code = r#""use strict";
module.exports = {
  tools: {
    "plugin.reading.stats": async (params, ctx) => {
      const { items } = await ctx.content.list({ type: "article" });
      const rows = items.map(a => {
        const words = (a.body || "").length;
        return { title: a.title, words, minutes: Math.max(1, Math.round(words / 400)) };
      });
      const totalWords = rows.reduce((s, r) => s + r.words, 0);
      return { total: rows.length, totalWords,
        avgMinutes: rows.length ? Math.round(rows.reduce((s, r) => s + r.minutes, 0) / rows.length) : 0,
        items: rows };
    },
  },
};
"#.to_string();
        (manifest, code)
    } else {
        let manifest = json!({
            "id": "ai.content-insights", "name": "内容洞察", "version": "1.0.0",
            "description": "内容总量与状态分布洞察（AI 生成）",
            "permissions": ["content:read"],
            "requires": ["ctx.content", "ctx.tools"],
            "contributes": {
                "tools": [{"name": "plugin.insights.summary", "risk": "read",
                           "cap": "content:read", "description": "内容洞察汇总"}],
                "hooks": [],
                "pages": [{
                    "schemaVersion": 1, "id": "content-insights", "title": "内容洞察",
                    "slot": "admin.page",
                    "data": {"summary": {"query": "plugin.insights.summary", "params": {}}},
                    "layout": {"type": "stack", "gap": "md", "children": [
                        {"type": "stat-row", "items": [
                            {"label": "文章", "value": "$data.summary.articles"},
                            {"label": "产品", "value": "$data.summary.products"},
                            {"label": "已发布", "value": "$data.summary.published"}]},
                        {"type": "alert", "level": "info",
                         "value": "由 AI 生成的插件，运行在 Lumen 沙箱中。"}
                    ]}
                }]
            }
        });
        let code = r#""use strict";
module.exports = {
  tools: {
    "plugin.insights.summary": async (params, ctx) => {
      const a = await ctx.content.list({ type: "article" });
      const p = await ctx.content.list({ type: "product" });
      const all = a.items.concat(p.items);
      return { articles: a.items.length, products: p.items.length,
        published: all.filter(x => x.status === "published").length };
    },
  },
};
"#.to_string();
        (manifest, code)
    }
}
