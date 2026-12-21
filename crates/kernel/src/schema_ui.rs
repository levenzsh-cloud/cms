//! Schema UI DSL v1 校验器（Rust 版）+ 模拟 AI 页面生成。
//! Schema 永远不可信：组件白名单、禁用键、预算、工具引用、危险动作确认。

use serde_json::{json, Value as Json};
use std::collections::HashMap;

const COMPONENTS: &[&str] = &[
    "stack", "grid", "card", "tabs", "text", "stat-row", "alert", "progress",
    "table", "list", "chart", "form", "button", "divider", "image", "timeline",
];
const FORBIDDEN_KEYS: &[&str] = &[
    "__html", "innerHTML", "onClick", "onerror", "style", "className", "href",
    "script", "eval",
];

#[derive(Clone)]
pub struct ToolInfo {
    pub risk: String,
}

pub fn validate(schema: &Json, tools: &HashMap<String, ToolInfo>) -> Result<usize, Vec<String>> {
    let mut issues = Vec::new();
    if schema["schemaVersion"].as_u64() != Some(1) {
        issues.push("schemaVersion 必须为 1".to_string());
    }
    if schema.to_string().len() > 256 * 1024 {
        issues.push("schema 超过 256KB".to_string());
    }
    scan_forbidden(schema, &mut issues);
    // 数据查询只能是 read 工具
    if let Some(data) = schema["data"].as_object() {
        if data.len() > 20 {
            issues.push("数据查询超过 20 个".to_string());
        }
        for (name, q) in data {
            let query = q["query"].as_str().unwrap_or("");
            match tools.get(query) {
                None => issues.push(format!("data.{name} 引用未知工具 {query}")),
                Some(t) if t.risk != "read" => {
                    issues.push(format!("data.{name} 查询工具 {query} 不是 read"))
                }
                _ => {}
            }
        }
    }
    let mut nodes = 0usize;
    walk(&schema["layout"], 0, tools, &mut nodes, &mut issues);
    if nodes > 2000 {
        issues.push("节点数超过 2000".to_string());
    }
    if issues.is_empty() {
        Ok(nodes)
    } else {
        Err(issues)
    }
}

fn scan_forbidden(v: &Json, issues: &mut Vec<String>) {
    match v {
        Json::Object(map) => {
            for (k, val) in map {
                if FORBIDDEN_KEYS.contains(&k.as_str()) {
                    issues.push(format!("禁用键 {k}"));
                }
                scan_forbidden(val, issues);
            }
        }
        Json::Array(arr) => arr.iter().for_each(|x| scan_forbidden(x, issues)),
        Json::String(s) => {
            let lower = s.to_lowercase();
            if lower.starts_with("javascript:") || lower.starts_with("data:text/html") {
                issues.push("危险 URL".to_string());
            }
            if s.len() > 2000 {
                issues.push("文本超过 2000 字符".to_string());
            }
        }
        _ => {}
    }
}

fn check_action(action: &Json, confirm: bool, tools: &HashMap<String, ToolInfo>, issues: &mut Vec<String>) {
    let tool = action["tool"].as_str().unwrap_or("");
    match tools.get(tool) {
        None => issues.push(format!("动作引用未知工具 {tool}")),
        Some(t) if (t.risk == "publish" || t.risk == "destructive") && !confirm => {
            issues.push(format!("{tool} 是 {} 动作，必须带 confirm", t.risk))
        }
        _ => {}
    }
}

fn walk(
    node: &Json,
    depth: usize,
    tools: &HashMap<String, ToolInfo>,
    nodes: &mut usize,
    issues: &mut Vec<String>,
) {
    if depth > 12 {
        issues.push("深度超过 12".to_string());
        return;
    }
    let Some(obj) = node.as_object() else {
        issues.push("节点必须是对象".to_string());
        return;
    };
    *nodes += 1;
    let ty = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if !COMPONENTS.contains(&ty) {
        issues.push(format!("未知组件 {ty}"));
        return;
    }
    if ty == "button" {
        check_action(&node["action"], node.get("confirm").is_some(), tools, issues);
    }
    if ty == "form" {
        check_action(&node["action"], false, tools, issues);
    }
    if ty == "table" {
        if let Some(actions) = node["rowActions"].as_array() {
            for a in actions {
                check_action(&a["action"], a.get("confirm").is_some(), tools, issues);
            }
        }
    }
    if let Some(children) = node["children"].as_array() {
        for c in children {
            walk(c, depth + 1, tools, nodes, issues);
        }
    }
    if let Some(tabs) = node["tabs"].as_array() {
        for t in tabs {
            if let Some(children) = t["children"].as_array() {
                for c in children {
                    walk(c, depth + 1, tools, nodes, issues);
                }
            }
        }
    }
}

/// 模拟 AI 生成（MVP-2 换真实 provider，输出仍过同一校验器）
pub fn generate_schema(prompt: &str) -> Json {
    if prompt.contains("产品") || prompt.contains("库存") {
        json!({
            "schemaVersion": 1, "id": "ai-product-board", "title": "产品库存看板（AI 生成）",
            "slot": "admin.page",
            "data": {
                "summary": {"query": "product.summary", "params": {}},
                "products": {"query": "product.list", "params": {}}
            },
            "layout": {"type": "stack", "gap": "md", "children": [
                {"type": "stat-row", "items": [
                    {"label": "产品总数", "value": "$data.summary.total"},
                    {"label": "已上架", "value": "$data.summary.published"},
                    {"label": "低库存", "value": "$data.summary.lowStock"}
                ]},
                {"type": "card", "title": "产品列表", "children": [
                    {"type": "table", "source": "$data.products.items", "columns": [
                        {"field": "name", "label": "产品"},
                        {"field": "sku", "label": "SKU"},
                        {"field": "stock", "label": "库存"},
                        {"field": "status", "label": "状态", "component": "badge"}
                    ]}
                ]},
                {"type": "alert", "level": "warning", "value": "有产品库存不足，请及时补货。",
                 "visibleWhen": "$data.summary.lowStock > 0"}
            ]}
        })
    } else if prompt.contains("询盘") {
        json!({
            "schemaVersion": 1, "id": "ai-inquiry-board", "title": "询盘概览（AI 生成）",
            "slot": "admin.page",
            "data": {
                "stats": {"query": "inquiry.stats", "params": {}},
                "recent": {"query": "inquiry.list", "params": {}}
            },
            "layout": {"type": "stack", "gap": "md", "children": [
                {"type": "stat-row", "items": [
                    {"label": "本月询盘", "value": "$data.stats.total"},
                    {"label": "待跟进", "value": "$data.stats.pending"}
                ]},
                {"type": "card", "title": "最新询盘", "children": [
                    {"type": "list", "source": "$data.recent.items",
                     "titleField": "company", "metaField": "country", "badgeField": "status"}
                ]}
            ]}
        })
    } else {
        json!({
            "schemaVersion": 1, "id": "ai-seo-board", "title": "SEO 概览（AI 生成）",
            "slot": "admin.page",
            "data": {
                "summary": {"query": "plugin.seo.summary", "params": {}},
                "articles": {"query": "content.list", "params": {"type": "article"}}
            },
            "layout": {"type": "stack", "gap": "md", "children": [
                {"type": "stat-row", "items": [
                    {"label": "已审计", "value": "$data.summary.total"},
                    {"label": "平均分", "value": "$data.summary.avgScore", "format": "number:1"},
                    {"label": "未评分", "value": "$data.summary.unscored"}
                ]},
                {"type": "card", "title": "文章", "children": [
                    {"type": "table", "source": "$data.articles.items", "columns": [
                        {"field": "title", "label": "标题"},
                        {"field": "seoScore", "label": "SEO 分", "component": "score-badge"}
                    ]}
                ]}
            ]}
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools() -> HashMap<String, ToolInfo> {
        [
            ("content.list", "read"),
            ("content.publish", "publish"),
            ("product.summary", "read"),
            ("product.list", "read"),
        ]
        .iter()
        .map(|(n, r)| (n.to_string(), ToolInfo { risk: r.to_string() }))
        .collect()
    }

    #[test]
    fn malicious_schema_blocked() {
        let schema = json!({
            "schemaVersion": 1, "id": "x", "title": "x",
            "data": {"a": {"query": "content.publish", "params": {}}},
            "layout": {"type": "stack", "children": [
                {"type": "script"},
                {"type": "text", "value": "hi", "__html": "<b>x</b>"},
                {"type": "button", "label": "发布",
                 "action": {"tool": "content.publish", "params": {}}}
            ]}
        });
        let err = validate(&schema, &tools()).unwrap_err();
        assert!(err.len() >= 4, "{err:?}");
    }

    #[test]
    fn generated_schema_valid() {
        let schema = generate_schema("做一个产品库存看板");
        assert!(validate(&schema, &tools()).is_ok());
    }
}
