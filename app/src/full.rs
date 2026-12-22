//! 完整 CMS 引擎：三平面（Admin / Agent / Delivery）共用同一领域逻辑。
//! 功能形态参考 OvertCMS（Apache-2.0）重新实现，见 docs/OVERT-MAPPING.md。
//! 持久化暂为 JSON 文件（DB 接入后置），所有写操作落审计。

use std::collections::HashMap;

use serde_json::{json, Value as Json};

use crate::cms::Cms;

pub struct Resp {
    pub status: u16,
    pub body: Json,
    pub text: Option<(String, String)>, // (content-type, body)
}

fn ok(body: Json) -> Resp {
    Resp { status: 200, body, text: None }
}
fn created(body: Json) -> Resp {
    Resp { status: 201, body, text: None }
}
fn text_resp(ct: &str, body: String) -> Resp {
    Resp { status: 200, body: Json::Null, text: Some((ct.to_string(), body)) }
}
fn fail(status: u16, code: &str, message: &str) -> Resp {
    Resp {
        status,
        body: json!({"error": {"code": code, "message": message, "applied": false}}),
        text: None,
    }
}
fn fail_issues(issues: Vec<Json>) -> Resp {
    Resp {
        status: 422,
        body: json!({"error": {"code": "validation_failed", "message": "校验未通过", "applied": false, "issues": issues}}),
        text: None,
    }
}

#[derive(Clone, Default)]
pub struct Auth {
    pub user: Option<Json>,
    pub api_key: Option<Json>,
    pub caps: Vec<String>,
    pub actor: String,
    pub role: String,
    pub quota_error: Option<String>,
}

impl Auth {
    pub fn has(&self, cap: &str) -> bool {
        self.caps.iter().any(|c| c == cap || c == "*")
    }
    fn require(&self, cap: &str) -> Result<(), Resp> {
        if self.has(cap) {
            Ok(())
        } else if self.user.is_none() && self.api_key.is_none() {
            Err(fail(401, "unauthorized", "请先登录"))
        } else {
            Err(fail(403, "forbidden", &format!("缺少能力 {cap}")))
        }
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn rand_bytes(bytes: usize) -> Vec<u8> {
    use rand_core::{OsRng, RngCore};
    let mut buf = vec![0u8; bytes];
    OsRng.fill_bytes(&mut buf);
    buf
}

pub fn rand_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = f.read_exact(&mut buf);
    } else {
        let t = now() as u64;
        for (i, b) in buf.iter_mut().enumerate() {
            *b = ((t >> (i % 8 * 8)) & 0xff) as u8 ^ (i as u8).wrapping_mul(37);
        }
    }
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256（自实现，避免新依赖；密码/令牌只存哈希）
pub fn sha256_hex_bytes(bytes: &[u8]) -> String {
    use ring::digest::{digest, SHA256};
    digest(&SHA256, bytes).as_ref().iter()
        .map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_hex(input: &str) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bytes = input.as_bytes();
    let bitlen = (bytes.len() as u64) * 8;
    let mut msg = bytes.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1); d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b); h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d); h[4] = h[4].wrapping_add(e); h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g); h[7] = h[7].wrapping_add(hh);
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// Argon2id 密码哈希（PHC 字符串，自带盐与参数）。
fn hash_password(_salt: &str, password: &str) -> String {
    use argon2::password_hash::{PasswordHasher, SaltString};
    use rand_core::OsRng;
    let salt = SaltString::generate(&mut OsRng);
    argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .unwrap_or_default()
}

/// 验证密码：新 Argon2id PHC；旧迭代 SHA-256 仍可验（登录成功后自动升级）。
fn verify_password(user: &Json, password: &str) -> bool {
    use argon2::password_hash::{PasswordHash, PasswordVerifier};
    let stored = user["passwordHash"].as_str().unwrap_or("");
    if stored.starts_with("$argon2") {
        return PasswordHash::new(stored)
            .map(|h| argon2::Argon2::default()
                .verify_password(password.as_bytes(), &h).is_ok())
            .unwrap_or(false);
    }
    // 旧格式：salt + 10000 轮 SHA-256
    let salt = user["salt"].as_str().unwrap_or("");
    let mut cur = format!("{salt}:{password}");
    for _ in 0..10_000 {
        cur = sha256_hex(&cur);
    }
    cur == stored
}

fn password_needs_rehash(user: &Json) -> bool {
    !user["passwordHash"].as_str().unwrap_or("").starts_with("$argon2id$")
}

pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() { format!("entry-{}", rand_hex(3)) } else { out }
}

fn arr(db: &Json, key: &str) -> Vec<Json> {
    db[key].as_array().cloned().unwrap_or_default()
}

pub fn next_id_pub(db: &mut Json) -> i64 { next_id(db) }

fn next_id(db: &mut Json) -> i64 {
    let id = db["nextId"].as_i64().unwrap_or(1000);
    db["nextId"] = json!(id + 1);
    id
}

fn audit(db: &mut Json, actor: &str, action: &str, resource: &str, diff: &str) {
    let id = next_id(db);
    if db["auditLogs"].is_null() {
        db["auditLogs"] = json!([]);
    }
    db["auditLogs"].as_array_mut().unwrap().push(json!({
        "id": id, "at": now(), "actor": actor, "action": action,
        "resource": resource, "diff": diff,
    }));
}

pub const FIELD_TYPES: &[&str] = &[
    "string", "text", "slug", "rich_html", "number", "boolean", "date", "datetime", "time",
    "url", "select", "reference", "image", "audio", "video", "file", "object", "list", "json",
];

fn field(key: &str, label: &str, ty: &str, required: bool, instruction: &str) -> Json {
    json!({"key": key, "label": label, "type": ty, "required": required,
           "instruction": instruction, "aiWritable": true, "filterable": false,
           "sortable": false, "unique": false, "localized": false, "constraints": {}})
}

pub fn default_visibility() -> Json {
    json!({
        "allowIndexing": true, "titleTemplate": "%s | Lumen CMS",
        "defaultDescription": "", "defaultOgImage": "", "twitterHandle": "",
        "robots": {"crawlerPolicy": "search_only", "disallowPaths": ["/admin"], "customRules": ""},
        "sitemap": {"enabled": true, "defaultChangeFreq": "weekly", "defaultPriority": 0.7},
        "rss": {"enabled": true, "title": "", "description": "", "maxItems": 50},
        "llms": {"enabled": true, "summary": "", "llmsFull": true, "maxFullEntries": 100},
        "entity": {"type": "Organization", "name": "", "logo": "", "sameAs": []}
    })
}

/// 旧版 DB 迁移 + 种子：站点/模型/组件/条目/媒体/重定向
pub fn ensure_db(db: &mut Json) {
    if !db["sites"].is_null() {
        return;
    }
    let legacy = arr(db, "entries");
    let t = now();
    db["organization"] = json!({"id": 1, "slug": "default", "name": "我的组织",
        "mfaPolicy": "optional",
        "notifications": {"invitations": true, "securityAlerts": true, "agentAlerts": true}});
    db["sites"] = json!([{
        "id": 1, "slug": "default", "name": "默认站点", "baseUrl": "http://localhost:8000",
        "timezone": "Asia/Shanghai", "defaultLocale": "zh-CN", "locales": ["zh-CN", "en"],
        "instruction": "站点内容：文章、产品、页面与转化。",
        "agentWritesPaused": false, "deletedAt": null, "visibility": default_visibility(),
        "createdAt": t
    }]);
    db["components"] = json!([
        {"id": 11, "siteSlug": "default", "slug": "seo", "label": "SEO", "instruction": "搜索引擎与社交分享元数据",
         "fields": [field("title","SEO 标题","string",false,"60 字以内，含核心关键词"),
                    field("description","SEO 描述","text",false,"150 字以内，含行动号召"),
                    field("ogImage","分享图","image",false,"1200x630")]},
        {"id": 12, "siteSlug": "default", "slug": "link", "label": "链接", "instruction": "带文案的链接",
         "fields": [field("label","文案","string",true,""), field("url","地址","url",true,"")]},
        {"id": 13, "siteSlug": "default", "slug": "block_hero", "label": "Hero 区块", "instruction": "页面顶部主视觉区",
         "fields": [field("heading","主标题","string",true,"一句话讲清价值"),
                    field("subheading","副标题","text",false,""),
                    field("cta","按钮","object",false,"")]},
        {"id": 14, "siteSlug": "default", "slug": "block_text", "label": "文本区块", "instruction": "富文本段落",
         "fields": [field("body","正文","rich_html",true,"语义化 HTML，不要 H1")]}
    ]);
    let mut article_fields = vec![
        field("title", "标题", "string", true, "吸引点击但不标题党"),
        field("slug", "Slug", "slug", false, "英文小写连字符"),
        field("summary", "摘要", "text", false, "2-3 句概括全文"),
        field("body", "正文", "rich_html", false, "语义化 HTML5，可内嵌 cms-block"),
        field("cover", "封面图", "image", false, "必填 alt"),
        field("tags", "标签", "list", false, "3-5 个"),
        field("seoScore", "SEO 分", "number", false, "由 SEO 插件发布时写入"),
        field("seo", "SEO", "object", false, ""),
    ];
    article_fields[7]["constraints"] = json!({"componentRef": "seo"});
    article_fields[5]["constraints"] = json!({"of": {"type": "string"}});
    let mut product_fields = vec![
        field("title", "产品名", "string", true, ""),
        field("slug", "Slug", "slug", false, ""),
        field("sku", "SKU", "string", true, "唯一货号"),
        field("price", "价格(USD)", "number", false, ""),
        field("stock", "库存", "number", false, ""),
        field("description", "描述", "rich_html", false, "卖点优先，参数用列表"),
        field("image", "产品图", "image", false, ""),
        field("category", "分类", "select", false, ""),
    ];
    product_fields[2]["unique"] = json!(true);
    product_fields[7]["constraints"] = json!({"options": [
        {"value": "chair", "label": "家具", "instruction": ""},
        {"value": "desk", "label": "办公", "instruction": ""},
        {"value": "accessory", "label": "配件", "instruction": ""}]});
    db["postTypes"] = json!([
        {"id": 21, "siteSlug": "default", "slug": "article", "singularName": "文章", "pluralName": "文章",
         "kind": "collection", "instruction": "博客与资讯内容", "displayField": "title",
         "slugSourceField": "title", "urlTemplate": "/article/{slug}",
         "capabilities": {"draft": true, "publish": true, "schedule": true, "delete": true, "localize": true},
         "fields": article_fields},
        {"id": 22, "siteSlug": "default", "slug": "product", "singularName": "产品", "pluralName": "产品",
         "kind": "collection", "instruction": "产品目录", "displayField": "title",
         "slugSourceField": "title", "urlTemplate": "/product/{slug}",
         "capabilities": {"draft": true, "publish": true, "schedule": true, "delete": true, "localize": true},
         "fields": product_fields},
        {"id": 23, "siteSlug": "default", "slug": "author", "singularName": "作者", "pluralName": "作者",
         "kind": "collection", "instruction": "内容作者", "displayField": "name",
         "slugSourceField": "name", "urlTemplate": "/author/{slug}",
         "capabilities": {"draft": true, "publish": true, "schedule": false, "delete": true, "localize": false},
         "fields": [field("name","姓名","string",true,""), field("bio","简介","text",false,""),
                    field("avatar","头像","image",false,"")]},
        {"id": 24, "siteSlug": "default", "slug": "site_settings", "singularName": "站点设置", "pluralName": "站点设置",
         "kind": "singleton", "instruction": "全站品牌设置", "displayField": "siteTitle",
         "slugSourceField": "", "urlTemplate": "",
         "capabilities": {"draft": true, "publish": true, "schedule": false, "delete": false, "localize": true},
         "fields": [field("siteTitle","站名","string",true,""), field("tagline","标语","string",false,""),
                    field("logo","Logo","image",false,""), field("contactEmail","联系邮箱","string",false,"")]}
    ]);
    let mut entries: Vec<Json> = Vec::new();
    for e in &legacy {
        let ty = e["type"].as_str().unwrap_or("article").to_string();
        let title = e["title"].as_str().unwrap_or("未命名").to_string();
        let mut data = json!({"title": title});
        for k in ["body", "seoScore", "sku", "stock"] {
            if !e[k].is_null() {
                data[k] = e[k].clone();
            }
        }
        if ty == "product" && data["price"].is_null() {
            data["price"] = json!(199);
            data["category"] = json!("chair");
        }
        let status = e["status"].as_str().unwrap_or("draft").to_string();
        entries.push(json!({
            "id": e["id"], "siteSlug": "default", "postType": ty,
            "slug": slugify(&format!("{}-{}", ty, e["id"].as_i64().unwrap_or(0))),
            "locale": "zh-CN", "status": status,
            "draftData": data.clone(),
            "publishedData": if status == "published" { data.clone() } else { Json::Null },
            "version": e["rev"].as_i64().unwrap_or(1), "authorId": null,
            "createdAt": t, "updatedAt": t,
            "publishedAt": if status == "published" { json!(t) } else { Json::Null },
            "scheduledAt": null, "unpublishAt": null, "trashedAt": null,
            "versions": [{"version": 1, "at": t, "actor": "system", "message": "初始版本", "data": data, "status": status}]
        }));
    }
    entries.push(json!({
        "id": 50, "siteSlug": "default", "postType": "site_settings", "slug": "site_settings",
        "locale": "zh-CN", "status": "published",
        "draftData": {"siteTitle": "Lumen CMS", "tagline": "AI 原生无头 CMS", "contactEmail": "hello@example.com"},
        "publishedData": {"siteTitle": "Lumen CMS", "tagline": "AI 原生无头 CMS", "contactEmail": "hello@example.com"},
        "version": 1, "authorId": null, "createdAt": t, "updatedAt": t, "publishedAt": t,
        "scheduledAt": null, "unpublishAt": null, "trashedAt": null, "versions": []
    }));
    db["entries"] = json!(entries);
    db["media"] = json!([
        {"id": 61, "siteSlug": "default", "filename": "sample-product.svg", "mimeType": "image/svg+xml",
         "kind": "image", "byteSize": 412, "width": 1200, "height": 800,
         "url": "", "dataUrl": "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='1200' height='800'%3E%3Crect width='1200' height='800' fill='%231e293b'/%3E%3Ctext x='60' y='420' font-size='72' fill='%23fff'%3E示例产品%3C/text%3E%3C/svg%3E",
         "alt": "示例产品图", "caption": "", "title": "示例产品", "credit": "",
         "focalPoint": {"x": 0.5, "y": 0.5}, "sha256": sha256_hex("atlas-x1"),
         "createdAt": t, "createdBy": "system"}
    ]);
    db["users"] = json!([]);
    db["sessions"] = json!([]);
    db["invitations"] = json!([]);
    db["apiKeys"] = json!([]);
    db["redirects"] = json!([{"id": 71, "siteSlug": "default", "fromPath": "/old-guide",
        "toPath": "/article/article-1", "statusCode": 301, "hits": 0, "createdAt": t}]);
    db["webhooks"] = json!([]);
    db["auditLogs"] = json!([]);
    db["operations"] = json!({});
    db["schemaVersions"] = json!([]);
    if db["kv"].is_null() { db["kv"] = json!({}); }
    if db["settings"].is_null() { db["settings"] = json!({}); }
    if db["generatedPages"].is_null() { db["generatedPages"] = json!([]); }
    if db["nextId"].as_i64().unwrap_or(0) < 1000 { db["nextId"] = json!(1000); }
}

/// 旧工具/插件看到的扁平条目形态
pub fn flatten(e: &Json) -> Json {
    let mut out = e["draftData"].as_object().cloned().unwrap_or_default();
    out.insert("id".into(), e["id"].clone());
    out.insert("type".into(), e["postType"].clone());
    out.insert("status".into(), e["status"].clone());
    out.insert("slug".into(), e["slug"].clone());
    out.insert("rev".into(), e["version"].clone());
    if !out.contains_key("title") {
        if let Some(n) = e["draftData"]["name"].as_str() {
            out.insert("title".into(), json!(n));
        }
    }
    Json::Object(out)
}

fn site_of<'a>(db: &'a Json, slug: &str) -> Option<&'a Json> {
    db["sites"].as_array()?.iter().find(|s| s["slug"] == slug && s["deletedAt"].is_null())
}
fn post_type<'a>(db: &'a Json, site: &str, slug: &str) -> Option<&'a Json> {
    db["postTypes"].as_array()?.iter()
        .find(|p| p["siteSlug"] == site && p["slug"] == slug)
}

/// 字段校验：必填（draft/publish 两级）、类型、约束。返回 issues[]
fn validate_entry(db: &Json, pt: &Json, data: &Json, publishing: bool, self_id: Option<i64>) -> Vec<Json> {
    let mut issues = Vec::new();
    for f in pt["fields"].as_array().cloned().unwrap_or_default() {
        let key = f["key"].as_str().unwrap_or("");
        let label = f["label"].as_str().unwrap_or(key);
        let ty = f["type"].as_str().unwrap_or("string");
        let v = &data[key];
        let empty = v.is_null() || v.as_str().map(|s| s.trim().is_empty()).unwrap_or(false);
        let required = f["required"].as_bool().unwrap_or(false)
            || (publishing && f["requiredOn"].as_str() == Some("publish"));
        if required && empty {
            issues.push(json!({"field": key, "label": label, "code": "required",
                "message": format!("{label} 为必填"), "instruction": f["instruction"]}));
            continue;
        }
        if empty {
            continue;
        }
        let c = &f["constraints"];
        let bad = |code: &str, msg: String| json!({"field": key, "label": label, "code": code,
            "message": msg, "instruction": f["instruction"]});
        match ty {
            "number" => {
                if !v.is_number() {
                    issues.push(bad("type", format!("{label} 必须是数字")));
                } else {
                    let n = v.as_f64().unwrap();
                    if let Some(min) = c["min"].as_f64() { if n < min { issues.push(bad("min", format!("{label} 不能小于 {min}"))); } }
                    if let Some(max) = c["max"].as_f64() { if n > max { issues.push(bad("max", format!("{label} 不能大于 {max}"))); } }
                    if c["integer"].as_bool().unwrap_or(false) && n.fract() != 0.0 {
                        issues.push(bad("integer", format!("{label} 必须是整数")));
                    }
                }
            }
            "boolean" => if !v.is_boolean() { issues.push(bad("type", format!("{label} 必须是布尔"))); },
            "select" => {
                let opts: Vec<String> = c["options"].as_array().cloned().unwrap_or_default()
                    .iter().filter_map(|o| o["value"].as_str().map(|s| s.to_string())).collect();
                if !opts.is_empty() {
                    let vals: Vec<String> = if v.is_array() {
                        v.as_array().unwrap().iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()
                    } else {
                        vec![v.as_str().unwrap_or("").to_string()]
                    };
                    for val in vals {
                        if !opts.contains(&val) {
                            issues.push(bad("option", format!("{label} 的值 {val} 不在选项内")));
                        }
                    }
                }
            }
            "url" => {
                let s = v.as_str().unwrap_or("");
                if !(s.starts_with("http://") || s.starts_with("https://") || s.starts_with('/')) {
                    issues.push(bad("format", format!("{label} 必须是 URL")));
                }
            }
            "list" => if !v.is_array() { issues.push(bad("type", format!("{label} 必须是列表"))); },
            "object" | "json" => if !v.is_object() && !v.is_array() {
                issues.push(bad("type", format!("{label} 必须是对象")));
            },
            _ => {
                if let Some(s) = v.as_str() {
                    if let Some(max) = c["maxLength"].as_u64() {
                        if s.chars().count() as u64 > max {
                            issues.push(bad("maxLength", format!("{label} 超过 {max} 字")));
                        }
                    }
                    if c["format"].as_str() == Some("email") && !s.contains('@') {
                        issues.push(bad("format", format!("{label} 必须是邮箱")));
                    }
                }
            }
        }
        if f["unique"].as_bool().unwrap_or(false) {
            let dup = arr(db, "entries").iter().any(|e| {
                e["postType"] == pt["slug"] && e["id"].as_i64() != self_id
                    && e["status"] != "trashed" && e["draftData"][key] == *v
            });
            if dup {
                issues.push(bad("unique", format!("{label} 已被占用（唯一约束）")));
            }
        }
    }
    issues
}

fn public_user(u: &Json) -> Json {
    json!({"id": u["id"], "email": u["email"], "displayName": u["displayName"],
        "role": u["role"], "status": u["status"], "allowedPostTypes": u["allowedPostTypes"],
        "bio": u["bio"], "title": u["title"], "timezone": u["timezone"], "locale": u["locale"],
        "createdAt": u["createdAt"], "mfaEnabled": u["totpEnabled"].as_bool().unwrap_or(false),
        "passkeys": u["passkeys"].as_array().cloned().unwrap_or_default().iter()
            .map(|k| json!({"credId": k["credId"], "name": k["name"],
                             "createdAt": k["createdAt"], "lastUsedAt": k["lastUsedAt"]}))
            .collect::<Vec<_>>()})
}

fn caps_for_role(role: &str) -> Vec<String> {
    cms_kernel::role_caps(role).iter().map(|s| s.to_string()).collect()
}

fn preset_scopes(preset: &str) -> Vec<&'static str> {
    match preset {
        "public_read" => vec!["delivery:read"],
        "agent_drafter" => vec!["entries:read", "entries:write", "media:read", "media:write", "schema:read"],
        "agent_publisher" => vec!["entries:read", "entries:write", "entries:publish", "entries:delete",
                                  "media:read", "media:write", "media:delete", "schema:read"],
        "schema_admin" => vec!["*"],
        _ => vec!["delivery:read"],
    }
}

fn scopes_to_caps(scopes: &[String]) -> Vec<String> {
    let mut caps = Vec::new();
    for s in scopes {
        match s.as_str() {
            "*" => return vec!["*".into()],
            "delivery:read" => caps.extend(["entry:read", "media:read", "schema:read"].map(String::from)),
            "entries:read" => caps.push("entry:read".into()),
            "entries:write" => caps.extend(["entry:create", "entry:edit_all"].map(String::from)),
            "entries:publish" => caps.push("entry:publish".into()),
            "entries:delete" => caps.push("entry:delete".into()),
            "media:read" => caps.push("media:read".into()),
            "media:write" => caps.push("media:upload".into()),
            "media:delete" => caps.push("media:delete".into()),
            "schema:read" => caps.push("schema:read".into()),
            "schema:write" => caps.push("schema:manage".into()),
            "site:write" => caps.push("site:manage".into()),
            other => caps.push(other.to_string()),
        }
    }
    caps
}

/// 从 Bearer token 解析身份：会话 token 或 API key
pub fn authenticate(cms: &Cms, token: &str) -> Auth {
    if token.is_empty() {
        return Auth::default();
    }
    let hash = sha256_hex(token);
    let mut db = cms.db.lock().unwrap();
    ensure_db(&mut db);
    if let Some(sess) = arr(&db, "sessions").iter()
        .find(|s| s["tokenHash"] == hash && s["expiresAt"].as_i64().unwrap_or(0) > now()).cloned()
    {
        if let Some(u) = arr(&db, "users").iter()
            .find(|u| u["id"] == sess["userId"] && u["status"] == "active").cloned()
        {
            let role = u["role"].as_str().unwrap_or("viewer").to_string();
            return Auth {
                actor: format!("user:{}", u["email"].as_str().unwrap_or("")),
                caps: caps_for_role(&role),
                role,
                user: Some(u),
                api_key: None,
                quota_error: None,
            };
        }
    }
    if let Some(k) = arr(&db, "apiKeys").iter()
        .find(|k| k["secretHash"] == hash && k["revokedAt"].is_null()
            && k["expiresAt"].as_i64().map(|e| e > now()).unwrap_or(true)).cloned()
    {
        let kid = k["id"].clone();
        // 配额：每分钟速率 + 每日总量（0 = 不限；新建 key 默认 120/分钟、10000/天）
        let per_minute = k["rateLimitPerMinute"].as_i64().unwrap_or(0);
        let per_day = k["dailyQuota"].as_i64().unwrap_or(0);
        let minute_window = now() / 60;
        let day_window = now() / 86400;
        let mut quota_error = None;
        if let Some(stored) = db["apiKeys"].as_array_mut().unwrap()
            .iter_mut().find(|x| x["id"] == kid)
        {
            stored["lastUsedAt"] = json!(now());
            if stored["usageMinute"]["window"].as_i64() != Some(minute_window) {
                stored["usageMinute"] = json!({"window": minute_window, "count": 0});
            }
            if stored["usageDay"]["window"].as_i64() != Some(day_window) {
                stored["usageDay"] = json!({"window": day_window, "count": 0});
            }
            let m = stored["usageMinute"]["count"].as_i64().unwrap_or(0) + 1;
            let d = stored["usageDay"]["count"].as_i64().unwrap_or(0) + 1;
            stored["usageMinute"]["count"] = json!(m);
            stored["usageDay"]["count"] = json!(d);
            if per_minute > 0 && m > per_minute {
                quota_error = Some(format!(
                    "API key 速率超限（{per_minute}/分钟），请稍后重试"));
            } else if per_day > 0 && d > per_day {
                quota_error = Some(format!("API key 每日配额已用完（{per_day}/天）"));
            }
        }
        let scopes: Vec<String> = k["scopes"].as_array().cloned().unwrap_or_default()
            .iter().filter_map(|s| s.as_str().map(|s| s.to_string())).collect();
        return Auth {
            actor: format!("api_key:{}", k["name"].as_str().unwrap_or("")),
            caps: scopes_to_caps(&scopes),
            role: "agent".into(),
            user: None,
            api_key: Some(k),
            quota_error,
        };
    }
    Auth::default()
}

fn fire_webhooks(db: &mut Json, site: &str, event: &str, payload: &Json) {
    let hooks: Vec<Json> = arr(db, "webhooks").into_iter()
        .filter(|w| w["siteSlug"] == site && w["enabled"].as_bool().unwrap_or(true)
            && w["events"].as_array().map(|es| es.iter().any(|e| e == event || e == "*")).unwrap_or(false))
        .collect();
    for hook in hooks {
        let url = hook["url"].as_str().unwrap_or("").to_string();
        let body = json!({"event": event, "at": now(), "data": payload}).to_string();
        let (status, detail) = http_post(&url, &body);
        let did = next_id(db);
        if let Some(stored) = db["webhooks"].as_array_mut().unwrap()
            .iter_mut().find(|w| w["id"] == hook["id"])
        {
            if stored["deliveries"].is_null() { stored["deliveries"] = json!([]); }
            stored["deliveries"].as_array_mut().unwrap().push(json!({
                "id": did, "event": event, "status": status, "detail": detail,
                "at": now(), "attempts": 1, "payload": payload}));
        }
        if status != "delivered" {
            enqueue_job(db, "webhook.retry", json!({
                "webhookId": hook["id"], "url": url, "body": body,
                "event": event, "data": payload}), now() + 60);
        }
    }
}

/// 极简 HTTP POST（https 记录为 pending，异步投递引擎后置）
fn http_post(url: &str, body: &str) -> (String, String) {
    use std::io::{Read, Write};
    let Some(rest) = url.strip_prefix("http://") else {
        return ("pending".into(), "https 投递待异步引擎".into());
    };
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let addr = if hostport.contains(':') { hostport.to_string() } else { format!("{hostport}:80") };
    match std::net::TcpStream::connect_timeout(
        &addr.parse().unwrap_or_else(|_| "127.0.0.1:80".parse().unwrap()),
        std::time::Duration::from_secs(3),
    ) {
        Ok(mut stream) => {
            let req = format!(
                "POST {path} HTTP/1.1\r\nHost: {hostport}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len());
            let _ = stream.write_all(req.as_bytes());
            let mut resp = String::new();
            let _ = stream.read_to_string(&mut resp);
            let code = resp.split_whitespace().nth(1).unwrap_or("?").to_string();
            if code.starts_with('2') { ("delivered".into(), code) } else { ("failed".into(), code) }
        }
        Err(e) => ("failed".into(), e.to_string()),
    }
}

fn push_version(e: &mut Json, actor: &str, message: &str) {
    if e["versions"].is_null() { e["versions"] = json!([]); }
    let v = e["version"].as_i64().unwrap_or(1);
    let data = e["draftData"].clone();
    let status = e["status"].clone();
    e["versions"].as_array_mut().unwrap().push(json!({
        "version": v, "at": now(), "actor": actor, "message": message,
        "data": data, "status": status}));
}

pub fn media_dir() -> std::path::PathBuf {
    if let Ok(d) = std::env::var("CMS_MEDIA_DIR") {
        return std::path::PathBuf::from(d);
    }
    crate::cms::workspace_root().join("app/storage/media")
}

fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let mut table = [255u8; 256];
    for (i, c) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
        .iter().enumerate() { table[*c as usize] = i as u8; }
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bits = 0;
    for &c in input.as_bytes() {
        if c == b'=' { break; }
        let v = table[c as usize];
        if v == 255 { continue; }
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

/// dataUrl -> 磁盘文件，返回公开 URL。非 base64 dataUrl 返回 None（走旧逻辑）。
fn store_media_file(data_url: &str, filename: &str, sha: &str) -> Option<String> {
    let comma = data_url.find(',')?;
    if !data_url[..comma].contains(";base64") {
        return None;
    }
    let bytes = base64_decode(&data_url[comma + 1..])?;
    let safe: String = filename.chars()
        .map(|c| if c.is_ascii_alphanumeric() || ".-_".contains(c) { c } else { '-' })
        .collect();
    let name = format!("{}-{safe}", &sha[..16.min(sha.len())]);
    let dir = media_dir();
    std::fs::create_dir_all(&dir).ok()?;
    std::fs::write(dir.join(&name), bytes).ok()?;
    Some(format!("/media-files/{name}"))
}

/// 渠道归类：UTM source 优先，其次 referrer 域名，最后 direct。
pub fn channel_of(utm_source: &str, referrer: &str) -> String {
    if !utm_source.is_empty() {
        return utm_source.to_string();
    }
    if let Some(rest) = referrer.split("://").nth(1) {
        let host = rest.split('/').next().unwrap_or("");
        if !host.is_empty() {
            return host.trim_start_matches("www.").to_string();
        }
    }
    "direct".to_string()
}

/// 埋点汇总：漏斗、渠道、热门页、询盘归因（近 30 天）。
fn analytics_summary(db: &Json) -> Json {
    use std::collections::{HashMap, HashSet};
    let since = now() - 30 * 86400;
    let events: Vec<Json> = arr(db, "analyticsEvents").into_iter()
        .filter(|e| e["at"].as_i64().unwrap_or(0) >= since).collect();
    let mut visitors = HashSet::new();
    let (mut pageviews, mut product_views, mut whatsapp_clicks) = (0i64, 0i64, 0i64);
    let mut channels: HashMap<String, (HashSet<String>, i64)> = HashMap::new();
    let mut pages: HashMap<String, i64> = HashMap::new();
    let mut locales: HashMap<String, i64> = HashMap::new();
    for e in &events {
        let v = e["visitor"].as_str().unwrap_or("").to_string();
        if !v.is_empty() { visitors.insert(v.clone()); }
        match e["event"].as_str().unwrap_or("") {
            "pageview" => {
                pageviews += 1;
                *pages.entry(e["path"].as_str().unwrap_or("/").to_string()).or_default() += 1;
                *locales.entry(e["locale"].as_str().unwrap_or("").to_string()).or_default() += 1;
                let ch = channel_of(e["utm"]["source"].as_str().unwrap_or(""),
                                    e["referrer"].as_str().unwrap_or(""));
                let entry = channels.entry(ch).or_default();
                if !v.is_empty() { entry.0.insert(v); }
                entry.1 += 1;
            }
            "product_view" => product_views += 1,
            "whatsapp_click" => whatsapp_clicks += 1,
            _ => {}
        }
    }
    let inquiries: Vec<Json> = db["kv"]["inquiries"].as_array().cloned().unwrap_or_default()
        .into_iter().filter(|i| i["createdAt"].as_i64().unwrap_or(0) >= since).collect();
    let mut inquiry_channels: HashMap<String, i64> = HashMap::new();
    for i in &inquiries {
        let last = &i["attribution"]["lastTouch"];
        let ch = channel_of(last["utm"]["source"].as_str().unwrap_or(""),
                            last["referrer"].as_str().unwrap_or(""));
        *inquiry_channels.entry(ch).or_default() += 1;
    }
    let mut channel_rows: Vec<Json> = channels.iter().map(|(ch, (vs, pv))| json!({
        "channel": ch, "visitors": vs.len(), "pageviews": pv,
        "inquiries": inquiry_channels.get(ch).copied().unwrap_or(0),
    })).collect();
    // 只有询盘没有访问记录的渠道也列出
    for (ch, n) in &inquiry_channels {
        if !channels.contains_key(ch) {
            channel_rows.push(json!({"channel": ch, "visitors": 0, "pageviews": 0, "inquiries": n}));
        }
    }
    channel_rows.sort_by_key(|r| std::cmp::Reverse(r["pageviews"].as_i64().unwrap_or(0)));
    let mut top_pages: Vec<Json> = pages.iter()
        .map(|(p, n)| json!({"path": p, "views": n})).collect();
    top_pages.sort_by_key(|r| std::cmp::Reverse(r["views"].as_i64().unwrap_or(0)));
    top_pages.truncate(10);
    let conversion = if visitors.is_empty() { 0.0 }
        else { inquiries.len() as f64 / visitors.len() as f64 * 100.0 };
    json!({
        "days": 30,
        "totals": {"visitors": visitors.len(), "pageviews": pageviews,
                   "productViews": product_views, "whatsappClicks": whatsapp_clicks,
                   "inquiries": inquiries.len(),
                   "conversionRate": (conversion * 10.0).round() / 10.0},
        "channels": channel_rows,
        "topPages": top_pages,
        "locales": locales.iter().map(|(l, n)| json!({"locale": l, "views": n})).collect::<Vec<_>>(),
        "recentInquiries": inquiries.iter().rev().take(10).cloned().collect::<Vec<_>>(),
    })
}


/* ---- 多语言翻译工作流 ---- */

fn entry_title(e: &Json) -> String {
    e["draftData"]["title"].as_str()
        .or_else(|| e["draftData"]["name"].as_str())
        .unwrap_or("未命名").to_string()
}

/// 覆盖率：以默认语言已发布条目为源，逐语言统计已译/缺失/过期。
fn i18n_coverage(db: &Json) -> Json {
    let site = arr(db, "sites").into_iter().find(|s| s["deletedAt"].is_null())
        .unwrap_or_else(|| json!({"defaultLocale":"zh-CN","locales":["zh-CN","en"]}));
    let default_locale = site["defaultLocale"].as_str().unwrap_or("zh-CN").to_string();
    let locales: Vec<String> = site["locales"].as_array().cloned().unwrap_or_default()
        .iter().filter_map(|l| l.as_str().map(|s| s.to_string())).collect();
    let entries = arr(db, "entries");
    let sources: Vec<&Json> = entries.iter()
        .filter(|e| e["locale"] == default_locale.as_str()
            && e["status"] == "published" && e["trashedAt"].is_null()
            && e["postType"] != "site_settings" && e["postType"] != "author")
        .collect();
    let mut rows = Vec::new();
    for locale in locales.iter().filter(|l| **l != default_locale) {
        let (mut translated, mut missing, mut stale) = (0, 0, 0);
        let mut items = Vec::new();
        for src in &sources {
            let tr = entries.iter().find(|e| e["locale"] == locale.as_str()
                && e["postType"] == src["postType"] && e["slug"] == src["slug"]
                && e["trashedAt"].is_null());
            let state = match tr {
                None => { missing += 1; "missing" }
                Some(t) if t["translatedFromVersion"].as_i64().unwrap_or(0)
                    < src["version"].as_i64().unwrap_or(1) => { stale += 1; "stale" }
                Some(_) => { translated += 1; "translated" }
            };
            items.push(json!({"sourceId": src["id"], "postType": src["postType"],
                "slug": src["slug"], "title": entry_title(src), "state": state,
                "translationId": tr.map(|t| t["id"].clone()).unwrap_or(Json::Null),
                "translationStatus": tr.map(|t| t["status"].clone()).unwrap_or(Json::Null)}));
        }
        let total = sources.len() as i64;
        rows.push(json!({"locale": locale, "total": total, "translated": translated,
            "missing": missing, "stale": stale,
            "coverage": if total == 0 { 100.0 } else { (translated as f64 / total as f64 * 1000.0).round() / 10.0 },
            "items": items}));
    }
    json!({"defaultLocale": default_locale, "locales": locales,
           "sourceCount": sources.len(), "rows": rows,
           "glossary": db["settings"]["glossary"].clone()})
}

fn mock_translate(text: &str, target: &str) -> String {
    // 无 AI 服务商时的占位译稿（明确标注，待人工或配置 AI 后重译）
    format!("[{target} draft] {text}")
}


/* ---- SEO/GEO 审计 ---- */

/// 单条目 SEO/GEO 检查：返回 (分数, 问题列表)。GEO = 被 AI 引擎引用的就绪度。
fn seo_check(e: &Json) -> (i64, Vec<String>) {
    let d = if e["publishedData"].is_object() { &e["publishedData"] } else { &e["draftData"] };
    let seo = &d["seo"];
    let title = d["title"].as_str().unwrap_or("");
    let body = crate::theme::strip_tags(d["body"].as_str().unwrap_or(""));
    let mut score = 100i64;
    let mut issues: Vec<String> = Vec::new();
    let mut hit = |pts: i64, msg: &str, issues: &mut Vec<String>| {
        score -= pts; issues.push(msg.to_string());
    };
    let seo_title = seo["title"].as_str().unwrap_or("");
    if seo_title.is_empty() && title.chars().count() > 60 {
        hit(10, "标题过长（>60 字）且未设 SEO 标题", &mut issues);
    }
    if seo_title.is_empty() {
        hit(5, "未设 SEO 标题（用默认标题）", &mut issues);
    }
    let desc = seo["description"].as_str().unwrap_or("");
    if desc.is_empty() {
        hit(15, "缺 SEO 描述", &mut issues);
    } else if desc.chars().count() < 50 || desc.chars().count() > 160 {
        hit(5, "SEO 描述长度不在 50–160 字", &mut issues);
    }
    if seo["ogImage"].as_str().unwrap_or("").is_empty()
        && d["image"].as_str().unwrap_or("").is_empty()
        && d["cover"].as_str().unwrap_or("").is_empty() {
        hit(10, "缺 OG 分享图", &mut issues);
    }
    if body.chars().count() < 300 {
        hit(15, "正文过短（<300 字），AI 引擎难以引用", &mut issues);
    }
    // GEO：FAQ / 数据 / 结论先行
    let faq_n = seo["faq"].as_array().map(|f| f.len()).unwrap_or(0);
    if faq_n == 0 {
        hit(15, "无 FAQ（GEO：AI 问答引用率最高的结构）", &mut issues);
    }
    if !body.chars().any(|c| c.is_ascii_digit()) {
        hit(10, "正文无具体数据（GEO：可引用事实不足）", &mut issues);
    }
    if d["excerpt"].as_str().unwrap_or("").is_empty() && desc.is_empty() {
        hit(10, "缺摘要/结论句（GEO：首段应直接给结论）", &mut issues);
    }
    (score.max(0), issues)
}

fn seo_audit(db: &Json) -> Json {
    let mut items: Vec<Json> = arr(db, "entries").into_iter()
        .filter(|e| e["status"] == "published" && e["trashedAt"].is_null()
            && e["postType"] != "site_settings" && e["postType"] != "author")
        .map(|e| {
            let (score, issues) = seo_check(&e);
            json!({"id": e["id"], "postType": e["postType"], "slug": e["slug"],
                   "locale": e["locale"], "title": entry_title(&e),
                   "score": score, "issues": issues,
                   "url": format!("/{}/{}", e["postType"].as_str().unwrap_or(""),
                                  e["slug"].as_str().unwrap_or(""))})
        }).collect();
    items.sort_by_key(|i| i["score"].as_i64().unwrap_or(0));
    let avg = if items.is_empty() { 0.0 } else {
        items.iter().map(|i| i["score"].as_i64().unwrap_or(0) as f64).sum::<f64>()
            / items.len() as f64
    };
    json!({"average": (avg * 10.0).round() / 10.0, "total": items.len(), "items": items})
}


/* ---- TOTP MFA（RFC 6238，自研 SHA-1/HMAC/base32，无新依赖）---- */

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 { msg.push(0); }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i*4], chunk[i*4+1], chunk[i*4+2], chunk[i*4+3]]);
        }
        for i in 16..80 {
            w[i] = (w[i-3] ^ w[i-8] ^ w[i-14] ^ w[i-16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let tmp = a.rotate_left(5).wrapping_add(f).wrapping_add(e)
                .wrapping_add(k).wrapping_add(w[i]);
            e = d; d = c; c = b.rotate_left(30); b = a; a = tmp;
        }
        h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c); h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for i in 0..5 { out[i*4..i*4+4].copy_from_slice(&h[i].to_be_bytes()); }
    out
}

fn hmac_sha1(key: &[u8], data: &[u8]) -> [u8; 20] {
    let mut k = if key.len() > 64 { sha1(key).to_vec() } else { key.to_vec() };
    k.resize(64, 0);
    let ipad: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    let opad: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    let mut inner = ipad; inner.extend_from_slice(data);
    let inner_hash = sha1(&inner);
    let mut outer = opad; outer.extend_from_slice(&inner_hash);
    sha1(&outer)
}

const B32: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for chunk in data.chunks(5) {
        let mut buf = [0u8; 5];
        buf[..chunk.len()].copy_from_slice(chunk);
        let n = u64::from_be_bytes([0, 0, 0, buf[0], buf[1], buf[2], buf[3], buf[4]]);
        let chars = (chunk.len() * 8 + 4) / 5;
        for i in 0..chars {
            out.push(B32[((n >> (35 - i * 5)) & 31) as usize] as char);
        }
    }
    out
}
fn base32_decode(s: &str) -> Vec<u8> {
    let mut bits: u64 = 0;
    let mut nbits = 0;
    let mut out = Vec::new();
    for c in s.chars() {
        let v = match c {
            'A'..='Z' => c as u64 - 'A' as u64,
            '2'..='7' => c as u64 - '2' as u64 + 26,
            _ => continue,
        };
        bits = (bits << 5) | v;
        nbits += 5;
        if nbits >= 8 {
            nbits -= 8;
            out.push((bits >> nbits) as u8);
        }
    }
    out
}

fn totp_code(secret_b32: &str, at: i64) -> String {
    let key = base32_decode(secret_b32);
    let counter = (at / 30) as u64;
    let hash = hmac_sha1(&key, &counter.to_be_bytes());
    let offset = (hash[19] & 0x0f) as usize;
    let code = ((hash[offset] as u32 & 0x7f) << 24)
        | ((hash[offset + 1] as u32) << 16)
        | ((hash[offset + 2] as u32) << 8)
        | (hash[offset + 3] as u32);
    format!("{:06}", code % 1_000_000)
}

fn totp_match(secret_b32: &str, code: &str) -> Option<i64> {
    let code = code.trim();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let t = now();
    [-30, 0, 30].iter()
        .find(|off| totp_code(secret_b32, t + *off) == code)
        .map(|off| (t + off) / 30)
}

fn totp_verify(secret_b32: &str, code: &str) -> bool {
    totp_match(secret_b32, code).is_some()
}


/* ---- 插件签名与信任（Ed25519）---- */

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn hex_decode(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 { return None; }
    (0..s.len()).step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

/// 包规范字节：递归排序键的确定性 JSON（与客户端字段顺序/转义无关）
fn canonical_json(v: &Json) -> String {
    match v {
        Json::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let inner: Vec<String> = keys.iter()
                .map(|k| format!("{}:{}", Json::String((*k).clone()), canonical_json(&map[*k])))
                .collect();
            format!("{{{}}}", inner.join(","))
        }
        Json::Array(items) => format!("[{}]",
            items.iter().map(canonical_json).collect::<Vec<_>>().join(",")),
        // 框架 TrimStrings 会修剪请求字符串，规范化时统一 trim 保证签/验一致
        Json::String(s) => Json::String(s.trim().to_string()).to_string(),
        other => other.to_string(),
    }
}
fn package_bytes(manifest: &Json, code: &str) -> Vec<u8> {
    canonical_json(&json!({"manifest": manifest, "code": code})).into_bytes()
}

/// 本实例签名密钥（首次使用时生成，PKCS8 存 settings；公钥可公开）
fn instance_keypair(db: &mut Json) -> (String, Vec<u8>) {
    use ring::signature::{Ed25519KeyPair, KeyPair};
    if db["settings"].is_null() { db["settings"] = json!({}); }
    if let Some(pkcs8_hex) = db["settings"]["signingKeyPkcs8"].as_str() {
        if let Some(bytes) = hex_decode(pkcs8_hex) {
            if let Ok(kp) = Ed25519KeyPair::from_pkcs8(&bytes) {
                return (hex_encode(kp.public_key().as_ref()), bytes);
            }
        }
    }
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("keygen");
    let bytes = pkcs8.as_ref().to_vec();
    let kp = Ed25519KeyPair::from_pkcs8(&bytes).expect("keypair");
    db["settings"]["signingKeyPkcs8"] = json!(hex_encode(&bytes));
    (hex_encode(kp.public_key().as_ref()), bytes)
}

fn sign_package(db: &mut Json, manifest: &Json, code: &str) -> (String, String) {
    use ring::signature::Ed25519KeyPair;
    let (public_key, pkcs8) = instance_keypair(db);
    let kp = Ed25519KeyPair::from_pkcs8(&pkcs8).expect("keypair");
    let sig = kp.sign(&package_bytes(manifest, code));
    (public_key, hex_encode(sig.as_ref()))
}

/// 同步抓取远程 JSON（注册表/插件包），5 秒超时，2MB 上限。
fn fetch_remote_json(url: &str) -> Result<Json, String> {
    let url = url.to_string();
    let handle = std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all().build().map_err(|e| e.to_string())?;
        rt.block_on(async move {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build().map_err(|e| e.to_string())?;
            let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("HTTP {}", resp.status().as_u16()));
            }
            let text = resp.text().await.map_err(|e| e.to_string())?;
            if text.len() > 2 * 1024 * 1024 { return Err("响应过大".into()); }
            serde_json::from_str(&text).map_err(|e| e.to_string())
        })
    });
    handle.join().map_err(|_| "抓取线程异常".to_string())?
}

fn registry_url_allowed(url: &str) -> bool {
    if url.starts_with("https://") { return true; }
    std::env::var("CMS_ALLOW_PRIVATE_MCP").ok().as_deref() == Some("1")
        && url.starts_with("http://")
}

fn verify_package(public_key_hex: &str, signature_hex: &str, manifest: &Json, code: &str) -> bool {
    use ring::signature::{UnparsedPublicKey, ED25519};
    let (Some(pk), Some(sig)) = (hex_decode(public_key_hex), hex_decode(signature_hex))
    else { return false };
    UnparsedPublicKey::new(&ED25519, &pk)
        .verify(&package_bytes(manifest, code), &sig).is_ok()
}


/* ---- ChangeSet 审核流 ---- */

pub fn changeset_review_enabled(db: &Json) -> bool {
    db["settings"]["changeSetReview"].as_bool().unwrap_or(false)
}

/// 工具写入拦截：开启审核时把操作记为待审 ChangeSet，返回给调用方的结果
pub fn queue_changeset(db: &mut Json, actor: &str, op: Json) -> Json {
    if !db["changeSets"].is_array() { db["changeSets"] = json!([]); }
    let id = format!("cs-{}", rand_hex(4));
    let title = match op["kind"].as_str() {
        Some("create") => format!("新建{}「{}」",
            op["type"].as_str().unwrap_or("条目"), op["title"].as_str().unwrap_or("")),
        Some("update") => format!("更新条目 #{}", op["entryId"]),
        Some("publish") => format!("发布条目 #{}", op["entryId"]),
        _ => "内容变更".to_string(),
    };
    let cs = json!({"id": id, "title": title, "actor": actor, "status": "pending",
        "ops": [op], "createdAt": now(), "reviewedBy": null, "reviewedAt": null,
        "reviewNote": null});
    db["changeSets"].as_array_mut().unwrap().push(cs);
    audit(db, actor, "changeset.create", &id, &title);
    json!({"changeSet": id, "status": "pending_review",
           "note": "已进入变更审核队列，批准后生效"})
}

/// 批准后应用 ops（与工具直写相同的条目语义）
pub fn apply_changeset(db: &mut Json, cs: &Json) -> Vec<Json> {
    let mut results = Vec::new();
    for op in cs["ops"].as_array().cloned().unwrap_or_default() {
        match op["kind"].as_str() {
            Some("create") => {
                let id = db["nextId"].as_i64().unwrap_or(1000);
                db["nextId"] = json!(id + 1);
                let mut data = json!({"title": op["title"], "body": op["body"]});
                if let Some(obj) = op["data"].as_object() {
                    for (k, v) in obj { data[k] = v.clone(); }
                }
                let entry = json!({
                    "id": id, "siteSlug": "default",
                    "postType": op["type"].as_str().unwrap_or("article"),
                    "slug": slugify(op["title"].as_str().unwrap_or("")),
                    "locale": "zh-CN", "status": "draft",
                    "draftData": data, "publishedData": null, "version": 1,
                    "authorId": null, "createdAt": now(), "updatedAt": now(),
                    "publishedAt": null, "scheduledAt": null, "unpublishAt": null,
                    "trashedAt": null, "versions": []});
                db["entries"].as_array_mut().unwrap().push(entry);
                results.push(json!({"kind": "create", "entryId": id}));
            }
            Some("update") => {
                let id = op["entryId"].as_i64();
                if let Some(entry) = db["entries"].as_array_mut().unwrap()
                    .iter_mut().find(|e| e["id"].as_i64() == id)
                {
                    if let Some(patch) = op["patch"].as_object() {
                        for (k, v) in patch { entry["draftData"][k] = v.clone(); }
                    }
                    entry["version"] = json!(entry["version"].as_i64().unwrap_or(1) + 1);
                    entry["updatedAt"] = json!(now());
                    results.push(json!({"kind": "update", "entryId": id}));
                } else {
                    results.push(json!({"kind": "update", "entryId": id, "error": "条目不存在"}));
                }
            }
            Some("publish") => {
                let id = op["entryId"].as_i64();
                if let Some(entry) = db["entries"].as_array_mut().unwrap()
                    .iter_mut().find(|e| e["id"].as_i64() == id)
                {
                    entry["status"] = json!("published");
                    entry["publishedData"] = entry["draftData"].clone();
                    entry["publishedAt"] = json!(now());
                    entry["version"] = json!(entry["version"].as_i64().unwrap_or(1) + 1);
                    results.push(json!({"kind": "publish", "entryId": id}));
                } else {
                    results.push(json!({"kind": "publish", "entryId": id, "error": "条目不存在"}));
                }
            }
            _ => results.push(json!({"error": "未知操作"})),
        }
    }
    results
}


/* ---- Passkey (WebAuthn ES256) + OIDC ---- */

fn b64url_encode(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.len();
        let v = chunk.iter().fold(0u32, |a, b| (a << 8) | *b as u32) << (8 * (3 - n));
        for i in 0..=n {
            out.push(T[(v >> (18 - 6 * i)) as usize & 63] as char);
        }
    }
    out
}
fn b64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut vals = Vec::new();
    for c in s.trim_end_matches('=').chars() {
        vals.push(match c {
            'A'..='Z' => c as u32 - 'A' as u32,
            'a'..='z' => c as u32 - 'a' as u32 + 26,
            '0'..='9' => c as u32 - '0' as u32 + 52,
            '-' => 62, '_' => 63,
            _ => return None,
        });
    }
    let mut out = Vec::new();
    for chunk in vals.chunks(4) {
        let v = chunk.iter().fold(0u32, |a, b| (a << 6) | b) << (6 * (4 - chunk.len()));
        for i in 0..chunk.len() - 1 {
            out.push((v >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

/// 极简 CBOR 解码（WebAuthn attestation 需要的子集）
#[derive(Debug, Clone)]
#[allow(dead_code)]
enum Cbor { Int(i64), Bytes(Vec<u8>), Text(String), Array(Vec<Cbor>),
            Map(Vec<(Cbor, Cbor)>), Bool(bool), Null }
impl Cbor {
    fn get(&self, key: i64) -> Option<&Cbor> {
        if let Cbor::Map(m) = self {
            m.iter().find(|(k, _)| matches!(k, Cbor::Int(i) if *i == key)).map(|(_, v)| v)
        } else { None }
    }
    fn get_text(&self, key: &str) -> Option<&Cbor> {
        if let Cbor::Map(m) = self {
            m.iter().find(|(k, _)| matches!(k, Cbor::Text(t) if t == key)).map(|(_, v)| v)
        } else { None }
    }
    fn as_bytes(&self) -> Option<&[u8]> {
        if let Cbor::Bytes(b) = self { Some(b) } else { None }
    }
}
fn cbor_parse(data: &[u8], pos: &mut usize) -> Option<Cbor> {
    let first = *data.get(*pos)?; *pos += 1;
    let major = first >> 5;
    let mut arg = (first & 31) as u64;
    match arg {
        24 => { arg = *data.get(*pos)? as u64; *pos += 1; }
        25 => { arg = u16::from_be_bytes(data.get(*pos..*pos + 2)?.try_into().ok()?) as u64; *pos += 2; }
        26 => { arg = u32::from_be_bytes(data.get(*pos..*pos + 4)?.try_into().ok()?) as u64; *pos += 4; }
        27 => { arg = u64::from_be_bytes(data.get(*pos..*pos + 8)?.try_into().ok()?); *pos += 8; }
        31 => return None,
        _ => {}
    }
    match major {
        0 => Some(Cbor::Int(arg as i64)),
        1 => Some(Cbor::Int(-1 - arg as i64)),
        2 => { let b = data.get(*pos..*pos + arg as usize)?.to_vec();
               *pos += arg as usize; Some(Cbor::Bytes(b)) }
        3 => { let b = data.get(*pos..*pos + arg as usize)?;
               *pos += arg as usize;
               Some(Cbor::Text(String::from_utf8_lossy(b).to_string())) }
        4 => { let mut items = Vec::new();
               for _ in 0..arg { items.push(cbor_parse(data, pos)?); }
               Some(Cbor::Array(items)) }
        5 => { let mut items = Vec::new();
               for _ in 0..arg {
                   let k = cbor_parse(data, pos)?;
                   let v = cbor_parse(data, pos)?;
                   items.push((k, v));
               }
               Some(Cbor::Map(items)) }
        7 => Some(match arg { 20 => Cbor::Bool(false), 21 => Cbor::Bool(true),
                               _ => Cbor::Null }),
        _ => None,
    }
}

fn rp_id() -> String {
    std::env::var("CMS_RP_ID").unwrap_or_else(|_| "localhost".to_string())
}

/// 校验 clientDataJSON：type/challenge/origin 与 RP 匹配
fn check_client_data(client_data: &[u8], expect_type: &str, challenge_b64: &str) -> bool {
    let Ok(v) = serde_json::from_slice::<Json>(client_data) else { return false };
    if v["type"] != expect_type || v["challenge"] != challenge_b64 {
        return false;
    }
    let origin = v["origin"].as_str().unwrap_or("");
    let host = origin.split("://").nth(1).unwrap_or("")
        .split(['/', ':']).next().unwrap_or("");
    let rp = rp_id();
    host == rp || host.ends_with(&format!(".{rp}"))
}

fn new_challenge(db: &mut Json, purpose: &str, user_id: Json) -> (String, String) {
    if db["settings"].is_null() { db["settings"] = json!({}); }
    if !db["settings"]["webauthnChallenges"].is_array() {
        db["settings"]["webauthnChallenges"] = json!([]);
    }
    let id = rand_hex(8);
    let challenge = b64url_encode(&hex_decode(&rand_hex(32)).unwrap());
    let list = db["settings"]["webauthnChallenges"].as_array_mut().unwrap();
    list.retain(|c| c["expiresAt"].as_i64().unwrap_or(0) > now());
    list.push(json!({"id": id, "challenge": challenge, "purpose": purpose,
                     "userId": user_id, "expiresAt": now() + 300}));
    (id, challenge)
}
fn take_challenge(db: &mut Json, id: &str, purpose: &str) -> Option<Json> {
    let list = db["settings"]["webauthnChallenges"].as_array_mut()?;
    let idx = list.iter().position(|c| c["id"] == id && c["purpose"] == purpose
        && c["expiresAt"].as_i64().unwrap_or(0) > now())?;
    Some(list.remove(idx))
}

fn make_session(db: &mut Json, user: &Json) -> Json {
    let token = rand_hex(32);
    if !db["sessions"].is_array() { db["sessions"] = json!([]); }
    db["sessions"].as_array_mut().unwrap().push(json!({
        "tokenHash": sha256_hex(&token), "userId": user["id"],
        "createdAt": now(), "expiresAt": now() + 7 * 86400}));
    json!({"token": token, "user": public_user(user)})
}

fn urlencode(s: &str) -> String {
    s.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' =>
            (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}
fn oidc_config() -> Option<(String, String, String, String)> {
    let issuer = std::env::var("CMS_OIDC_ISSUER").ok()?;
    let client_id = std::env::var("CMS_OIDC_CLIENT_ID").ok()?;
    let secret = std::env::var("CMS_OIDC_CLIENT_SECRET").unwrap_or_default();
    let redirect = std::env::var("CMS_OIDC_REDIRECT_URI")
        .unwrap_or_else(|_| "http://localhost:8000/admin".to_string());
    Some((issuer.trim_end_matches('/').to_string(), client_id, secret, redirect))
}


/* ---- RAG 内容检索 ---- */

/// 本地哈希嵌入（无 AI 服务商时的兜底）：字符 bigram 特征哈希，256 维
pub fn local_embed(text: &str) -> Vec<f64> {
    let mut v = vec![0f64; 256];
    let chars: Vec<char> = text.to_lowercase().chars()
        .filter(|c| !c.is_whitespace()).collect();
    for w in chars.windows(2) {
        let s: String = w.iter().collect();
        let h = u64::from_str_radix(&sha256_hex(&s)[..8], 16).unwrap_or(0);
        v[(h % 256) as usize] += 1.0;
        v[((h >> 8) % 256) as usize] += 0.5;
    }
    for c in &chars {
        let h = u64::from_str_radix(&sha256_hex(&c.to_string())[..8], 16).unwrap_or(0);
        v[(h % 256) as usize] += 0.3;
    }
    let norm = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    if norm > 0.0 { for x in &mut v { *x /= norm; } }
    v
}

fn cosine(a: &[f64], b: &[f64]) -> f64 {
    if a.len() != b.len() || a.is_empty() { return 0.0; }
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let nb = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    if na == 0.0 || nb == 0.0 { 0.0 } else { dot / (na * nb) }
}

fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => { in_tag = false; out.push(' '); }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn chunk_text(text: &str, size: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= size {
        return if text.trim().is_empty() { vec![] } else { vec![text.to_string()] };
    }
    let mut chunks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let end = (i + size).min(chars.len());
        chunks.push(chars[i..end].iter().collect::<String>());
        if end == chars.len() { break; }
        i = end - 80; // 重叠
    }
    chunks
}

/// 收集已发布条目的可索引文本块
fn rag_chunks(db: &Json) -> Vec<Json> {
    let mut out = Vec::new();
    for e in arr(db, "entries") {
        if e["status"] != "published" { continue; }
        let data = &e["publishedData"];
        let title = data["title"].as_str().unwrap_or("");
        let body = strip_tags(data["body"].as_str().unwrap_or(""));
        let excerpt = data["excerpt"].as_str().unwrap_or("");
        let faq: Vec<String> = data["seo"]["faq"].as_array().cloned().unwrap_or_default()
            .iter().map(|f| format!("{} {}", f["q"].as_str().unwrap_or(""),
                                     f["a"].as_str().unwrap_or(""))).collect();
        let full = format!("{title}。{excerpt} {body} {}", faq.join(" "));
        for (i, chunk) in chunk_text(&full, 600).into_iter().enumerate() {
            out.push(json!({"entryId": e["id"], "type": e["postType"],
                "slug": e["slug"], "locale": e["locale"], "title": title,
                "chunk": i, "text": chunk}));
        }
    }
    out
}

pub fn rag_search(db: &Json, query_vec: &[f64], top_k: usize) -> Vec<Json> {
    let mut scored: Vec<(f64, Json)> = db["ragIndex"]["items"].as_array().cloned()
        .unwrap_or_default().into_iter().map(|item| {
            let vec: Vec<f64> = item["vector"].as_array().cloned().unwrap_or_default()
                .iter().filter_map(|v| v.as_f64()).collect();
            (cosine(query_vec, &vec), item)
        }).filter(|(s, _)| *s > 0.05).collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    scored.into_iter().take(top_k).map(|(score, item)| json!({
        "score": (score * 1000.0).round() / 1000.0,
        "entryId": item["entryId"], "type": item["type"], "slug": item["slug"],
        "locale": item["locale"], "title": item["title"], "text": item["text"],
        "url": format!("/{}/{}", item["type"].as_str().unwrap_or(""),
                       item["slug"].as_str().unwrap_or("")),
    })).collect()
}


/* ---- SMTP 邮件 ---- */

pub struct SmtpConfig {
    host: String, port: u16, user: String, pass: String,
    from: String, tls: String, // starttls | tls | none
}
pub fn smtp_config() -> Option<SmtpConfig> {
    let host = std::env::var("CMS_SMTP_HOST").ok()?;
    let tls = std::env::var("CMS_SMTP_TLS").unwrap_or_else(|_| "starttls".to_string());
    let port = std::env::var("CMS_SMTP_PORT").ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(if tls == "tls" { 465 } else { 587 });
    Some(SmtpConfig {
        host, port,
        user: std::env::var("CMS_SMTP_USER").unwrap_or_default(),
        pass: std::env::var("CMS_SMTP_PASS").unwrap_or_default(),
        from: std::env::var("CMS_SMTP_FROM")
            .unwrap_or_else(|_| "no-reply@localhost".to_string()),
        tls,
    })
}

fn b64_encode(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.len();
        let v = chunk.iter().fold(0u32, |a, b| (a << 8) | *b as u32) << (8 * (3 - n));
        for i in 0..4 {
            out.push(if i <= n { T[(v >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

async fn smtp_read<S>(stream: &mut S) -> Result<String, String>
where S: tokio::io::AsyncRead + Unpin {
    use tokio::io::AsyncReadExt;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 1024];
    loop {
        let n = tokio::time::timeout(std::time::Duration::from_secs(15),
            stream.read(&mut tmp)).await
            .map_err(|_| "SMTP 读取超时".to_string())?
            .map_err(|e| e.to_string())?;
        if n == 0 { break; }
        buf.extend_from_slice(&tmp[..n]);
        let text = String::from_utf8_lossy(&buf);
        // 多行响应以 "250 " 结尾（第四字符为空格）
        if text.lines().last().map(|l| l.len() >= 4 && l.as_bytes()[3] == b' ')
            .unwrap_or(false) && text.ends_with('\n')
        {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&buf).to_string())
}

async fn smtp_cmd<S>(stream: &mut S, cmd: &str, expect: &str) -> Result<String, String>
where S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin {
    use tokio::io::AsyncWriteExt;
    stream.write_all(format!("{cmd}\r\n").as_bytes()).await
        .map_err(|e| e.to_string())?;
    let resp = smtp_read(stream).await?;
    if resp.starts_with(expect) {
        Ok(resp)
    } else {
        Err(format!("SMTP 期望 {expect}，收到：{}", resp.trim()))
    }
}

async fn smtp_session<S>(stream: &mut S, cfg: &SmtpConfig, to: &str,
                         subject: &str, body: &str) -> Result<(), String>
where S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin {
    smtp_cmd(stream, "EHLO lumen-cms", "250").await?;
    if !cfg.user.is_empty() {
        smtp_cmd(stream, "AUTH LOGIN", "334").await?;
        smtp_cmd(stream, &b64_encode(cfg.user.as_bytes()), "334").await?;
        smtp_cmd(stream, &b64_encode(cfg.pass.as_bytes()), "235").await?;
    }
    smtp_cmd(stream, &format!("MAIL FROM:<{}>", cfg.from), "250").await?;
    smtp_cmd(stream, &format!("RCPT TO:<{to}>"), "250").await?;
    smtp_cmd(stream, "DATA", "354").await?;
    let msg = format!(
        "From: Lumen CMS <{}>\r\nTo: <{to}>\r\nSubject: =?UTF-8?B?{}?=\r\n\
         MIME-Version: 1.0\r\nContent-Type: text/plain; charset=UTF-8\r\n\r\n{}\r\n.\r\n",
        cfg.from, b64_encode(subject.as_bytes()),
        body.replace('\n', "\r\n"));
    use tokio::io::AsyncWriteExt;
    stream.write_all(msg.as_bytes()).await.map_err(|e| e.to_string())?;
    let resp = smtp_read(stream).await?;
    if !resp.starts_with("250") {
        return Err(format!("SMTP DATA 失败：{}", resp.trim()));
    }
    let _ = smtp_cmd(stream, "QUIT", "221").await;
    Ok(())
}

pub async fn send_mail(to: &str, subject: &str, body: &str) -> Result<(), String> {
    let cfg = smtp_config().ok_or("SMTP 未配置（CMS_SMTP_HOST）")?;
    let tcp = tokio::net::TcpStream::connect((cfg.host.as_str(), cfg.port)).await
        .map_err(|e| format!("SMTP 连接失败：{e}"))?;
    if cfg.tls == "none" {
        let mut stream = tcp;
        let greeting = smtp_read(&mut stream).await?;
        if !greeting.starts_with("220") {
            return Err(format!("SMTP 问候异常：{}", greeting.trim()));
        }
        return smtp_session(&mut stream, &cfg, to, subject, body).await;
    }
    // TLS（隐式或 STARTTLS）
    let mut roots = tokio_rustls::rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[allow(deprecated)] // ring provider：SMTP TLS 足够，避免引入 aws-lc 构建依赖
    let client_config = tokio_rustls::rustls::ClientConfig::builder_with_provider(
            std::sync::Arc::new(tokio_rustls::rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let connector = tokio_rustls::TlsConnector::from(std::sync::Arc::new(client_config));
    let server_name = tokio_rustls::rustls::pki_types::ServerName::try_from(cfg.host.clone())
        .map_err(|e| e.to_string())?;
    if cfg.tls == "tls" {
        let mut stream = connector.connect(server_name, tcp).await
            .map_err(|e| format!("SMTP TLS 失败：{e}"))?;
        let greeting = smtp_read(&mut stream).await?;
        if !greeting.starts_with("220") {
            return Err(format!("SMTP 问候异常：{}", greeting.trim()));
        }
        smtp_session(&mut stream, &cfg, to, subject, body).await
    } else {
        let mut stream = tcp;
        let greeting = smtp_read(&mut stream).await?;
        if !greeting.starts_with("220") {
            return Err(format!("SMTP 问候异常：{}", greeting.trim()));
        }
        smtp_cmd(&mut stream, "EHLO lumen-cms", "250").await?;
        smtp_cmd(&mut stream, "STARTTLS", "220").await?;
        let mut tls_stream = connector.connect(server_name, stream).await
            .map_err(|e| format!("SMTP STARTTLS 失败：{e}"))?;
        smtp_session(&mut tls_stream, &cfg, to, subject, body).await
    }
}

/// 任务队列：持久化在 db.jobs，后台线程周期处理（webhook 重试等）。
pub fn enqueue_job(db: &mut Json, kind: &str, payload: Json, run_at: i64) {
    if db["jobs"].is_null() { db["jobs"] = json!([]); }
    let id = next_id(db);
    db["jobs"].as_array_mut().unwrap().push(json!({
        "id": id, "kind": kind, "payload": payload, "runAt": run_at,
        "attempts": 0, "status": "pending", "createdAt": now()}));
}

/// 处理到期任务；返回是否有变更（调用方负责落盘）。
pub fn process_due_jobs(db: &mut Json) -> bool {
    apply_schedules(db);
    if db["jobs"].is_null() { db["jobs"] = json!([]); }
    let t = now();
    let due: Vec<Json> = arr(db, "jobs").into_iter()
        .filter(|j| j["status"] == "pending" && j["runAt"].as_i64().unwrap_or(0) <= t)
        .collect();
    let mut changed = !due.is_empty();
    for job in due {
        let mut ok = true;
        let mut detail = String::new();
        if job["kind"] == "webhook.retry" {
            let url = job["payload"]["url"].as_str().unwrap_or("");
            let body = job["payload"]["body"].as_str().unwrap_or("");
            let (status, d) = http_post(url, body);
            ok = status == "delivered";
            detail = d;
            // 回写投递记录
            let did = next_id(db);
            if let Some(stored) = db["webhooks"].as_array_mut().unwrap()
                .iter_mut().find(|w| w["id"] == job["payload"]["webhookId"])
            {
                if stored["deliveries"].is_null() { stored["deliveries"] = json!([]); }
                stored["deliveries"].as_array_mut().unwrap().push(json!({
                    "id": did, "event": job["payload"]["event"], "status": status,
                    "detail": detail, "at": now(),
                    "attempts": job["attempts"].as_i64().unwrap_or(0) + 2,
                    "payload": job["payload"]["data"]}));
            }
        }
        if let Some(stored) = db["jobs"].as_array_mut().unwrap()
            .iter_mut().find(|j| j["id"] == job["id"])
        {
            let attempts = stored["attempts"].as_i64().unwrap_or(0) + 1;
            stored["attempts"] = json!(attempts);
            if ok {
                stored["status"] = json!("done");
            } else if attempts >= 5 {
                stored["status"] = json!("dead");
            } else {
                // 指数退避：1m / 5m / 25m / 2h
                let backoff = [60, 300, 1500, 7200][(attempts as usize - 1).min(3)];
                stored["runAt"] = json!(now() + backoff);
            }
            stored["lastDetail"] = json!(detail);
        }
        changed = true;
    }
    // 清理已完成任务（保留最近 100 条）
    if let Some(jobs) = db["jobs"].as_array_mut() {
        let done = jobs.iter().filter(|j| j["status"] == "done").count();
        if done > 100 {
            let mut kept_done = 0;
            jobs.retain(|j| {
                if j["status"] == "done" { kept_done += 1; kept_done > done - 100 } else { true }
            });
        }
    }
    changed
}

/// 定时发布/下线惰性生效（每次读前扫一遍）
fn apply_schedules(db: &mut Json) {
    let t = now();
    if let Some(entries) = db["entries"].as_array_mut() {
        for e in entries.iter_mut() {
            if e["status"] == "scheduled"
                && e["scheduledAt"].as_i64().map(|s| s <= t).unwrap_or(false)
            {
                e["status"] = json!("published");
                e["publishedData"] = e["draftData"].clone();
                e["publishedAt"] = json!(t);
            }
            if e["status"] == "published"
                && e["unpublishAt"].as_i64().map(|s| s <= t).unwrap_or(false)
            {
                e["status"] = json!("archived");
                e["unpublishAt"] = Json::Null;
            }
        }
    }
}

fn entry_view(e: &Json, pt: Option<&Json>) -> Json {
    let display_field = pt.map(|p| p["displayField"].as_str().unwrap_or("title")).unwrap_or("title");
    json!({
        "id": e["id"], "siteSlug": e["siteSlug"], "postType": e["postType"],
        "slug": e["slug"], "locale": e["locale"], "status": e["status"],
        "title": e["draftData"][display_field].as_str()
            .or_else(|| e["draftData"]["title"].as_str())
            .or_else(|| e["draftData"]["name"].as_str()).unwrap_or("(未命名)"),
        "draftData": e["draftData"], "publishedData": e["publishedData"],
        "hasUnpublishedChanges": e["publishedData"] != e["draftData"] && !e["publishedData"].is_null(),
        "version": e["version"], "etag": format!("\"v{}\"", e["version"].as_i64().unwrap_or(1)),
        "authorId": e["authorId"], "createdAt": e["createdAt"], "updatedAt": e["updatedAt"],
        "publishedAt": e["publishedAt"], "scheduledAt": e["scheduledAt"],
        "unpublishAt": e["unpublishAt"], "trashedAt": e["trashedAt"],
    })
}

fn delivery_view(e: &Json) -> Json {
    let mut out = e["publishedData"].as_object().cloned().unwrap_or_default();
    out.insert("id".into(), e["id"].clone());
    out.insert("slug".into(), e["slug"].clone());
    out.insert("locale".into(), e["locale"].clone());
    out.insert("postType".into(), e["postType"].clone());
    out.insert("publishedAt".into(), e["publishedAt"].clone());
    out.insert("updatedAt".into(), e["updatedAt"].clone());
    Json::Object(out)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn published_entries(db: &Json, site: &str) -> Vec<Json> {
    arr(db, "entries").into_iter()
        .filter(|e| e["siteSlug"] == site && e["status"] == "published" && !e["publishedData"].is_null())
        .collect()
}

fn artifact(db: &Json, site_slug: &str, name: &str) -> Option<(String, String)> {
    let site = site_of(db, site_slug)?;
    let vis = &site["visibility"];
    let base = site["baseUrl"].as_str().unwrap_or("").trim_end_matches('/');
    let entries = published_entries(db, site_slug);
    let url_of = |e: &Json| -> String {
        let pt = post_type(db, site_slug, e["postType"].as_str().unwrap_or(""));
        let tpl = pt.map(|p| p["urlTemplate"].as_str().unwrap_or("")).unwrap_or("");
        if tpl.is_empty() {
            format!("{base}/{}/{}", e["postType"].as_str().unwrap_or(""), e["slug"].as_str().unwrap_or(""))
        } else {
            format!("{base}{}", tpl.replace("{slug}", e["slug"].as_str().unwrap_or("")))
        }
    };
    match name {
        "robots.txt" => {
            let mut out = String::new();
            if !vis["allowIndexing"].as_bool().unwrap_or(true) {
                out.push_str("User-agent: *\nDisallow: /\n");
                return Some(("text/plain".into(), out));
            }
            out.push_str("User-agent: *\nAllow: /\n");
            for p in vis["robots"]["disallowPaths"].as_array().cloned().unwrap_or_default() {
                out.push_str(&format!("Disallow: {}\n", p.as_str().unwrap_or("")));
            }
            match vis["robots"]["crawlerPolicy"].as_str().unwrap_or("search_only") {
                "block_all" => {
                    for bot in ["GPTBot", "ClaudeBot", "CCBot", "Google-Extended", "PerplexityBot"] {
                        out.push_str(&format!("\nUser-agent: {bot}\nDisallow: /\n"));
                    }
                }
                "search_only" => {
                    for bot in ["GPTBot", "CCBot", "Google-Extended"] {
                        out.push_str(&format!("\nUser-agent: {bot}\nDisallow: /\n"));
                    }
                    out.push_str("\nUser-agent: OAI-SearchBot\nAllow: /\nUser-agent: PerplexityBot\nAllow: /\n");
                }
                _ => {}
            }
            if let Some(custom) = vis["robots"]["customRules"].as_str() {
                if !custom.is_empty() { out.push_str(&format!("\n{custom}\n")); }
            }
            out.push_str(&format!("\nSitemap: {base}/sitemap.xml\n"));
            Some(("text/plain".into(), out))
        }
        "sitemap.xml" => {
            let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
            for e in &entries {
                out.push_str(&format!("  <url><loc>{}</loc><changefreq>{}</changefreq><priority>{}</priority></url>\n",
                    xml_escape(&url_of(e)),
                    vis["sitemap"]["defaultChangeFreq"].as_str().unwrap_or("weekly"),
                    vis["sitemap"]["defaultPriority"].as_f64().unwrap_or(0.7)));
            }
            out.push_str("</urlset>\n");
            Some(("application/xml".into(), out))
        }
        "rss.xml" => {
            let title = vis["rss"]["title"].as_str().filter(|s| !s.is_empty())
                .unwrap_or(site["name"].as_str().unwrap_or(""));
            let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\"><channel><title>{}</title><link>{base}</link><description>{}</description>\n",
                xml_escape(title), xml_escape(vis["rss"]["description"].as_str().unwrap_or("")));
            for e in entries.iter().take(vis["rss"]["maxItems"].as_u64().unwrap_or(50) as usize) {
                let t = e["publishedData"]["title"].as_str().or(e["publishedData"]["name"].as_str()).unwrap_or("");
                let d = e["publishedData"]["summary"].as_str().unwrap_or("");
                out.push_str(&format!("<item><title>{}</title><link>{}</link><description>{}</description></item>\n",
                    xml_escape(t), xml_escape(&url_of(e)), xml_escape(d)));
            }
            out.push_str("</channel></rss>\n");
            Some(("application/rss+xml".into(), out))
        }
        "llms.txt" | "llms-full.txt" => {
            let full = name == "llms-full.txt";
            let mut out = format!("# {}\n\n", site["name"].as_str().unwrap_or(""));
            if let Some(s) = vis["llms"]["summary"].as_str().filter(|s| !s.is_empty()) {
                out.push_str(&format!("> {s}\n\n"));
            }
            if let Some(i) = site["instruction"].as_str().filter(|s| !s.is_empty()) {
                out.push_str(&format!("{i}\n\n"));
            }
            for pt in arr(db, "postTypes").iter().filter(|p| p["siteSlug"] == site_slug && p["kind"] == "collection") {
                out.push_str(&format!("## {}\n\n", pt["pluralName"].as_str().unwrap_or("")));
                for e in entries.iter().filter(|e| e["postType"] == pt["slug"]) {
                    let t = e["publishedData"]["title"].as_str().or(e["publishedData"]["name"].as_str()).unwrap_or("");
                    let d = e["publishedData"]["summary"].as_str().unwrap_or("");
                    out.push_str(&format!("- [{}]({}): {}\n", t, url_of(e), d));
                    if full {
                        if let Some(body) = e["publishedData"]["body"].as_str()
                            .or(e["publishedData"]["description"].as_str())
                        {
                            let plain: String = body.chars().filter(|c| *c != '<' && *c != '>').collect();
                            out.push_str(&format!("\n{}\n\n", plain.chars().take(2000).collect::<String>()));
                        }
                    }
                }
                out.push('\n');
            }
            Some(("text/plain".into(), out))
        }
        _ => None,
    }
}

fn instruction_coverage(db: &Json, site: &str) -> Json {
    let mut total = 0;
    let mut filled = 0;
    let mut missing: Vec<String> = Vec::new();
    let mut check = |label: String, v: &Json| {
        total += 1;
        if v.as_str().map(|s| !s.trim().is_empty()).unwrap_or(false) {
            filled += 1;
        } else {
            missing.push(label);
        }
    };
    if let Some(s) = site_of(db, site) {
        check("site.instruction".into(), &s["instruction"]);
    }
    for pt in arr(db, "postTypes").iter().filter(|p| p["siteSlug"] == site) {
        check(format!("{}.instruction", pt["slug"].as_str().unwrap_or("")), &pt["instruction"]);
        for f in pt["fields"].as_array().cloned().unwrap_or_default() {
            check(format!("{}.{}", pt["slug"].as_str().unwrap_or(""), f["key"].as_str().unwrap_or("")),
                  &f["instruction"]);
        }
    }
    for c in arr(db, "components").iter().filter(|c| c["siteSlug"] == site) {
        check(format!("component:{}", c["slug"].as_str().unwrap_or("")), &c["instruction"]);
    }
    json!({"total": total, "filled": filled,
           "ratio": if total > 0 { filled as f64 / total as f64 } else { 1.0 },
           "missing": missing.into_iter().take(30).collect::<Vec<_>>()})
}

/// 内置模板（参考 templates 仓库的 client 形态：schema + seed）
pub fn builtin_templates() -> Vec<Json> {
    vec![
        json!({"slug": "blog", "kind": "client", "name": "博客", "category": "blog",
            "summary": "文章 + 分类 + 作者的经典博客模型",
            "schema": {"components": [], "postTypes": [
                {"slug": "post", "singularName": "博文", "pluralName": "博文", "kind": "collection",
                 "instruction": "博客文章", "displayField": "title", "slugSourceField": "title",
                 "urlTemplate": "/blog/{slug}",
                 "capabilities": {"draft": true, "publish": true, "schedule": true, "delete": true, "localize": true},
                 "fields": [field("title","标题","string",true,""), field("slug","Slug","slug",false,""),
                            field("summary","摘要","text",false,""), field("body","正文","rich_html",false,""),
                            field("cover","封面","image",false,""), field("tags","标签","list",false,"")]},
                {"slug": "category", "singularName": "分类", "pluralName": "分类", "kind": "collection",
                 "instruction": "文章分类", "displayField": "name", "slugSourceField": "name",
                 "urlTemplate": "/category/{slug}",
                 "capabilities": {"draft": true, "publish": true, "schedule": false, "delete": true, "localize": false},
                 "fields": [field("name","名称","string",true,""), field("description","描述","text",false,"")]}
            ]},
            "seed": [{"postType": "post", "slug": "hello-world", "status": "published",
                      "data": {"title": "Hello World", "summary": "第一篇博文", "body": "<p>欢迎使用 Lumen CMS。</p>"}}]}),
        json!({"slug": "docs", "kind": "client", "name": "文档站", "category": "documentation",
            "summary": "文档章节 + 文档页，支持路径定 URL",
            "schema": {"components": [], "postTypes": [
                {"slug": "doc_section", "singularName": "章节", "pluralName": "章节", "kind": "collection",
                 "instruction": "文档分组", "displayField": "title", "slugSourceField": "title",
                 "urlTemplate": "",
                 "capabilities": {"draft": true, "publish": true, "schedule": false, "delete": true, "localize": false},
                 "fields": [field("title","标题","string",true,""), field("order","排序","number",false,"")]},
                {"slug": "doc_page", "singularName": "文档页", "pluralName": "文档页", "kind": "collection",
                 "instruction": "文档页面，path 决定 URL", "displayField": "title", "slugSourceField": "title",
                 "urlTemplate": "/docs/{slug}",
                 "capabilities": {"draft": true, "publish": true, "schedule": true, "delete": true, "localize": true},
                 "fields": [field("title","标题","string",true,""), field("path","路径","string",false,"如 guide/getting-started"),
                            field("body","正文","rich_html",false,"支持代码块与表格"),
                            field("section","所属章节","reference",false,"")]}
            ]},
            "seed": [{"postType": "doc_page", "slug": "getting-started", "status": "published",
                      "data": {"title": "快速开始", "path": "guide/getting-started", "body": "<p>五分钟上手。</p>"}}]}),
        json!({"slug": "hospitality", "kind": "client", "name": "酒店家具项目站", "category": "marketing",
            "summary": "项目案例 + 按空间产品目录 + 采购指南，面向酒店 FF&E / B2B 项目站",
            "schema": {"components": [], "postTypes": [
                {"slug": "project", "singularName": "项目案例", "pluralName": "项目案例", "kind": "collection",
                 "instruction": "已交付的酒店/商业项目案例", "displayField": "title", "slugSourceField": "title",
                 "urlTemplate": "/project/{slug}",
                 "capabilities": {"draft": true, "publish": true, "schedule": true, "delete": true, "localize": true},
                 "fields": [field("title","项目名","string",true,""), field("slug","Slug","slug",false,""),
                            field("brand","酒店品牌","string",false,""), field("city","城市/国家","string",false,""),
                            field("rooms","客房数","number",false,""), field("cover","封面","image",false,""),
                            field("summary","摘要","text",false,""), field("body","正文","rich_html",false,"")]},
                {"slug": "model", "singularName": "产品型号", "pluralName": "产品目录", "kind": "collection",
                 "instruction": "家具产品型号，按空间分类", "displayField": "title", "slugSourceField": "title",
                 "urlTemplate": "/model/{slug}",
                 "capabilities": {"draft": true, "publish": true, "schedule": true, "delete": true, "localize": true},
                 "fields": [field("title","型号名","string",true,""), field("slug","Slug","slug",false,""),
                            field("space","空间","select",false,"客房/大堂/餐厅/宴会/户外"),
                            field("material","材质","string",false,""), field("cover","图片","image",false,""),
                            field("summary","摘要","text",false,""), field("body","详情","rich_html",false,"")]},
                {"slug": "guide", "singularName": "采购指南", "pluralName": "采购指南", "kind": "collection",
                 "instruction": "FF&E 采购/合规指南文章", "displayField": "title", "slugSourceField": "title",
                 "urlTemplate": "/guide/{slug}",
                 "capabilities": {"draft": true, "publish": true, "schedule": true, "delete": true, "localize": true},
                 "fields": [field("title","标题","string",true,""), field("slug","Slug","slug",false,""),
                            field("summary","摘要","text",false,""), field("body","正文","rich_html",false,"")]}
            ]},
            "seed": [
                {"postType": "project", "slug": "demo-resort-hotel", "status": "published",
                 "data": {"title": "Demo Resort Hotel", "brand": "International Brand", "city": "Dubai, UAE",
                          "rooms": 320, "summary": "320 间客房与大堂家具整包交付（演示数据）。",
                          "body": "<p>演示案例：客房、大堂、餐厅家具按楼层分柜、按房号贴标交付。</p>"}},
                {"postType": "project", "slug": "demo-city-hotel", "status": "published",
                 "data": {"title": "Demo City Hotel", "brand": "Business Brand", "city": "Singapore",
                          "rooms": 180, "summary": "商务酒店翻新 PIP 快速交付（演示数据）。",
                          "body": "<p>演示案例：低 VOC 饰面与分层交付，缩短停业翻新周期。</p>"}},
                {"postType": "model", "slug": "lobby-lounge-chair", "status": "published",
                 "data": {"title": "Lobby Lounge Chair A1", "space": "大堂", "material": "实木 + 阻燃面料",
                          "summary": "大堂休闲椅（演示型号）。", "body": "<p>可定制面料与木色，支持品牌标准审批。</p>"}},
                {"postType": "model", "slug": "guestroom-bed", "status": "published",
                 "data": {"title": "Guestroom Bed B2", "space": "客房", "material": "板式 + 软包床头",
                          "summary": "客房床具（演示型号）。", "body": "<p>双单位图纸（英寸/毫米），1:1 样板间确认。</p>"}},
                {"postType": "guide", "slug": "ffe-procurement-guide", "status": "published",
                 "data": {"title": "FF&E 采购入门指南", "summary": "从 BOQ 清单到分柜交付的完整流程（演示文章）。",
                          "body": "<p>演示指南：清单报价、样板审批、生产质检、海运分柜与现场安装。</p>"}},
                {"postType": "project", "slug": "demo-beach-resort", "status": "published",
                 "data": {"title": "Demo Beach Resort", "brand": "Resort Brand", "city": "Maldives",
                          "rooms": 96, "summary": "海岛度假村户外与客房家具整包（演示数据）。",
                          "body": "<p>演示案例：防腐户外家具与客房固定家具同批交付，海运分柜按栋贴标。</p>"}},
                {"postType": "model", "slug": "restaurant-table-set", "status": "published",
                 "data": {"title": "Restaurant Table Set C3", "space": "餐厅", "material": "岩板 + 实木",
                          "summary": "全日餐厅桌椅组合（演示型号）。", "body": "<p>耐刮岩板台面，可按餐厅平面定制尺寸。</p>"}},
                {"postType": "model", "slug": "banquet-chair", "status": "published",
                 "data": {"title": "Banquet Chair D4", "space": "宴会", "material": "铝合金 + 阻燃面料",
                          "summary": "可叠放宴会椅（演示型号）。", "body": "<p>轻量铝架，叠放运输，面料可换品牌色。</p>"}},
                {"postType": "model", "slug": "poolside-lounger", "status": "published",
                 "data": {"title": "Poolside Lounger E5", "space": "户外", "material": "防腐柚木 + 特斯林",
                          "summary": "泳池躺椅（演示型号）。", "body": "<p>户外防腐处理，适合海岛与泳池环境。</p>"}},
                {"postType": "model", "slug": "guestroom-desk", "status": "published",
                 "data": {"title": "Guestroom Desk F6", "space": "客房", "material": "贴木皮 + 金属脚",
                          "summary": "客房书桌（演示型号）。", "body": "<p>集成走线与 USB 充电，可配同系列电视柜。</p>"}},
                {"postType": "guide", "slug": "boq-quote-checklist", "status": "published",
                 "data": {"title": "BOQ 报价清单怎么准备", "summary": "给工厂一份能快速报价的清单（演示文章）。",
                          "body": "<p>演示指南：房型数量、图纸版本、面料等级、交付港口与目标日期，齐了就能 48 小时出分项报价。</p>"}}
            ]}),
        json!({"slug": "foreign-trade", "kind": "client", "name": "外贸独立站", "category": "marketing",
            "summary": "产品目录 + 文章 + 询盘，面向 B2B 外贸",
            "schema": {"components": [], "postTypes": [
                {"slug": "inquiry", "singularName": "询盘", "pluralName": "询盘", "kind": "collection",
                 "instruction": "客户询盘记录", "displayField": "company", "slugSourceField": "company",
                 "urlTemplate": "",
                 "capabilities": {"draft": true, "publish": false, "schedule": false, "delete": true, "localize": false},
                 "fields": [field("company","公司","string",true,""), field("contact","联系人","string",false,""),
                            field("email","邮箱","string",false,""), field("country","国家","string",false,""),
                            field("message","需求","text",false,""), field("status","状态","select",false,"")]}
            ]},
            "seed": []}),
    ]
}

/// 安装内置模板（schema + seed，幂等：已存在的条目跳过），返回 seeded 条数
fn install_template(db: &mut Json, site_slug: &str, slug: &str, actor: &str) -> Option<usize> {
    let tpl = builtin_templates().into_iter().find(|t| t["slug"] == slug)?;
    apply_schema(db, site_slug, &tpl["schema"], actor);
    let mut seeded = 0;
    for seed in tpl["seed"].as_array().cloned().unwrap_or_default() {
        let exists = arr(db, "entries").iter().any(|e|
            e["siteSlug"] == site_slug && e["postType"] == seed["postType"]
            && e["slug"] == seed["slug"]);
        if !exists {
            let id = next_id(db);
            let status = seed["status"].as_str().unwrap_or("draft");
            db["entries"].as_array_mut().unwrap().push(json!({
                "id": id, "siteSlug": site_slug, "postType": seed["postType"],
                "slug": seed["slug"], "locale": "zh-CN", "status": status,
                "draftData": seed["data"],
                "publishedData": if status == "published" { seed["data"].clone() } else { Json::Null },
                "version": 1, "authorId": null, "createdAt": now(), "updatedAt": now(),
                "publishedAt": if status == "published" { json!(now()) } else { Json::Null },
                "scheduledAt": null, "unpublishAt": null, "trashedAt": null, "versions": []}));
            seeded += 1;
        }
    }
    audit(db, actor, "template.install", slug, "");
    Some(seeded)
}

fn apply_schema(db: &mut Json, site: &str, schema: &Json, actor: &str) -> Json {
    let mut created = Vec::new();
    let mut updated = Vec::new();
    for c in schema["components"].as_array().cloned().unwrap_or_default() {
        let slug = c["slug"].as_str().unwrap_or("").to_string();
        if slug.is_empty() { continue; }
        let exists = arr(db, "components").iter().any(|x| x["siteSlug"] == site && x["slug"] == slug);
        let mut comp = c.clone();
        comp["siteSlug"] = json!(site);
        if exists {
            if let Some(stored) = db["components"].as_array_mut().unwrap()
                .iter_mut().find(|x| x["siteSlug"] == site && x["slug"] == slug)
            {
                let id = stored["id"].clone();
                *stored = comp;
                stored["id"] = id;
            }
            updated.push(json!(format!("component:{slug}")));
        } else {
            comp["id"] = json!(next_id(db));
            db["components"].as_array_mut().unwrap().push(comp);
            created.push(json!(format!("component:{slug}")));
        }
    }
    for p in schema["postTypes"].as_array().cloned().unwrap_or_default() {
        let slug = p["slug"].as_str().unwrap_or("").to_string();
        if slug.is_empty() { continue; }
        let exists = arr(db, "postTypes").iter().any(|x| x["siteSlug"] == site && x["slug"] == slug);
        let mut pt = p.clone();
        pt["siteSlug"] = json!(site);
        if exists {
            if let Some(stored) = db["postTypes"].as_array_mut().unwrap()
                .iter_mut().find(|x| x["siteSlug"] == site && x["slug"] == slug)
            {
                let id = stored["id"].clone();
                *stored = pt;
                stored["id"] = id;
            }
            updated.push(json!(format!("postType:{slug}")));
        } else {
            pt["id"] = json!(next_id(db));
            db["postTypes"].as_array_mut().unwrap().push(pt);
            created.push(json!(format!("postType:{slug}")));
        }
    }
    audit(db, actor, "schema.apply", site, &format!("created={} updated={}", created.len(), updated.len()));
    json!({"created": created, "updated": updated})
}

fn codegen_ts(db: &Json, site: &str) -> String {
    let mut out = String::from("// 由 Lumen CMS schema 生成，请勿手改\n\n");
    let ts_type = |ty: &str| match ty {
        "number" => "number",
        "boolean" => "boolean",
        "list" => "unknown[]",
        "object" | "json" => "Record<string, unknown>",
        _ => "string",
    };
    for pt in arr(db, "postTypes").iter().filter(|p| p["siteSlug"] == site) {
        let name: String = pt["slug"].as_str().unwrap_or("")
            .split('_').map(|w| {
                let mut c = w.chars();
                match c.next() { Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(), None => String::new() }
            }).collect();
        out.push_str(&format!("export interface {name}Entry {{\n  id: number;\n  slug: string;\n  locale: string;\n"));
        for f in pt["fields"].as_array().cloned().unwrap_or_default() {
            let opt = if f["required"].as_bool().unwrap_or(false) { "" } else { "?" };
            let instr = f["instruction"].as_str().unwrap_or("");
            if !instr.is_empty() {
                out.push_str(&format!("  /** {} */\n", instr.replace("*/", "")));
            }
            out.push_str(&format!("  {}{}: {};\n", f["key"].as_str().unwrap_or(""),
                opt, ts_type(f["type"].as_str().unwrap_or("string"))));
        }
        out.push_str("}\n\n");
    }
    out
}

fn seg(path: &str) -> Vec<String> {
    path.trim_matches('/').split('/').filter(|s| !s.is_empty())
        .map(|s| s.replace("%20", " ")).collect()
}

pub async fn dispatch(
    cms: &Cms,
    method: &str,
    path: &str,
    query: &HashMap<String, String>,
    body: &Json,
    auth: &Auth,
    idem: Option<&str>,
) -> Resp {
    if let Some(err) = &auth.quota_error {
        cms.save();
        return fail(429, "quota_exceeded", err);
    }
    let resp = dispatch_inner(cms, method, path, query, body, auth, idem).await;
    cms.save();
    resp
}

async fn dispatch_inner(
    cms: &Cms,
    method: &str,
    path: &str,
    query: &HashMap<String, String>,
    body: &Json,
    auth: &Auth,
    idem: Option<&str>,
) -> Resp {
    let parts = seg(path);
    // 根级产物
    match path {
        "/sitemap.xml" | "/robots.txt" | "/rss.xml" | "/llms.txt" | "/llms-full.txt" => {
            let name = path.trim_start_matches('/');
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            apply_schedules(&mut db);
            return match artifact(&db, "default", name) {
                Some((ct, b)) => text_resp(&ct, b),
                None => fail(404, "not_found", "产物不存在"),
            };
        }
        "/.well-known/agent-cms.json" => {
            return ok(json!({
                "name": "Lumen CMS", "version": "0.2.0",
                "planes": {"delivery": "/delivery/v1", "agent": "/agent/v1",
                           "admin": "/admin-api/v1", "mcp": "/mcp"},
                "auth": "Bearer API key（public_read/agent_drafter/agent_publisher/schema_admin）",
                "llmsTxt": "/llms.txt", "prompt": "/agent/v1/prompt"
            }));
        }
        _ => {}
    }
    if parts.len() >= 2 && parts[0] == "delivery" {
        return delivery(cms, &parts[2..], query, auth);
    }
    if parts.len() >= 2 && parts[0] == "agent" {
        return agent(cms, method, &parts[2..], query, body, auth, idem).await;
    }
    if parts.len() >= 2 && parts[0] == "admin-api" {
        return admin(cms, method, &parts[2..], query, body, auth, idem).await;
    }
    fail(404, "not_found", "路由不存在")
}

fn delivery(cms: &Cms, parts: &[String], query: &HashMap<String, String>, _auth: &Auth) -> Resp {
    let mut db = cms.db.lock().unwrap();
    ensure_db(&mut db);
    apply_schedules(&mut db);
    let site_slug = query.get("site").cloned().unwrap_or_else(|| "default".into());
    let Some(site) = site_of(&db, &site_slug).cloned() else {
        return fail(404, "not_found", "站点不存在");
    };
    match parts {
        [] => ok(json!({"plane": "delivery", "site": site_slug})),
        [p] if p == "site" => ok(json!({
            "slug": site["slug"], "name": site["name"], "baseUrl": site["baseUrl"],
            "defaultLocale": site["defaultLocale"], "locales": site["locales"],
            "instruction": site["instruction"]})),
        [p] if p == "visibility" => ok(site["visibility"].clone()),
        [p] if p == "redirects" => ok(json!({"items": arr(&db, "redirects").into_iter()
            .filter(|r| r["siteSlug"] == site_slug).collect::<Vec<_>>()})),
        [p] if ["sitemap.xml", "robots.txt", "rss.xml", "llms.txt", "llms-full.txt"].contains(&p.as_str()) => {
            match artifact(&db, &site_slug, p) {
                Some((ct, b)) => text_resp(&ct, b),
                None => fail(404, "not_found", "产物不存在"),
            }
        }
        [p] if p == "sitemap.json" => {
            let items: Vec<Json> = published_entries(&db, &site_slug).iter()
                .map(|e| json!({"postType": e["postType"], "slug": e["slug"],
                                 "updatedAt": e["updatedAt"]})).collect();
            ok(json!({"items": items}))
        }
        [p, slug] if p == "singletons" => {
            match arr(&db, "entries").iter()
                .find(|e| e["siteSlug"] == site_slug && e["postType"] == *slug
                    && e["status"] == "published")
            {
                Some(e) => ok(delivery_view(e)),
                None => fail(404, "not_found", "单例不存在或未发布"),
            }
        }
        [p, id] if p == "media" => {
            match arr(&db, "media").iter().find(|m| m["id"].to_string() == *id) {
                Some(m) => ok(json!({"id": m["id"], "filename": m["filename"],
                    "mimeType": m["mimeType"], "url": m["url"], "dataUrl": m["dataUrl"],
                    "alt": m["alt"], "caption": m["caption"], "focalPoint": m["focalPoint"]})),
                None => fail(404, "not_found", "媒体不存在"),
            }
        }
        [pt] => {
            if post_type(&db, &site_slug, pt).is_none() {
                return fail(404, "not_found", "内容类型不存在");
            }
            let limit: usize = query.get("limit").and_then(|s| s.parse().ok()).unwrap_or(20).min(100);
            let locale = query.get("locale").cloned();
            let mut items: Vec<Json> = published_entries(&db, &site_slug).into_iter()
                .filter(|e| e["postType"] == *pt)
                .filter(|e| locale.is_none() || e["locale"].as_str() == locale.as_deref())
                .collect();
            if query.get("sort").map(|s| s.as_str()) == Some("-publishedAt") {
                items.sort_by_key(|e| -e["publishedAt"].as_i64().unwrap_or(0));
            }
            let total = items.len();
            ok(json!({"items": items.into_iter().take(limit).map(|e| delivery_view(&e)).collect::<Vec<_>>(),
                      "total": total}))
        }
        [pt, id_or_slug] => {
            match published_entries(&db, &site_slug).iter()
                .find(|e| e["postType"] == *pt
                    && (e["slug"].as_str() == Some(id_or_slug.as_str())
                        || e["id"].to_string() == *id_or_slug))
            {
                Some(e) => ok(delivery_view(e)),
                None => fail(404, "not_found", "条目不存在或未发布"),
            }
        }
        _ => fail(404, "not_found", "路由不存在"),
    }
}

async fn agent(
    cms: &Cms, method: &str, parts: &[String],
    query: &HashMap<String, String>, body: &Json, auth: &Auth, idem: Option<&str>,
) -> Resp {
    if parts == ["health"] {
        return ok(json!({"ok": true, "plane": "agent"}));
    }
    if auth.api_key.is_none() && auth.user.is_none() {
        return fail(401, "unauthorized", "Agent 平面需要 API key");
    }
    let site_slug = auth.api_key.as_ref()
        .and_then(|k| k["siteSlug"].as_str().map(|s| s.to_string()))
        .unwrap_or_else(|| "default".into());
    if method != "GET" {
        let paused = {
            let db = cms.db.lock().unwrap();
            site_of(&db, &site_slug).map(|s| s["agentWritesPaused"].as_bool().unwrap_or(false))
                .unwrap_or(false)
        };
        if paused {
            return fail(423, "agent_writes_paused", "站点已暂停 agent 写入（熔断）");
        }
    }
    // 映射到 admin 处理器：agent 路径补上 sites/{site}
    let mut mapped: Vec<String> = vec!["sites".into(), site_slug.clone()];
    match parts {
        [p] if p == "prompt" => {
            let db = cms.db.lock().unwrap();
            let site = site_of(&db, &site_slug).cloned().unwrap_or(Json::Null);
            let mut out = format!("# {} 内容编辑指南\n\n{}\n\n", site["name"].as_str().unwrap_or(""),
                site["instruction"].as_str().unwrap_or(""));
            for pt in arr(&db, "postTypes").iter().filter(|p| p["siteSlug"] == site_slug) {
                out.push_str(&format!("## {} ({})\n{}\n", pt["pluralName"].as_str().unwrap_or(""),
                    pt["slug"].as_str().unwrap_or(""), pt["instruction"].as_str().unwrap_or("")));
                for f in pt["fields"].as_array().cloned().unwrap_or_default() {
                    out.push_str(&format!("- `{}` {} ({}){}\n", f["key"].as_str().unwrap_or(""),
                        f["label"].as_str().unwrap_or(""), f["type"].as_str().unwrap_or(""),
                        f["instruction"].as_str().filter(|s| !s.is_empty())
                            .map(|s| format!("：{s}")).unwrap_or_default()));
                }
                out.push('\n');
            }
            return text_resp("text/markdown", out);
        }
        [p] if p == "schema" => mapped.push("schema".into()),
        [p, rest @ ..] if p == "schema" => {
            // schema/components | schema/post-types[/{slug}]
            mapped.extend(rest.iter().cloned());
        }
        [p] if p == "site" => {
            return admin(cms, method, &["sites".into(), site_slug], query, body, auth, idem).await;
        }
        _ => mapped.extend(parts.iter().cloned()),
    }
    admin(cms, method, &mapped, query, body, auth, idem).await
}

async fn admin(
    cms: &Cms, method: &str, parts: &[String],
    query: &HashMap<String, String>, body: &Json, auth: &Auth, idem: Option<&str>,
) -> Resp {
    // ---- 认证（公开）----
    match (method, parts) {
        ("GET", [p, s]) if p == "auth" && s == "status" => {
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            return ok(json!({"setupRequired": arr(&db, "users").is_empty(),
                             "authenticated": auth.user.is_some(),
                             "user": auth.user.as_ref().map(public_user)}));
        }
        ("POST", [p, s]) if p == "auth" && s == "setup" => {
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            if !arr(&db, "users").is_empty() {
                return fail(409, "already_setup", "已初始化，请直接登录");
            }
            if let Ok(token) = std::env::var("CMS_SETUP_TOKEN") {
                if body["setupToken"].as_str() != Some(token.as_str()) {
                    return fail(403, "bad_setup_token", "setup token 不正确");
                }
            }
            let email = body["email"].as_str().unwrap_or("").trim().to_string();
            let password = body["password"].as_str().unwrap_or("");
            if !email.contains('@') || password.len() < 8 {
                return fail(422, "validation_failed", "邮箱无效或密码少于 8 位");
            }
            let salt = rand_hex(16);
            let uid = next_id(&mut db);
            let user = json!({"id": uid, "email": email,
                "displayName": body["displayName"].as_str().unwrap_or("Owner"),
                "role": "owner", "status": "active", "salt": salt,
                "passwordHash": hash_password(&salt, password),
                "allowedPostTypes": [], "bio": "", "title": "",
                "timezone": "Asia/Shanghai", "locale": "zh-CN", "createdAt": now()});
            db["users"].as_array_mut().unwrap().push(user.clone());
            let token = rand_hex(32);
            db["sessions"].as_array_mut().unwrap().push(json!({
                "tokenHash": sha256_hex(&token), "userId": uid,
                "createdAt": now(), "expiresAt": now() + 7 * 86400}));
            audit(&mut db, &format!("user:{email}"), "auth.setup", "organization", "创建 owner");
            return created(json!({"token": token, "user": public_user(&user)}));
        }
        ("GET", [p, s]) if p == "auth" && s == "methods" => {
            return ok(json!({"password": true, "passkey": true,
                             "oidc": oidc_config().is_some()}));
        }
        ("POST", [p, s, t]) if p == "auth" && s == "passkey" && t == "register-options" => {
            let Some(user) = &auth.user else {
                return fail(401, "unauthorized", "请先登录");
            };
            if user["id"].as_i64() == Some(0) {
                return fail(403, "forbidden", "演示用户不能注册 Passkey，请用真实账号登录");
            }
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            let (cid, challenge) = new_challenge(&mut db, "register", user["id"].clone());
            let existing: Vec<Json> = arr(&db, "users").into_iter()
                .find(|u| u["id"] == user["id"])
                .and_then(|u| u["passkeys"].as_array().cloned()).unwrap_or_default()
                .iter().map(|k| json!({"type": "public-key", "id": k["credId"]})).collect();
            return ok(json!({"challengeId": cid, "options": {
                "challenge": challenge,
                "rp": {"id": rp_id(), "name": "Lumen CMS"},
                "user": {"id": b64url_encode(user["id"].to_string().as_bytes()),
                         "name": user["email"], "displayName": user["displayName"]},
                "pubKeyCredParams": [{"type": "public-key", "alg": -7}],
                "authenticatorSelection": {"residentKey": "preferred",
                                           "userVerification": "preferred"},
                "attestation": "none", "excludeCredentials": existing,
                "timeout": 120000}}));
        }
        ("POST", [p, s, t]) if p == "auth" && s == "passkey" && t == "register" => {
            let Some(user) = &auth.user else {
                return fail(401, "unauthorized", "请先登录");
            };
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            let Some(ch) = take_challenge(&mut db,
                body["challengeId"].as_str().unwrap_or(""), "register") else {
                return fail(400, "bad_challenge", "挑战已过期，请重试");
            };
            if ch["userId"] != user["id"] {
                return fail(403, "forbidden", "挑战与当前用户不匹配");
            }
            let cred = &body["credential"];
            let client_data = b64url_decode(
                cred["response"]["clientDataJSON"].as_str().unwrap_or(""))
                .unwrap_or_default();
            if !check_client_data(&client_data, "webauthn.create",
                                  ch["challenge"].as_str().unwrap_or("")) {
                return fail(400, "bad_client_data", "clientData 校验失败");
            }
            let att = b64url_decode(
                cred["response"]["attestationObject"].as_str().unwrap_or(""))
                .unwrap_or_default();
            let mut pos = 0;
            let Some(parsed) = cbor_parse(&att, &mut pos) else {
                return fail(400, "bad_attestation", "attestation 解析失败");
            };
            let Some(auth_data) = parsed.get_text("authData")
                .and_then(|v| v.as_bytes()).map(|b| b.to_vec()) else {
                return fail(400, "bad_attestation", "缺少 authData");
            };
            if auth_data.len() < 55 {
                return fail(400, "bad_attestation", "authData 过短");
            }
            // rpIdHash 校验
            let expect_hash = hex_decode(&sha256_hex(&rp_id())).unwrap();
            if auth_data[..32] != expect_hash[..] {
                return fail(400, "bad_rp", "rpIdHash 不匹配");
            }
            let flags = auth_data[32];
            if flags & 0x01 == 0 || flags & 0x40 == 0 {
                return fail(400, "bad_flags", "缺少 UP/AT 标志");
            }
            let cred_len = u16::from_be_bytes([auth_data[53], auth_data[54]]) as usize;
            if auth_data.len() < 55 + cred_len {
                return fail(400, "bad_attestation", "credentialId 截断");
            }
            let cred_id = b64url_encode(&auth_data[55..55 + cred_len]);
            let mut kpos = 55 + cred_len;
            let Some(cose) = cbor_parse(&auth_data, &mut kpos) else {
                return fail(400, "bad_attestation", "COSE 公钥解析失败");
            };
            // ES256: kty=2, alg=-7, crv=1, x=-2, y=-3
            let (Some(x), Some(y)) = (cose.get(-2).and_then(|v| v.as_bytes()),
                                      cose.get(-3).and_then(|v| v.as_bytes())) else {
                return fail(400, "unsupported_key", "仅支持 ES256 Passkey");
            };
            if x.len() != 32 || y.len() != 32 {
                return fail(400, "unsupported_key", "公钥坐标长度不正确");
            }
            let sign_count = u32::from_be_bytes(
                auth_data[33..37].try_into().unwrap()) as i64;
            let name = body["name"].as_str().unwrap_or("Passkey").to_string();
            let uid = user["id"].clone();
            if let Some(stored) = db["users"].as_array_mut().unwrap()
                .iter_mut().find(|u| u["id"] == uid)
            {
                if !stored["passkeys"].is_array() { stored["passkeys"] = json!([]); }
                let list = stored["passkeys"].as_array_mut().unwrap();
                list.retain(|k| k["credId"] != cred_id);
                list.push(json!({"credId": cred_id, "x": hex_encode(x),
                    "y": hex_encode(y), "signCount": sign_count,
                    "name": name, "createdAt": now()}));
            }
            audit(&mut db, &auth.actor, "auth.passkey.register", "passkey", &name);
            return ok(json!({"ok": true, "credId": cred_id}));
        }
        ("POST", [p, s, t]) if p == "auth" && s == "passkey" && t == "login-options" => {
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            let email = body["email"].as_str().unwrap_or("");
            let allow: Vec<Json> = arr(&db, "users").into_iter()
                .find(|u| u["email"] == email && u["status"] == "active")
                .and_then(|u| u["passkeys"].as_array().cloned()).unwrap_or_default()
                .iter().map(|k| json!({"type": "public-key", "id": k["credId"]})).collect();
            let (cid, challenge) = new_challenge(&mut db, "login", Json::Null);
            return ok(json!({"challengeId": cid, "options": {
                "challenge": challenge, "rpId": rp_id(),
                "allowCredentials": allow, "userVerification": "preferred",
                "timeout": 120000}}));
        }
        ("POST", [p, s, t]) if p == "auth" && s == "passkey" && t == "login" => {
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            let Some(ch) = take_challenge(&mut db,
                body["challengeId"].as_str().unwrap_or(""), "login") else {
                return fail(400, "bad_challenge", "挑战已过期，请重试");
            };
            let cred = &body["credential"];
            let cred_id = cred["id"].as_str().unwrap_or("").to_string();
            let client_data = b64url_decode(
                cred["response"]["clientDataJSON"].as_str().unwrap_or(""))
                .unwrap_or_default();
            if !check_client_data(&client_data, "webauthn.get",
                                  ch["challenge"].as_str().unwrap_or("")) {
                return fail(400, "bad_client_data", "clientData 校验失败");
            }
            let auth_data = b64url_decode(
                cred["response"]["authenticatorData"].as_str().unwrap_or(""))
                .unwrap_or_default();
            let signature = b64url_decode(
                cred["response"]["signature"].as_str().unwrap_or(""))
                .unwrap_or_default();
            if auth_data.len() < 37 {
                return fail(400, "bad_assertion", "authenticatorData 过短");
            }
            let expect_hash = hex_decode(&sha256_hex(&rp_id())).unwrap();
            if auth_data[..32] != expect_hash[..] || auth_data[32] & 0x01 == 0 {
                return fail(400, "bad_assertion", "rpIdHash/UP 校验失败");
            }
            // 按 credId 找用户与公钥
            let found = arr(&db, "users").into_iter()
                .filter(|u| u["status"] == "active")
                .find_map(|u| {
                    u["passkeys"].as_array().cloned().unwrap_or_default().into_iter()
                        .find(|k| k["credId"] == cred_id)
                        .map(|k| (u.clone(), k))
                });
            let Some((user, key)) = found else {
                return fail(401, "unknown_credential", "该 Passkey 未注册");
            };
            let mut pubkey = vec![0x04u8];
            pubkey.extend(hex_decode(key["x"].as_str().unwrap_or("")).unwrap_or_default());
            pubkey.extend(hex_decode(key["y"].as_str().unwrap_or("")).unwrap_or_default());
            let client_hash = hex_decode(
                &sha256_hex(std::str::from_utf8(&client_data).unwrap_or(""))).unwrap();
            let mut signed = auth_data.clone();
            signed.extend(client_hash);
            let verified = ring::signature::UnparsedPublicKey::new(
                &ring::signature::ECDSA_P256_SHA256_ASN1, &pubkey)
                .verify(&signed, &signature).is_ok();
            if !verified {
                audit(&mut db, &format!("user:{}", user["email"]),
                      "auth.passkey.failed", "session", "");
                return fail(401, "bad_signature", "Passkey 签名验证失败");
            }
            // signCount 防克隆（两者都为 0 时跳过，平台型 Passkey 常见）
            let new_count = u32::from_be_bytes(
                auth_data[33..37].try_into().unwrap()) as i64;
            let old_count = key["signCount"].as_i64().unwrap_or(0);
            if new_count != 0 && old_count != 0 && new_count <= old_count {
                return fail(401, "cloned_authenticator", "签名计数异常，可能存在克隆凭据");
            }
            if let Some(stored) = db["users"].as_array_mut().unwrap()
                .iter_mut().find(|u| u["id"] == user["id"])
            {
                if let Some(k) = stored["passkeys"].as_array_mut()
                    .and_then(|l| l.iter_mut().find(|k| k["credId"] == cred_id))
                {
                    k["signCount"] = json!(new_count);
                    k["lastUsedAt"] = json!(now());
                }
            }
            audit(&mut db, &format!("user:{}", user["email"]),
                  "auth.passkey.login", "session", "");
            return ok(make_session(&mut db, &user));
        }
        ("GET", [p, s, t]) if p == "auth" && s == "oidc" && t == "login" => {
            let Some((issuer, client_id, _secret, redirect)) = oidc_config() else {
                return fail(404, "oidc_disabled", "OIDC 未配置（CMS_OIDC_*）");
            };
            let disc: Json = match reqwest::get(
                format!("{issuer}/.well-known/openid-configuration")).await {
                Ok(r) => r.json().await.unwrap_or(json!({})),
                Err(e) => return fail(502, "oidc_discovery", &e.to_string()),
            };
            let auth_ep = disc["authorization_endpoint"].as_str().unwrap_or("").to_string();
            if auth_ep.is_empty() {
                return fail(502, "oidc_discovery", "发现文档缺少 authorization_endpoint");
            }
            let state = rand_hex(16);
            let nonce = rand_hex(16);
            let verifier = b64url_encode(&hex_decode(&rand_hex(32)).unwrap());
            let challenge = b64url_encode(
                &hex_decode(&sha256_hex(&verifier)).unwrap());
            {
                let mut db = cms.db.lock().unwrap();
                ensure_db(&mut db);
                if db["settings"].is_null() { db["settings"] = json!({}); }
                if !db["settings"]["oidcStates"].is_array() {
                    db["settings"]["oidcStates"] = json!([]);
                }
                let list = db["settings"]["oidcStates"].as_array_mut().unwrap();
                list.retain(|c| c["expiresAt"].as_i64().unwrap_or(0) > now());
                list.push(json!({"state": state, "nonce": nonce,
                    "verifier": verifier, "expiresAt": now() + 600}));
            }
            let url = format!("{auth_ep}?response_type=code&client_id={client_id}&redirect_uri={}&scope=openid%20email%20profile&state={state}&nonce={nonce}&code_challenge={challenge}&code_challenge_method=S256", urlencode(&redirect));
            return ok(json!({"url": url}));
        }
        ("POST", [p, s, t]) if p == "auth" && s == "oidc" && t == "callback" => {
            let Some((issuer, client_id, secret, redirect)) = oidc_config() else {
                return fail(404, "oidc_disabled", "OIDC 未配置");
            };
            let code = body["code"].as_str().unwrap_or("").to_string();
            let state = body["state"].as_str().unwrap_or("").to_string();
            let saved = {
                let mut db = cms.db.lock().unwrap();
                ensure_db(&mut db);
                let list = db["settings"]["oidcStates"].as_array_mut()
                    .map(|l| l.clone()).unwrap_or_default();
                let found = list.iter().find(|c| c["state"] == state
                    && c["expiresAt"].as_i64().unwrap_or(0) > now()).cloned();
                if let Some(l) = db["settings"]["oidcStates"].as_array_mut() {
                    l.retain(|c| c["state"] != state);
                }
                found
            };
            let Some(saved) = saved else {
                return fail(400, "bad_state", "state 无效或已过期");
            };
            let disc: Json = match reqwest::get(
                format!("{issuer}/.well-known/openid-configuration")).await {
                Ok(r) => r.json().await.unwrap_or(json!({})),
                Err(e) => return fail(502, "oidc_discovery", &e.to_string()),
            };
            let token_ep = disc["token_endpoint"].as_str().unwrap_or("").to_string();
            let jwks_uri = disc["jwks_uri"].as_str().unwrap_or("").to_string();
            let client = reqwest::Client::new();
            let mut form = vec![
                ("grant_type", "authorization_code".to_string()),
                ("code", code), ("redirect_uri", redirect),
                ("client_id", client_id.clone()),
                ("code_verifier", saved["verifier"].as_str().unwrap_or("").to_string()),
            ];
            if !secret.is_empty() {
                form.push(("client_secret", secret));
            }
            let tokens: Json = match client.post(&token_ep).form(&form).send().await {
                Ok(r) => r.json().await.unwrap_or(json!({})),
                Err(e) => return fail(502, "oidc_token", &e.to_string()),
            };
            let id_token = tokens["id_token"].as_str().unwrap_or("").to_string();
            if id_token.is_empty() {
                return fail(401, "oidc_token", "令牌交换失败");
            }
            // 验 id_token（RS256 + JWKS）
            let parts: Vec<&str> = id_token.split('.').collect();
            if parts.len() != 3 {
                return fail(401, "bad_id_token", "id_token 格式错误");
            }
            let header: Json = b64url_decode(parts[0])
                .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
            let claims: Json = b64url_decode(parts[1])
                .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
            let jwks: Json = match reqwest::get(&jwks_uri).await {
                Ok(r) => r.json().await.unwrap_or(json!({})),
                Err(e) => return fail(502, "oidc_jwks", &e.to_string()),
            };
            let jwk = jwks["keys"].as_array().cloned().unwrap_or_default().into_iter()
                .find(|k| k["kid"] == header["kid"] && k["kty"] == "RSA");
            let Some(jwk) = jwk else {
                return fail(401, "bad_id_token", "找不到匹配的 JWKS 密钥");
            };
            let n = b64url_decode(jwk["n"].as_str().unwrap_or("")).unwrap_or_default();
            let e = b64url_decode(jwk["e"].as_str().unwrap_or("")).unwrap_or_default();
            let sig = b64url_decode(parts[2]).unwrap_or_default();
            let signing_input = format!("{}.{}", parts[0], parts[1]);
            let verified = ring::signature::RsaPublicKeyComponents { n: &n, e: &e }
                .verify(&ring::signature::RSA_PKCS1_2048_8192_SHA256,
                        signing_input.as_bytes(), &sig).is_ok();
            if !verified
                || claims["iss"].as_str().unwrap_or("").trim_end_matches('/') != issuer
                || claims["aud"] != client_id
                || claims["exp"].as_i64().unwrap_or(0) <= now()
                || claims["nonce"] != saved["nonce"]
            {
                return fail(401, "bad_id_token", "id_token 校验失败");
            }
            let email = claims["email"].as_str().unwrap_or("").to_string();
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            let user = arr(&db, "users").into_iter()
                .find(|u| u["email"] == email && u["status"] == "active");
            let Some(user) = user else {
                return fail(403, "no_account",
                    "该邮箱没有本站账号，请先由管理员邀请");
            };
            audit(&mut db, &format!("user:{email}"), "auth.oidc.login", "session", &issuer);
            return ok(make_session(&mut db, &user));
        }
        ("POST", [p, s]) if p == "auth" && s == "login" => {
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            let email = body["email"].as_str().unwrap_or("");
            let password = body["password"].as_str().unwrap_or("");
            let user = arr(&db, "users").into_iter()
                .find(|u| u["email"] == email && u["status"] == "active");
            // 登录限流：连续失败 5 次锁定 15 分钟（按账号，持久化在用户记录）
            if let Some(u) = &user {
                if u["lockedUntil"].as_i64().unwrap_or(0) > now() {
                    return fail(429, "locked", "失败次数过多，账号已临时锁定，请稍后再试");
                }
            }
            match user {
                Some(u) if verify_password(&u, password) => {
                    if let Some(stored) = db["users"].as_array_mut().unwrap()
                        .iter_mut().find(|x| x["id"] == u["id"])
                    {
                        stored["failedLogins"] = json!(0);
                        stored["lockedUntil"] = json!(0);
                        if password_needs_rehash(&u) {
                            stored["passwordHash"] = json!(hash_password("", password));
                            stored["salt"] = json!("");
                        }
                    }
                    if u["totpEnabled"].as_bool().unwrap_or(false) {
                        let mfa_token = rand_hex(24);
                        if let Some(stored) = db["users"].as_array_mut().unwrap()
                            .iter_mut().find(|x| x["id"] == u["id"])
                        {
                            stored["mfaTokenHash"] = json!(sha256_hex(&mfa_token));
                            stored["mfaExpiresAt"] = json!(now() + 300);
                            stored["mfaAttempts"] = json!(0);
                        }
                        return ok(json!({"mfaRequired": true, "mfaToken": mfa_token}));
                    }
                    let token = rand_hex(32);
                    db["sessions"].as_array_mut().unwrap().push(json!({
                        "tokenHash": sha256_hex(&token), "userId": u["id"],
                        "createdAt": now(), "expiresAt": now() + 7 * 86400}));
                    audit(&mut db, &format!("user:{email}"), "auth.login", "session", "");
                    return ok(json!({"token": token, "user": public_user(&u)}));
                }
                Some(u) => {
                    if let Some(stored) = db["users"].as_array_mut().unwrap()
                        .iter_mut().find(|x| x["id"] == u["id"])
                    {
                        let fails = stored["failedLogins"].as_i64().unwrap_or(0) + 1;
                        stored["failedLogins"] = json!(fails);
                        if fails >= 5 {
                            stored["lockedUntil"] = json!(now() + 900);
                            stored["failedLogins"] = json!(0);
                        }
                    }
                    audit(&mut db, &format!("user:{email}"), "auth.login_failed", "session", "");
                    return fail(401, "bad_credentials", "邮箱或密码不正确");
                }
                _ => return fail(401, "bad_credentials", "邮箱或密码不正确"),
            }
        }
        ("POST", [p, s]) if p == "auth" && s == "mfa" => {
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            let hash = sha256_hex(body["mfaToken"].as_str().unwrap_or(""));
            let code = body["code"].as_str().unwrap_or("").trim().to_string();
            let user = arr(&db, "users").into_iter().find(|u|
                u["mfaTokenHash"] == hash
                && u["mfaExpiresAt"].as_i64().unwrap_or(0) > now()
                && u["status"] == "active");
            let Some(u) = user else {
                return fail(401, "mfa_expired", "验证已过期，请重新登录");
            };
            let secret = u["totpSecret"].as_str().unwrap_or("");
            let recovery_ok = u["recoveryCodeHashes"].as_array()
                .map(|hs| hs.iter().any(|h| h == &sha256_hex(&code))).unwrap_or(false);
            // 防重放：同一时间步的验证码只能用一次
            let matched = totp_match(secret, &code)
                .filter(|c| *c > u["totpLastCounter"].as_i64().unwrap_or(0));
            if matched.is_none() && !recovery_ok {
                // 限流：单个临时令牌最多试 5 次；累计失败 15 次锁账号 15 分钟，
                // 防止拿着密码反复换令牌爆破 6 位验证码
                let mut locked = false;
                if let Some(stored) = db["users"].as_array_mut().unwrap()
                    .iter_mut().find(|x| x["id"] == u["id"])
                {
                    let attempts = stored["mfaAttempts"].as_i64().unwrap_or(0) + 1;
                    stored["mfaAttempts"] = json!(attempts);
                    let fails = stored["mfaFailures"].as_i64().unwrap_or(0) + 1;
                    stored["mfaFailures"] = json!(fails);
                    if attempts >= 5 {
                        stored["mfaTokenHash"] = Json::Null;
                        stored["mfaExpiresAt"] = json!(0);
                    }
                    if fails >= 15 {
                        stored["lockedUntil"] = json!(now() + 900);
                        stored["mfaFailures"] = json!(0);
                        locked = true;
                    }
                }
                audit(&mut db, &format!("user:{}", u["email"].as_str().unwrap_or("")),
                      "auth.mfa_failed", "session", "");
                if locked {
                    return fail(429, "locked", "验证码失败次数过多，账号已临时锁定，请稍后再试");
                }
                return fail(401, "bad_code", "验证码不正确");
            }
            if let Some(stored) = db["users"].as_array_mut().unwrap()
                .iter_mut().find(|x| x["id"] == u["id"])
            {
                stored["mfaTokenHash"] = Json::Null;
                stored["mfaExpiresAt"] = json!(0);
                stored["mfaAttempts"] = json!(0);
                stored["mfaFailures"] = json!(0);
                if let Some(c) = matched { stored["totpLastCounter"] = json!(c); }
                if recovery_ok {
                    // 恢复码一次性：用掉即移除
                    let used = sha256_hex(&code);
                    stored["recoveryCodeHashes"] = json!(
                        stored["recoveryCodeHashes"].as_array().cloned().unwrap_or_default()
                            .into_iter().filter(|h| h != &used).collect::<Vec<_>>());
                }
            }
            let token = rand_hex(32);
            db["sessions"].as_array_mut().unwrap().push(json!({
                "tokenHash": sha256_hex(&token), "userId": u["id"],
                "createdAt": now(), "expiresAt": now() + 7 * 86400}));
            audit(&mut db, &format!("user:{}", u["email"].as_str().unwrap_or("")),
                  "auth.login", "session", if recovery_ok { "mfa-recovery" } else { "mfa" });
            return ok(json!({"token": token, "user": public_user(&u)}));
        }
        ("POST", [p, s]) if p == "auth" && s == "forgot-password" => {
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            let email = body["email"].as_str().unwrap_or("");
            let token = rand_hex(24);
            if let Some(u) = db["users"].as_array_mut().unwrap()
                .iter_mut().find(|u| u["email"] == email)
            {
                u["resetTokenHash"] = json!(sha256_hex(&token));
                u["resetExpiresAt"] = json!(now() + 3600);
            }
            if smtp_config().is_some() {
                let base = std::env::var("CMS_PUBLIC_URL")
                    .unwrap_or_else(|_| "http://localhost:8000".to_string());
                let mail_body = format!(
                    "你好，\n\n有人请求重置 Lumen CMS 账号密码。\n\
                     打开链接设置新密码（1 小时内有效）：\n{base}/admin?reset={token}\n\n\
                     如果不是你本人操作，请忽略这封邮件。");
                let to = email.to_string();
                // 异步发送，不阻塞响应（也不泄露邮箱是否存在）
                tokio::spawn(async move {
                    if let Err(e) = send_mail(&to, "Lumen CMS 密码重置", &mail_body).await {
                        eprintln!("[cms] 重置邮件发送失败：{e}");
                    }
                });
                return ok(json!({"ok": true,
                    "message": "若邮箱存在，重置邮件已发送"}));
            }
            // 未配置 SMTP 时把 token 回给本地管理员（仅本地开发）
            return ok(json!({"ok": true, "message": "若邮箱存在，重置链接已生成",
                             "devResetToken": token}));
        }
        ("POST", [p, s]) if p == "auth" && s == "reset-password" => {
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            let hash = sha256_hex(body["token"].as_str().unwrap_or(""));
            let password = body["password"].as_str().unwrap_or("");
            if password.len() < 8 {
                return fail(422, "validation_failed", "密码少于 8 位");
            }
            let found = db["users"].as_array_mut().unwrap().iter_mut()
                .find(|u| u["resetTokenHash"] == hash
                    && u["resetExpiresAt"].as_i64().unwrap_or(0) > now());
            match found {
                Some(u) => {
                    let salt = rand_hex(16);
                    u["salt"] = json!(salt);
                    u["passwordHash"] = json!(hash_password(&salt, password));
                    u["resetTokenHash"] = Json::Null;
                    return ok(json!({"ok": true}));
                }
                None => return fail(400, "bad_token", "重置 token 无效或过期"),
            }
        }
        ("POST", [p, s]) if p == "invitations" && s == "accept" => {
            let mut db = cms.db.lock().unwrap();
            ensure_db(&mut db);
            let hash = sha256_hex(body["token"].as_str().unwrap_or(""));
            let inv = arr(&db, "invitations").into_iter()
                .find(|i| i["tokenHash"] == hash && i["acceptedAt"].is_null()
                    && i["expiresAt"].as_i64().unwrap_or(0) > now());
            let Some(inv) = inv else {
                return fail(400, "bad_token", "邀请无效或过期");
            };
            let password = body["password"].as_str().unwrap_or("");
            if password.len() < 8 {
                return fail(422, "validation_failed", "密码少于 8 位");
            }
            let salt = rand_hex(16);
            let uid = next_id(&mut db);
            let user = json!({"id": uid, "email": inv["email"],
                "displayName": body["displayName"].as_str().unwrap_or(""),
                "role": inv["role"], "status": "active", "salt": salt,
                "passwordHash": hash_password(&salt, password),
                "allowedPostTypes": inv["allowedPostTypes"], "bio": "", "title": "",
                "timezone": "Asia/Shanghai", "locale": "zh-CN", "createdAt": now()});
            db["users"].as_array_mut().unwrap().push(user.clone());
            if let Some(stored) = db["invitations"].as_array_mut().unwrap()
                .iter_mut().find(|i| i["id"] == inv["id"])
            {
                stored["acceptedAt"] = json!(now());
            }
            let token = rand_hex(32);
            db["sessions"].as_array_mut().unwrap().push(json!({
                "tokenHash": sha256_hex(&token), "userId": uid,
                "createdAt": now(), "expiresAt": now() + 7 * 86400}));
            return created(json!({"token": token, "user": public_user(&user)}));
        }
        _ => {}
    }

    if auth.user.is_none() && auth.api_key.is_none() {
        return fail(401, "unauthorized", "请先登录");
    }

    match (method, parts) {
        ("POST", [p, s2, act]) if p == "auth" && s2 == "mfa"
            && (act == "setup" || act == "enable" || act == "disable") => {
            let Some(me) = &auth.user else { return fail(401, "unauthorized", "请先登录") };
            let mut db = cms.db.lock().unwrap();
            let uid = me["id"].clone();
            let already_enabled = arr(&db, "users").into_iter()
                .find(|u| u["id"] == uid)
                .map(|u| u["totpEnabled"].as_bool().unwrap_or(false))
                .unwrap_or(false);
            if already_enabled && act != "disable" {
                return fail(409, "mfa_enabled",
                    "MFA 已启用；如需换绑，请先用密码+验证码停用再重新绑定");
            }
            match act.as_str() {
                "setup" => {
                    let secret = base32_encode(&rand_bytes(20));
                    if let Some(stored) = db["users"].as_array_mut().unwrap()
                        .iter_mut().find(|u| u["id"] == uid)
                    {
                        stored["totpPendingSecret"] = json!(secret);
                    }
                    let email = me["email"].as_str().unwrap_or("");
                    return ok(json!({"secret": secret,
                        "otpauthUrl": format!(
                            "otpauth://totp/LumenCMS:{email}?secret={secret}&issuer=LumenCMS&digits=6&period=30")}));
                }
                "enable" => {
                    let code = body["code"].as_str().unwrap_or("");
                    let pending = arr(&db, "users").into_iter()
                        .find(|u| u["id"] == uid)
                        .and_then(|u| u["totpPendingSecret"].as_str().map(|s| s.to_string()))
                        .unwrap_or_default();
                    if pending.is_empty() || !totp_verify(&pending, code) {
                        return fail(400, "bad_code", "验证码不正确，请用验证器 App 重新输入");
                    }
                    let recovery: Vec<String> = (0..8)
                        .map(|_| format!("{}-{}", &rand_hex(4), &rand_hex(4))).collect();
                    if let Some(stored) = db["users"].as_array_mut().unwrap()
                        .iter_mut().find(|u| u["id"] == uid)
                    {
                        stored["totpSecret"] = json!(pending);
                        stored["totpPendingSecret"] = Json::Null;
                        stored["totpEnabled"] = json!(true);
                        stored["totpLastCounter"] =
                            json!(totp_match(&pending, code).unwrap_or(0));
                        stored["recoveryCodeHashes"] = json!(
                            recovery.iter().map(|c| sha256_hex(c)).collect::<Vec<_>>());
                    }
                    audit(&mut db, &auth.actor, "auth.mfa_enable", "account", "");
                    return ok(json!({"ok": true, "recoveryCodes": recovery,
                        "note": "恢复码只显示一次，请妥善保存；每个只能用一次"}));
                }
                _ => {
                    let password = body["password"].as_str().unwrap_or("");
                    let code = body["code"].as_str().unwrap_or("");
                    let user = arr(&db, "users").into_iter().find(|u| u["id"] == uid);
                    let Some(u) = user else { return fail(404, "not_found", "用户不存在") };
                    let recovery_ok = u["recoveryCodeHashes"].as_array()
                        .map(|hs| hs.iter().any(|h| h == &sha256_hex(code.trim())))
                        .unwrap_or(false);
                    if !verify_password(&u, password)
                        || (!totp_verify(u["totpSecret"].as_str().unwrap_or(""), code)
                            && !recovery_ok) {
                        return fail(400, "bad_credentials", "密码或验证码不正确");
                    }
                    if let Some(stored) = db["users"].as_array_mut().unwrap()
                        .iter_mut().find(|x| x["id"] == uid)
                    {
                        stored["totpEnabled"] = json!(false);
                        stored["totpSecret"] = Json::Null;
                        stored["totpPendingSecret"] = Json::Null;
                        stored["recoveryCodeHashes"] = json!([]);
                    }
                    audit(&mut db, &auth.actor, "auth.mfa_disable", "account", "");
                    return ok(json!({"ok": true}));
                }
            }
        }
        ("GET", [p, s]) if p == "auth" && s == "me" => {
            return ok(json!({"user": auth.user.as_ref().map(public_user),
                             "caps": auth.caps, "role": auth.role}));
        }
        ("POST", [p, s]) if p == "auth" && (s == "logout" || s == "logout-all") => {
            let mut db = cms.db.lock().unwrap();
            if let Some(u) = &auth.user {
                let uid = u["id"].clone();
                if s == "logout-all" {
                    db["sessions"] = json!(arr(&db, "sessions").into_iter()
                        .filter(|x| x["userId"] != uid).collect::<Vec<_>>());
                }
            }
            return ok(json!({"ok": true}));
        }
        ("POST", [p, s]) if p == "auth" && s == "change-password" => {
            let Some(me) = &auth.user else { return fail(401, "unauthorized", "请先登录") };
            let mut db = cms.db.lock().unwrap();
            let uid = me["id"].clone();
            let current = body["currentPassword"].as_str().unwrap_or("");
            let new = body["newPassword"].as_str().unwrap_or("");
            if new.len() < 8 {
                return fail(422, "validation_failed", "新密码少于 8 位");
            }
            let stored = db["users"].as_array_mut().unwrap()
                .iter_mut().find(|u| u["id"] == uid);
            match stored {
                Some(u) if verify_password(&u, current) =>
                {
                    let salt = rand_hex(16);
                    u["salt"] = json!(salt);
                    u["passwordHash"] = json!(hash_password(&salt, new));
                    return ok(json!({"ok": true}));
                }
                _ => return fail(400, "bad_credentials", "当前密码不正确"),
            }
        }
        ("GET", [p, id, s2]) if p == "plugins" && s2 == "settings" => {
            let Some(schema) = cms.kernel.settings_schema(id) else {
                return fail(404, "not_found", "插件无设置页");
            };
            let db = cms.db.lock().unwrap();
            let mut values = json!({});
            if let Some(fields) = schema["fields"].as_array() {
                for f in fields {
                    let key = f["key"].as_str().unwrap_or("");
                    values[key] = if db["kv"][id]["settings"][key].is_null() {
                        f["default"].clone()
                    } else { db["kv"][id]["settings"][key].clone() };
                }
            }
            return ok(json!({"plugin": id, "schema": schema, "values": values}));
        }
        ("PUT", [p, id, s2]) if p == "plugins" && s2 == "settings" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let Some(schema) = cms.kernel.settings_schema(id) else {
                return fail(404, "not_found", "插件无设置页");
            };
            let mut db = cms.db.lock().unwrap();
            if db["kv"][id].is_null() { db["kv"][id] = json!({}); }
            if db["kv"][id]["settings"].is_null() { db["kv"][id]["settings"] = json!({}); }
            // 只接受 schema 声明的字段（类型粗校验）
            if let Some(fields) = schema["fields"].as_array() {
                for f in fields {
                    let key = f["key"].as_str().unwrap_or("");
                    let v = &body["values"][key];
                    if v.is_null() { continue; }
                    let ok_type = match f["type"].as_str().unwrap_or("string") {
                        "number" => v.is_number(),
                        "boolean" => v.is_boolean(),
                        _ => v.is_string(),
                    };
                    if ok_type {
                        db["kv"][id]["settings"][key] = v.clone();
                    }
                }
            }
            audit(&mut db, &auth.actor, "plugin.settings", id, "");
            return ok(json!({"plugin": id, "values": db["kv"][id]["settings"]}));
        }
        ("GET", [p]) if p == "backup" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let db = cms.db.lock().unwrap();
            let mut snapshot = db.clone();
            // 会话不进备份；其余（内容/用户哈希/设置/插件）全量导出
            snapshot["sessions"] = json!([]);
            return ok(json!({
                "format": "lumen-cms-backup", "version": 1,
                "exportedAt": now(), "db": snapshot,
                "note": "媒体文件本体不在备份内（S3/磁盘目录需单独同步）；含用户密码哈希与 AI 密钥，请妥善保管",
            }));
        }
        ("POST", [p, a]) if p == "backup" && a == "restore" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            if body["format"] != "lumen-cms-backup" || body["db"].is_null() {
                return fail(422, "validation_failed", "不是有效的 Lumen CMS 备份文件");
            }
            let mut db = cms.db.lock().unwrap();
            let sessions = db["sessions"].clone();
            *db = body["db"].clone();
            db["sessions"] = sessions;
            audit(&mut db, &auth.actor, "backup.restore", "", "");
            drop(db); cms.save();
            return ok(json!({"ok": true, "note": "已恢复，刷新后台查看；插件/主题变更需重启服务"}));
        }
        ("GET", [p]) if p == "forms" => {
            let db = cms.db.lock().unwrap();
            let forms = db["forms"].as_array().cloned().unwrap_or_default();
            let subs = db["formSubmissions"].as_array().cloned().unwrap_or_default();
            let items: Vec<Json> = forms.iter().map(|f| {
                let mut f = f.clone();
                f["submissionCount"] = json!(subs.iter()
                    .filter(|x| x["formSlug"] == f["slug"]).count());
                f["newCount"] = json!(subs.iter()
                    .filter(|x| x["formSlug"] == f["slug"] && x["status"] == "new").count());
                f
            }).collect();
            return ok(json!({"items": items}));
        }
        ("POST", [p]) if p == "forms" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let slug = body["slug"].as_str().unwrap_or("").trim().to_string();
            if slug.is_empty() || !slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                return fail(422, "validation_failed", "slug 只能含字母数字 - _");
            }
            let mut db = cms.db.lock().unwrap();
            if db["forms"].is_null() { db["forms"] = json!([]); }
            if db["forms"].as_array().unwrap().iter().any(|f| f["slug"] == slug) {
                return fail(409, "slug_taken", "表单 slug 已存在");
            }
            let form = json!({
                "slug": slug,
                "name": body["name"].as_str().unwrap_or("未命名表单"),
                "description": body["description"].as_str().unwrap_or(""),
                "fields": body["fields"].clone(),
                "successMessage": body["successMessage"].as_str().unwrap_or("提交成功，我们会尽快联系你。"),
                "notifyEmail": body["notifyEmail"].as_str().unwrap_or(""),
                "enabled": true, "createdAt": now(),
            });
            db["forms"].as_array_mut().unwrap().push(form.clone());
            audit(&mut db, &auth.actor, "forms.create", &slug, "");
            drop(db); cms.save();
            return ok(form);
        }
        ("PATCH", [p, slug]) if p == "forms" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            let Some(form) = db["forms"].as_array_mut()
                .and_then(|a| a.iter_mut().find(|f| f["slug"] == *slug)) else {
                return fail(404, "not_found", "表单不存在");
            };
            for k in ["name", "description", "fields", "successMessage", "notifyEmail", "enabled"] {
                if !body[k].is_null() { form[k] = body[k].clone(); }
            }
            let out = form.clone();
            drop(db); cms.save();
            return ok(out);
        }
        ("DELETE", [p, slug]) if p == "forms" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            if let Some(a) = db["forms"].as_array_mut() {
                a.retain(|f| f["slug"] != *slug);
            }
            audit(&mut db, &auth.actor, "forms.delete", slug, "");
            drop(db); cms.save();
            return ok(json!({"ok": true}));
        }
        ("GET", [p, slug, s2]) if p == "forms" && s2 == "submissions" => {
            let db = cms.db.lock().unwrap();
            let items: Vec<Json> = db["formSubmissions"].as_array().cloned().unwrap_or_default()
                .into_iter().filter(|x| x["formSlug"] == *slug).rev().collect();
            return ok(json!({"items": items}));
        }
        ("PATCH", [p, slug, s2, id]) if p == "forms" && s2 == "submissions" => {
            if let Err(r) = auth.require("content:write") { return r; }
            let id: i64 = id.parse().unwrap_or(0);
            let mut db = cms.db.lock().unwrap();
            let Some(sub) = db["formSubmissions"].as_array_mut()
                .and_then(|a| a.iter_mut().find(|x| x["id"] == id && x["formSlug"] == *slug)) else {
                return fail(404, "not_found", "提交不存在");
            };
            if let Some(st) = body["status"].as_str() { sub["status"] = json!(st); }
            let out = sub.clone();
            drop(db); cms.save();
            return ok(out);
        }
        ("GET", [p]) if p == "mcp-servers" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let db = cms.db.lock().unwrap();
            let items: Vec<Json> = db["mcpServers"].as_array().cloned()
                .unwrap_or_default().into_iter().map(|mut s| {
                    if let Some(o) = s.as_object_mut() { o.remove("token"); }
                    s
                }).collect();
            return ok(json!({"items": items}));
        }
        ("POST", [p]) if p == "mcp-servers" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let name = body["name"].as_str().unwrap_or("").trim().to_string();
            let url = body["url"].as_str().unwrap_or("").trim().to_string();
            let token = body["token"].as_str().unwrap_or("").to_string();
            if name.is_empty() || url.is_empty() {
                return fail(422, "validation_failed", "名称和 URL 必填");
            }
            if let Err(e) = crate::cms::mcp_url_allowed(&url) {
                return fail(422, "validation_failed", &e);
            }
            let slug: String = name.to_lowercase().chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>().trim_matches('-').to_string();
            let slug = if slug.is_empty() { "ext".to_string() } else { slug };
            let tools = match crate::cms::mcp_discover(&url, &token).await {
                Ok(t) => t,
                Err(e) => return fail(502, "mcp_connect_failed", &e),
            };
            let server = json!({"slug": slug, "name": name, "url": url,
                "token": token, "enabled": true, "status": "connected",
                "toolCount": tools.len(),
                "tools": tools.iter().map(|t| json!({
                    "name": t["name"], "description": t["description"]}))
                    .collect::<Vec<_>>(),
                "createdAt": now()});
            {
                let mut db = cms.db.lock().unwrap();
                if db["mcpServers"].is_null() { db["mcpServers"] = json!([]); }
                let arr = db["mcpServers"].as_array_mut().unwrap();
                arr.retain(|s| s["slug"] != slug);
                arr.push(server.clone());
                audit(&mut db, &auth.actor, "mcp_server.connect", &slug, &url);
            }
            cms.register_mcp_server(&server, tools);
            let mut out = server;
            if let Some(o) = out.as_object_mut() { o.remove("token"); }
            return ok(out);
        }
        ("DELETE", [p, slug]) if p == "mcp-servers" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            {
                let mut db = cms.db.lock().unwrap();
                if let Some(arr) = db["mcpServers"].as_array_mut() {
                    arr.retain(|s| s["slug"] != *slug);
                }
                audit(&mut db, &auth.actor, "mcp_server.remove", slug, "");
            }
            cms.kernel.remove_plugin(&format!("mcp.{slug}"));
            return ok(json!({"ok": true}));
        }
        ("GET", [p, s2]) if p == "infra" && s2 == "status" => {
            return ok(json!({
                "s3": crate::infra::s3_config().map(|c| json!({
                    "endpoint": c.endpoint, "bucket": c.bucket, "region": c.region})),
                "redis": crate::infra::redis_addr().map(|(h, p, _)| json!({
                    "host": h, "port": p, "ping": crate::infra::redis_ping()})),
                "mediaDir": media_dir().to_string_lossy(),
            }));
        }
        ("GET", [p, doc]) if p == "collab" => {
            if let Err(r) = auth.require("content:read") { return r; }
            let since: i64 = query.get("since").and_then(|v| v.parse().ok()).unwrap_or(0);
            let db = cms.db.lock().unwrap();
            let room = &db["collab"][doc];
            let updates: Vec<Json> = room["updates"].as_array().cloned()
                .unwrap_or_default().into_iter()
                .filter(|u| u["seq"].as_i64().unwrap_or(0) > since).collect();
            let presence: Vec<Json> = room["presence"].as_object().cloned()
                .unwrap_or_default().into_iter()
                .filter(|(_, v)| v["at"].as_i64().unwrap_or(0) > now() - 10)
                .map(|(client, v)| json!({"client": client, "name": v["name"],
                    "color": v["color"], "cursor": v["cursor"]}))
                .collect();
            return ok(json!({"updates": updates, "presence": presence,
                "seq": room["seq"].as_i64().unwrap_or(0)}));
        }
        ("POST", [p, doc, sub]) if p == "collab" && sub == "update" => {
            if let Err(r) = auth.require("content:write") { return r; }
            let update = body["update"].as_str().unwrap_or("");
            if update.is_empty() || update.len() > 1_000_000 {
                return fail(422, "validation_failed", "update 无效或过大");
            }
            let mut db = cms.db.lock().unwrap();
            if db["collab"].is_null() { db["collab"] = json!({}); }
            if db["collab"][doc].is_null() {
                db["collab"][doc] = json!({"seq": 0, "updates": [], "presence": {}});
            }
            let seq = db["collab"][doc]["seq"].as_i64().unwrap_or(0) + 1;
            db["collab"][doc]["seq"] = json!(seq);
            let snapshot = body["snapshot"].as_bool().unwrap_or(false);
            if snapshot {
                // 客户端全量快照：替换历史，控制体积
                db["collab"][doc]["updates"] = json!([{
                    "seq": seq, "client": body["client"], "update": update,
                    "snapshot": true, "at": now()}]);
            } else {
                db["collab"][doc]["updates"].as_array_mut().unwrap().push(json!({
                    "seq": seq, "client": body["client"], "update": update,
                    "at": now()}));
                let arr = db["collab"][doc]["updates"].as_array_mut().unwrap();
                if arr.len() > 500 {
                    let tail: Vec<Json> = arr.split_off(arr.len() - 500);
                    *arr = tail;
                }
            }
            return ok(json!({"ok": true, "seq": seq}));
        }
        ("POST", [p, doc, sub]) if p == "collab" && sub == "presence" => {
            if let Err(r) = auth.require("content:read") { return r; }
            let client = body["client"].as_str().unwrap_or("");
            if client.is_empty() {
                return fail(422, "validation_failed", "client 不能为空");
            }
            let mut db = cms.db.lock().unwrap();
            if db["collab"].is_null() { db["collab"] = json!({}); }
            if db["collab"][doc].is_null() {
                db["collab"][doc] = json!({"seq": 0, "updates": [], "presence": {}});
            }
            db["collab"][doc]["presence"][client] = json!({
                "name": body["name"], "color": body["color"],
                "cursor": body["cursor"], "at": now()});
            return ok(json!({"ok": true}));
        }
        ("GET", [p, s2]) if p == "mail" && s2 == "status" => {
            return ok(json!({"configured": smtp_config().is_some(),
                "host": std::env::var("CMS_SMTP_HOST").unwrap_or_default(),
                "tls": std::env::var("CMS_SMTP_TLS")
                    .unwrap_or_else(|_| "starttls".to_string())}));
        }
        ("POST", [p, s2]) if p == "mail" && s2 == "test" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let to = body["to"].as_str().unwrap_or("").to_string();
            if !to.contains('@') {
                return fail(422, "validation_failed", "收件邮箱无效");
            }
            return match send_mail(&to, "Lumen CMS 测试邮件",
                "这是一封来自 Lumen CMS 的 SMTP 测试邮件。收到说明邮件配置正确。").await {
                Ok(()) => ok(json!({"ok": true})),
                Err(e) => fail(502, "smtp_failed", &e),
            };
        }
        ("GET", [p, s2]) if p == "rag" && s2 == "status" => {
            let db = cms.db.lock().unwrap();
            return ok(json!({
                "indexed": db["ragIndex"]["items"].as_array().map(|a| a.len()).unwrap_or(0),
                "model": db["ragIndex"]["model"],
                "indexedAt": db["ragIndex"]["indexedAt"],
            }));
        }
        ("POST", [p, s2]) if p == "rag" && s2 == "reindex" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let (chunks, provider) = {
                let db = cms.db.lock().unwrap();
                (rag_chunks(&db), crate::ai::active_provider(&db, body["providerId"].as_str()))
            };
            let embed_model = std::env::var("AI_EMBED_MODEL")
                .unwrap_or_else(|_| "text-embedding-3-small".to_string());
            let (vectors, model_name) = match &provider {
                Some(p) if p["type"] != "anthropic" => {
                    let texts: Vec<String> = chunks.iter()
                        .map(|c| c["text"].as_str().unwrap_or("").to_string()).collect();
                    let mut all = Vec::new();
                    let mut failed = None;
                    for batch in texts.chunks(32) {
                        match crate::ai::embed(p, batch, &embed_model).await {
                            Ok(v) => all.extend(v),
                            Err(e) => { failed = Some(e); break; }
                        }
                    }
                    match failed {
                        None if all.len() == texts.len() => (all, embed_model.clone()),
                        _ => (texts.iter().map(|t| local_embed(t)).collect(),
                              "local-hash".to_string()),
                    }
                }
                _ => (chunks.iter()
                          .map(|c| local_embed(c["text"].as_str().unwrap_or("")))
                          .collect(), "local-hash".to_string()),
            };
            let items: Vec<Json> = chunks.into_iter().zip(vectors).map(|(mut c, v)| {
                c["vector"] = json!(v);
                c
            }).collect();
            let count = items.len();
            {
                let mut db = cms.db.lock().unwrap();
                db["ragIndex"] = json!({"model": model_name, "indexedAt": now(),
                                        "items": items});
                audit(&mut db, &auth.actor, "rag.reindex", "rag",
                      &format!("{count} chunks, {model_name}"));
            }
            cms.save();
            return ok(json!({"ok": true, "indexed": count, "model": model_name}));
        }
        ("POST", [p, s2]) if p == "rag" && (s2 == "search" || s2 == "ask") => {
            let query = body["query"].as_str().unwrap_or("").trim().to_string();
            if query.is_empty() {
                return fail(400, "validation", "query 不能为空");
            }
            let top_k = body["topK"].as_u64().unwrap_or(5).min(20) as usize;
            let (model, provider) = {
                let db = cms.db.lock().unwrap();
                (db["ragIndex"]["model"].as_str().unwrap_or("local-hash").to_string(),
                 crate::ai::active_provider(&db, body["providerId"].as_str()))
            };
            let query_vec = if model != "local-hash" {
                match &provider {
                    Some(p) => crate::ai::embed(p, &[query.clone()], &model).await
                        .ok().and_then(|v| v.into_iter().next())
                        .unwrap_or_else(|| local_embed(&query)),
                    None => local_embed(&query),
                }
            } else {
                local_embed(&query)
            };
            let hits = {
                let db = cms.db.lock().unwrap();
                rag_search(&db, &query_vec, top_k)
            };
            if s2 == "search" {
                return ok(json!({"hits": hits, "model": model}));
            }
            // ask：检索 + 生成带引用的回答
            let context: Vec<String> = hits.iter().enumerate().map(|(i, h)| {
                format!("[{}] 《{}》{}", i + 1, h["title"].as_str().unwrap_or(""),
                        h["text"].as_str().unwrap_or(""))
            }).collect();
            let (answer, source) = match &provider {
                Some(p) if !hits.is_empty() => {
                    let messages = json!([
                        {"role": "system", "content": "你是站点知识助手。只根据提供的资料回答，引用用 [n] 标注来源；资料不足时明确说明。"},
                        {"role": "user", "content": format!("资料：\n{}\n\n问题：{query}",
                            context.join("\n\n"))},
                    ]);
                    match crate::ai::chat(p, &messages).await {
                        Ok(r) => (r.text, "llm"),
                        Err(_) => (format!("根据站内资料：{}", context.join(" ")), "extractive"),
                    }
                }
                _ if hits.is_empty() => ("站内资料中没有找到相关内容。".to_string(), "extractive"),
                _ => (format!("根据站内资料：{}", context.join(" ")), "extractive"),
            };
            return ok(json!({"answer": answer, "source": source, "hits": hits}));
        }
        ("GET", [p]) if p == "changesets" => {
            let db = cms.db.lock().unwrap();
            let mut items = db["changeSets"].as_array().cloned().unwrap_or_default();
            items.reverse();
            return ok(json!({"items": items,
                "reviewEnabled": changeset_review_enabled(&db)}));
        }
        ("POST", [p, s2]) if p == "changesets" && s2 == "toggle" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            if db["settings"].is_null() { db["settings"] = json!({}); }
            db["settings"]["changeSetReview"] = json!(body["enabled"].as_bool().unwrap_or(false));
            audit(&mut db, &auth.actor, "changeset.toggle", "",
                  if body["enabled"].as_bool() == Some(true) { "on" } else { "off" });
            return ok(json!({"reviewEnabled": changeset_review_enabled(&db)}));
        }
        ("POST", [p, id, s2]) if p == "changesets" && (s2 == "approve" || s2 == "reject") => {
            if let Err(r) = auth.require("content:publish") { return r; }
            let mut db = cms.db.lock().unwrap();
            let idx = db["changeSets"].as_array().cloned().unwrap_or_default()
                .iter().position(|c| c["id"] == *id);
            let Some(idx) = idx else {
                return fail(404, "not_found", "ChangeSet 不存在");
            };
            if db["changeSets"][idx]["status"] != "pending" {
                return fail(409, "conflict", "该 ChangeSet 已审核");
            }
            let cs = db["changeSets"][idx].clone();
            let results = if s2 == "approve" {
                apply_changeset(&mut db, &cs)
            } else { Vec::new() };
            let rec = &mut db["changeSets"][idx];
            rec["status"] = json!(if s2 == "approve" { "approved" } else { "rejected" });
            rec["reviewedBy"] = json!(auth.actor);
            rec["reviewedAt"] = json!(now());
            rec["reviewNote"] = body["note"].clone();
            rec["results"] = json!(results);
            audit(&mut db, &auth.actor,
                  if s2 == "approve" { "changeset.approve" } else { "changeset.reject" },
                  id, &cs["title"].as_str().unwrap_or("").to_string());
            return ok(json!({"ok": true, "status": db["changeSets"][idx]["status"],
                             "results": results}));
        }
        ("GET", [p, s2]) if p == "marketplace" && s2 == "catalog" => {
            let db = cms.db.lock().unwrap();
            let catalog: Json = std::fs::read_to_string(
                std::env::var("CMS_MARKETPLACE_CATALOG")
                    .unwrap_or_else(|_| "../marketplace/catalog.json".to_string()))
                .ok().and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_else(|| json!([]));
            let installed: Vec<String> = db["generatedPlugins"].as_array().cloned()
                .unwrap_or_default().iter()
                .filter(|p| p["status"] == "installed")
                .filter_map(|p| p["id"].as_str().map(|s| s.to_string())).collect();
            let publishers = db["settings"]["trustedPublishers"].clone();
            let registry_url = db["settings"]["marketplaceRegistryUrl"].as_str()
                .unwrap_or("").to_string();
            drop(db);
            let mut merged = catalog.as_array().cloned().unwrap_or_default();
            let mut registry_error = String::new();
            if !registry_url.is_empty() {
                match fetch_remote_json(&registry_url) {
                    Ok(remote) => {
                        for mut entry in remote.as_array().cloned().unwrap_or_default() {
                            entry["source"] = json!("remote");
                            merged.push(entry);
                        }
                    }
                    Err(e) => registry_error = e,
                }
            }
            return ok(json!({"catalog": merged, "installed": installed,
                "registryUrl": registry_url, "registryError": registry_error,
                "trustedPublishers": if publishers.is_array() { publishers } else { json!([]) }}));
        }
        ("GET", [p, s2]) if p == "marketplace" && s2 == "identity" => {
            if let Err(r) = auth.require("plugin:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            let (public_key, _) = instance_keypair(&mut db);
            return ok(json!({"publicKey": public_key,
                "note": "把公钥给其他实例加入「信任的发布者」，你签名的插件包在对方处显示为已验证"}));
        }
        ("POST", [p, s2]) if p == "marketplace" && s2 == "publishers" => {
            if let Err(r) = auth.require("plugin:manage") { return r; }
            let name = body["name"].as_str().unwrap_or("").trim().to_string();
            let key = body["publicKey"].as_str().unwrap_or("").trim().to_string();
            if name.is_empty() || hex_decode(&key).map(|b| b.len()) != Some(32) {
                return fail(422, "validation_failed", "需要发布者名称与 32 字节 Ed25519 公钥（hex）");
            }
            let mut db = cms.db.lock().unwrap();
            if db["settings"].is_null() { db["settings"] = json!({}); }
            if !db["settings"]["trustedPublishers"].is_array() {
                db["settings"]["trustedPublishers"] = json!([]);
            }
            let list = db["settings"]["trustedPublishers"].as_array_mut().unwrap();
            list.retain(|p| p["publicKey"] != key);
            list.push(json!({"name": name, "publicKey": key, "addedAt": now()}));
            audit(&mut db, &auth.actor, "marketplace.publisher.add", &name, "");
            return ok(json!({"trustedPublishers": db["settings"]["trustedPublishers"]}));
        }
        ("DELETE", [p, s2, key]) if p == "marketplace" && s2 == "publishers" => {
            if let Err(r) = auth.require("plugin:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            if db["settings"]["trustedPublishers"].is_array() {
                db["settings"]["trustedPublishers"] = json!(
                    db["settings"]["trustedPublishers"].as_array().cloned().unwrap_or_default()
                        .into_iter().filter(|p| p["publicKey"] != *key).collect::<Vec<_>>());
            }
            audit(&mut db, &auth.actor, "marketplace.publisher.remove", key, "");
            return ok(json!({"trustedPublishers": db["settings"]["trustedPublishers"]}));
        }
        ("POST", [p, s2]) if p == "marketplace" && s2 == "registry" => {
            if let Err(r) = auth.require("plugin:manage") { return r; }
            let url = body["url"].as_str().unwrap_or("").trim().to_string();
            if !url.is_empty() && !registry_url_allowed(&url) {
                return fail(422, "validation_failed",
                    "注册表 URL 必须为 https（本地开发可设 CMS_ALLOW_PRIVATE_MCP=1 允许 http）");
            }
            let mut db = cms.db.lock().unwrap();
            db["settings"]["marketplaceRegistryUrl"] = json!(url);
            audit(&mut db, &auth.actor, "marketplace.registry.set", &url, "");
            drop(db); cms.save();
            return ok(json!({"registryUrl": url}));
        }
        ("POST", [p, s2]) if p == "marketplace" && s2 == "install" => {
            if let Err(r) = auth.require("plugin:manage") { return r; }
            let fetched;
            let pkg = if let Some(package_url) = body["packageUrl"].as_str() {
                if !registry_url_allowed(package_url) {
                    return fail(422, "validation_failed", "插件包 URL 必须为 https");
                }
                match fetch_remote_json(package_url) {
                    Ok(p) => { fetched = p; &fetched }
                    Err(e) => return fail(502, "fetch_failed",
                        &format!("抓取插件包失败：{e}")),
                }
            } else {
                &body["package"]
            };
            let manifest = pkg["manifest"].clone();
            let code = pkg["code"].as_str().unwrap_or("").to_string();
            let id = manifest["id"].as_str().unwrap_or("").to_string();
            if id.is_empty() || code.is_empty() {
                return fail(422, "validation_failed", "插件包缺少 manifest.id 或 code");
            }
            // 信任判定：签名有效且发布者在信任名单 = verified；
            // 签名无效 = 直接拒绝；无签名/未知发布者 = 需显式确认 + 能力审批
            let signature = pkg["signature"].as_str().unwrap_or("");
            let publisher_key = pkg["publisherPublicKey"].as_str().unwrap_or("");
            let (trust, publisher_name) = if !signature.is_empty() {
                if !verify_package(publisher_key, signature, &manifest, &code) {
                    return fail(422, "bad_signature",
                        "签名验证失败：包内容与签名不匹配，已拒绝安装");
                }
                let db = cms.db.lock().unwrap();
                let trusted = db["settings"]["trustedPublishers"].as_array().cloned()
                    .unwrap_or_default().into_iter()
                    .find(|p| p["publicKey"] == publisher_key);
                match trusted {
                    Some(p) => ("verified", p["name"].as_str().unwrap_or("").to_string()),
                    None => ("signed-untrusted", pkg["publisher"].as_str().unwrap_or("未知发布者").to_string()),
                }
            } else {
                ("unsigned", pkg["publisher"].as_str().unwrap_or("未知发布者").to_string())
            };
            if trust != "verified" && body["allowUntrusted"].as_bool() != Some(true) {
                return fail(403, "untrusted_package", &format!(
                    "该包信任级别为 {trust}（发布者：{publisher_name}）。确认风险后以 allowUntrusted 重新提交"));
            }
            // 静态检查 + 沙箱试运行（与 AI 生成插件同一管线）
            let issues = crate::genplugin::validate_package(
                &manifest, &code, &crate::cms::tool_infos(&cms.kernel));
            if !issues.is_empty() {
                return fail(422, "validation", &format!("静态检查未通过：{}", issues.join("；")));
            }
            let manifest_typed: cms_kernel::Manifest =
                match serde_json::from_value(manifest.clone()) {
                    Ok(m) => m,
                    Err(e) => return fail(422, "validation", &e.to_string()),
                };
            let trial = cms.trial_plugin(&manifest_typed, &code).await;
            if trial["ok"].as_bool() != Some(true) {
                return fail(422, "trial_failed", "沙箱试运行未通过，不能安装");
            }
            // 能力审批（verified 也不能跳过）
            let approved: Vec<String> = body["approvedCaps"].as_array().cloned()
                .unwrap_or_default().iter()
                .filter_map(|c| c.as_str().map(|s| s.to_string())).collect();
            let required: Vec<String> = manifest["permissions"].as_array().cloned()
                .unwrap_or_default().iter()
                .filter_map(|c| c.as_str().map(|s| s.to_string())).collect();
            let missing: Vec<&String> = required.iter()
                .filter(|c| !approved.contains(c)).collect();
            if !missing.is_empty() {
                return fail(403, "approval_required", &format!(
                    "未批准能力: {}", missing.iter().map(|s| s.as_str())
                        .collect::<Vec<_>>().join(", ")));
            }
            cms.kernel.remove_plugin(&id);
            cms.register_sandbox_plugin(manifest_typed, code.clone(), "marketplace");
            {
                let mut db = cms.db.lock().unwrap();
                if !db["generatedPlugins"].is_array() { db["generatedPlugins"] = json!([]); }
                let record = json!({
                    "id": id, "manifest": manifest, "code": code,
                    "status": "installed", "source": "marketplace",
                    "trust": trust, "publisher": publisher_name,
                    "publisherPublicKey": publisher_key, "signature": signature,
                    "approvedCaps": approved, "issues": [], "trial": trial,
                    "createdAt": now(), "updatedAt": now()});
                let list = db["generatedPlugins"].as_array_mut().unwrap();
                if let Some(existing) = list.iter_mut().find(|p| p["id"] == id) {
                    *existing = record;
                } else {
                    list.push(record);
                }
                audit(&mut db, &auth.actor, "marketplace.install", &id,
                      &format!("{trust} by {publisher_name}"));
            }
            cms.save();
            return ok(json!({"ok": true, "id": id, "trust": trust,
                             "publisher": publisher_name}));
        }
        ("GET", [p, s2]) if p == "seo" && s2 == "audit" => {
            let db = cms.db.lock().unwrap();
            return ok(seo_audit(&db));
        }
        ("POST", [p, s2]) if p == "seo" && s2 == "generate" => {
            if let Err(r) = auth.require("content:write") { return r; }
            let entry_id = body["entryId"].as_i64().unwrap_or(0);
            let (entry, provider) = {
                let db = cms.db.lock().unwrap();
                (arr(&db, "entries").into_iter().find(|e| e["id"] == entry_id),
                 crate::ai::active_provider(&db, body["providerId"].as_str()))
            };
            let Some(entry) = entry else {
                return fail(404, "not_found", "条目不存在");
            };
            let d = if entry["publishedData"].is_object() {
                entry["publishedData"].clone()
            } else { entry["draftData"].clone() };
            let title = d["title"].as_str().unwrap_or("").to_string();
            let body_text = crate::theme::strip_tags(d["body"].as_str().unwrap_or(""));
            let locale = entry["locale"].as_str().unwrap_or("zh-CN").to_string();
            let fallback = json!({
                "title": title.chars().take(60).collect::<String>(),
                "description": body_text.chars().take(150).collect::<String>(),
                "faq": [
                    {"q": format!("{title} 适合谁？"), "a": "（占位：配置 AI 服务商后一键生成真实 FAQ）"},
                    {"q": "如何询价？", "a": "通过页面询盘表单或 WhatsApp 联系我们，一个工作日内回复。"}
                ]});
            let (seo, source_kind) = if let Some(provider) = provider {
                let messages = json!([
                    {"role": "system", "content": format!(
                        "你是网站 SEO/GEO 专家。用 {locale} 为内容生成：title（≤60字）、description（50-160字，含核心卖点与数据）、faq（3-5 条真实用户问题，答案具体含数据）。只输出 JSON {{\"title\":.. \"description\":.. \"faq\":[{{\"q\":.. \"a\":..}}]}}。")},
                    {"role": "user", "content": format!("标题：{title}\n正文：{}", body_text.chars().take(3000).collect::<String>())}]);
                match crate::ai::chat(&provider, &messages).await {
                    Ok(r) => {
                        {
                            let mut db = cms.db.lock().unwrap();
                            crate::ai::record_usage(&mut db, &r, "seo.generate");
                        }
                        let cleaned = r.text.trim()
                            .trim_start_matches("```json").trim_start_matches("```")
                            .trim_end_matches("```").trim().to_string();
                        match serde_json::from_str::<Json>(&cleaned) {
                            Ok(v) if v["title"].is_string() => (v, "llm"),
                            _ => (fallback, "mock"),
                        }
                    }
                    Err(_) => (fallback, "mock"),
                }
            } else { (fallback, "mock") };
            // 落草稿 seo 字段（审校后随发布生效）
            let mut db = cms.db.lock().unwrap();
            if let Some(stored) = db["entries"].as_array_mut().unwrap()
                .iter_mut().find(|e| e["id"] == entry_id)
            {
                if !stored["draftData"].is_object() { stored["draftData"] = json!({}); }
                let mut merged = stored["draftData"]["seo"].clone();
                if !merged.is_object() { merged = json!({}); }
                merged["title"] = seo["title"].clone();
                merged["description"] = seo["description"].clone();
                merged["faq"] = seo["faq"].clone();
                stored["draftData"]["seo"] = merged;
                stored["updatedAt"] = json!(now());
            }
            audit(&mut db, &auth.actor, "seo.generate", &entry_id.to_string(), source_kind);
            return ok(json!({"seo": seo, "source": source_kind,
                "note": if source_kind == "mock" {
                    "未配置 AI 服务商，已生成基础版（标题/描述截取 + 占位 FAQ），配置后可一键重生成"
                } else { "AI 已生成 SEO/FAQ，存入草稿，发布后生效" }}));
        }
        ("POST", [p, s2]) if p == "seo" && s2 == "internal-links" => {
            // 内链建议：同语言已发布内容中标题词与正文相关、且尚未链接的条目
            let entry_id = body["entryId"].as_i64().unwrap_or(0);
            let apply = body["apply"].as_bool() == Some(true);
            if apply {
                if let Err(r) = auth.require("content:write") { return r; }
            }
            let mut db = cms.db.lock().unwrap();
            let entries = arr(&db, "entries");
            let Some(entry) = entries.iter().find(|e| e["id"] == entry_id).cloned() else {
                return fail(404, "not_found", "条目不存在");
            };
            let locale = entry["locale"].as_str().unwrap_or("zh-CN").to_string();
            let draft_body = entry["draftData"]["body"].as_str().unwrap_or("").to_string();
            let text = crate::theme::strip_tags(&draft_body);
            let mut suggestions = Vec::new();
            for other in &entries {
                if other["id"] == entry_id || other["status"] != "published"
                    || other["locale"].as_str().unwrap_or("zh-CN") != locale { continue; }
                let d = &other["publishedData"];
                let title = d["title"].as_str().or(d["name"].as_str()).unwrap_or("");
                if title.chars().count() < 4 { continue; }
                let url = format!("/{}/{}", other["postType"].as_str().unwrap_or(""),
                    other["slug"].as_str().unwrap_or(""));
                if draft_body.contains(&url) { continue; }
                // 相关度：标题分词（英文词/中文双字）在正文中的命中数
                let mut score = 0;
                for word in title.split(|c: char| !c.is_alphanumeric()) {
                    if word.chars().count() >= 3 && text.contains(word) { score += 1; }
                }
                let chars: Vec<char> = title.chars()
                    .filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c)).collect();
                for pair in chars.windows(2) {
                    let bigram: String = pair.iter().collect();
                    if text.contains(&bigram) { score += 1; }
                }
                if score > 0 {
                    suggestions.push(json!({
                        "entryId": other["id"], "title": title, "url": url,
                        "anchor": title, "score": score,
                    }));
                }
            }
            suggestions.sort_by(|a, b| b["score"].as_i64().cmp(&a["score"].as_i64()));
            suggestions.truncate(5);
            let mut applied = 0;
            if apply && !suggestions.is_empty() {
                if let Some(stored) = db["entries"].as_array_mut().unwrap()
                    .iter_mut().find(|e| e["id"] == entry_id)
                {
                    let mut body_html = stored["draftData"]["body"]
                        .as_str().unwrap_or("").to_string();
                    body_html.push_str("<h2>相关内容</h2><ul>");
                    for sug in &suggestions {
                        body_html.push_str(&format!(
                            "<li><a href=\"{}\">{}</a></li>",
                            sug["url"].as_str().unwrap_or(""),
                            sug["anchor"].as_str().unwrap_or("")
                                .replace('<', "&lt;")));
                        applied += 1;
                    }
                    body_html.push_str("</ul>");
                    stored["draftData"]["body"] = json!(body_html);
                    stored["updatedAt"] = json!(now());
                }
                audit(&mut db, &auth.actor, "seo.internal_links.apply",
                    &entry_id.to_string(), &applied.to_string());
                drop(db);
                cms.save();
            }
            return ok(json!({"suggestions": suggestions, "applied": applied}));
        }
        ("POST", [p, s2]) if p == "media" && s2 == "alt-generate" => {
            // 图片 Alt AI：为缺 alt 的图片生成（文件名+标题推断，AI 润色）
            if let Err(r) = auth.require("content:write") { return r; }
            let (missing, provider) = {
                let db = cms.db.lock().unwrap();
                (arr(&db, "media").into_iter()
                    .filter(|m| m["kind"] == "image"
                        && m["alt"].as_str().unwrap_or("").trim().is_empty())
                    .collect::<Vec<_>>(),
                 crate::ai::active_provider(&db, body["providerId"].as_str()))
            };
            let mut results = Vec::new();
            for m in &missing {
                let filename = m["filename"].as_str().unwrap_or("");
                let stem = filename.rsplit('.').nth(1).unwrap_or(filename)
                    .replace(['-', '_'], " ");
                let title = m["title"].as_str().unwrap_or("");
                let fallback = if title.is_empty() { stem.clone() }
                    else { title.to_string() };
                let alt = if let Some(provider) = &provider {
                    let messages = json!([
                        {"role": "system", "content":
                            "为网站图片写一句简洁的 alt 文本（≤30字，含产品关键词，不堆砌）。只输出 alt 本身。"},
                        {"role": "user", "content":
                            format!("文件名：{filename} 标题：{title}")}]);
                    match crate::ai::chat(provider, &messages).await {
                        Ok(r) => {
                            let mut db = cms.db.lock().unwrap();
                            crate::ai::record_usage(&mut db, &r, "media.alt");
                            drop(db);
                            let t = r.text.trim().trim_matches('"').to_string();
                            if t.is_empty() { fallback } else { t }
                        }
                        Err(_) => fallback,
                    }
                } else { fallback };
                results.push(json!({"id": m["id"], "filename": filename, "alt": alt}));
            }
            {
                let mut db = cms.db.lock().unwrap();
                for r in &results {
                    if let Some(stored) = db["media"].as_array_mut().unwrap()
                        .iter_mut().find(|m| m["id"] == r["id"])
                    {
                        stored["alt"] = r["alt"].clone();
                    }
                }
                audit(&mut db, &auth.actor, "media.alt_generate", "",
                    &results.len().to_string());
            }
            cms.save();
            return ok(json!({"updated": results.len(), "items": results,
                "source": if provider.is_some() { "llm" } else { "filename" }}));
        }
        ("GET", [p, s2]) if p == "i18n" && s2 == "coverage" => {
            let db = cms.db.lock().unwrap();
            return ok(i18n_coverage(&db));
        }
        ("PUT", [p, s2]) if p == "i18n" && s2 == "glossary" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            if db["settings"].is_null() { db["settings"] = json!({}); }
            db["settings"]["glossary"] = body["glossary"].clone();
            audit(&mut db, &auth.actor, "i18n.glossary", "i18n", "");
            return ok(json!({"glossary": db["settings"]["glossary"]}));
        }
        ("POST", [p, s2]) if p == "i18n" && s2 == "translate" => {
            if let Err(r) = auth.require("content:write") { return r; }
            let source_id = body["sourceId"].as_i64().unwrap_or(0);
            let target = body["targetLocale"].as_str().unwrap_or("").to_string();
            if target.is_empty() {
                return fail(422, "validation_failed", "targetLocale 必填");
            }
            // 1) 取源条目与术语表
            let (source, glossary, provider) = {
                let db = cms.db.lock().unwrap();
                let src = arr(&db, "entries").into_iter().find(|e| e["id"] == source_id);
                (src, db["settings"]["glossary"].clone(),
                 crate::ai::active_provider(&db, body["providerId"].as_str()))
            };
            let Some(source) = source else {
                return fail(404, "not_found", "源条目不存在");
            };
            let src_data = if source["publishedData"].is_object() {
                source["publishedData"].clone()
            } else { source["draftData"].clone() };
            // 2) AI 翻译文本字段（无服务商走标注占位稿）
            let text_fields = ["title", "excerpt", "body", "name", "bio", "tagline"];
            let mut payload = json!({});
            for f in text_fields {
                if let Some(v) = src_data[f].as_str().filter(|s| !s.is_empty()) {
                    payload[f] = json!(v);
                }
            }
            let (translated, source_kind) = if let Some(provider) = provider {
                let glossary_note = if glossary.is_object() && !glossary.as_object().unwrap().is_empty() {
                    format!("术语表（必须遵守）：{}。", glossary)
                } else { String::new() };
                let messages = json!([
                    {"role": "system", "content": format!(
                        "你是网站内容专业译者。把 JSON 中每个字段的值翻译为 {target}，保持 HTML 标签与结构不变，品牌名/型号/SKU 不译。{glossary_note}只输出翻译后的 JSON 对象，不要解释。")},
                    {"role": "user", "content": payload.to_string()}]);
                match crate::ai::chat(&provider, &messages).await {
                    Ok(r) => {
                        {
                            let mut db = cms.db.lock().unwrap();
                            crate::ai::record_usage(&mut db, &r, "i18n.translate");
                        }
                        let cleaned = r.text.trim()
                            .trim_start_matches("```json").trim_start_matches("```")
                            .trim_end_matches("```").trim().to_string();
                        match serde_json::from_str::<Json>(&cleaned) {
                            Ok(v) if v.is_object() => (v, "llm"),
                            _ => (payload.clone(), "mock"),
                        }
                    }
                    Err(_) => (payload.clone(), "mock"),
                }
            } else {
                (payload.clone(), "mock")
            };
            // 3) 组装译稿数据：非文本字段原样复制，文本字段替换
            let mut data = src_data.clone();
            for f in text_fields {
                if let Some(v) = translated[f].as_str() {
                    data[f] = json!(if source_kind == "mock" {
                        mock_translate(v, &target)
                    } else { v.to_string() });
                }
            }
            // 4) 落草稿（已存在则更新草稿，绝不直接发布）
            let mut db = cms.db.lock().unwrap();
            let existing = arr(&db, "entries").into_iter().find(|e|
                e["locale"] == target.as_str() && e["postType"] == source["postType"]
                && e["slug"] == source["slug"] && e["trashedAt"].is_null());
            let out = if let Some(ex) = existing {
                if let Some(stored) = db["entries"].as_array_mut().unwrap()
                    .iter_mut().find(|e| e["id"] == ex["id"])
                {
                    stored["draftData"] = data;
                    stored["status"] = json!("draft");
                    stored["translatedFromVersion"] = source["version"].clone();
                    stored["translationSource"] = json!(source_kind);
                    stored["updatedAt"] = json!(now());
                    stored.clone()
                } else { ex }
            } else {
                let id = next_id(&mut db);
                let entry = json!({
                    "id": id, "siteSlug": source["siteSlug"], "postType": source["postType"],
                    "slug": source["slug"], "locale": target, "status": "draft",
                    "draftData": data, "publishedData": null,
                    "version": 1, "authorId": null,
                    "translatedFromVersion": source["version"],
                    "translationSource": source_kind,
                    "createdAt": now(), "updatedAt": now(), "publishedAt": null,
                    "scheduledAt": null, "unpublishAt": null, "trashedAt": null,
                    "versions": []});
                db["entries"].as_array_mut().unwrap().push(entry.clone());
                entry
            };
            audit(&mut db, &auth.actor, "i18n.translate",
                  &out["id"].to_string(), &format!("{} -> {target} ({source_kind})", source["slug"].as_str().unwrap_or("")));
            return ok(json!({"entry": out, "source": source_kind,
                             "note": if source_kind == "mock" {
                                 "未配置 AI 服务商，已生成标注占位稿，配置后可一键重译"
                             } else { "AI 译稿已存为草稿，审校后发布" }}));
        }
        ("GET", [p, s2]) if p == "analytics" && s2 == "summary" => {
            let db = cms.db.lock().unwrap();
            return ok(analytics_summary(&db));
        }
        ("GET", [p]) if p == "theme" => {
            let db = cms.db.lock().unwrap();
            let (active, _meta, settings) = crate::theme::active_theme(&db);
            return ok(json!({"active": active, "themes": crate::theme::list_themes(),
                             "settings": settings}));
        }
        ("PUT", [p]) if p == "theme" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            if db["settings"].is_null() { db["settings"] = json!({}); }
            if let Some(id) = body["active"].as_str() {
                if !crate::theme::list_themes().iter().any(|t| t["id"] == id) {
                    return fail(422, "unknown_theme", "主题不存在");
                }
                db["settings"]["activeTheme"] = json!(id);
            }
            if body["settings"].is_object() {
                // 设置按主题隔离存储
                let active = db["settings"]["activeTheme"].as_str()
                    .unwrap_or("trade-basic").to_string();
                if db["settings"]["themeSettingsByTheme"].is_null() {
                    db["settings"]["themeSettingsByTheme"] = json!({});
                }
                if db["settings"]["themeSettingsByTheme"][&active].is_null() {
                    db["settings"]["themeSettingsByTheme"][&active] = json!({});
                }
                for (k, v) in body["settings"].as_object().unwrap() {
                    db["settings"]["themeSettingsByTheme"][&active][k] = v.clone();
                }
            }
            audit(&mut db, &auth.actor, "theme.update", "theme", "");
            let (active, _m, settings) = crate::theme::active_theme(&db);
            return ok(json!({"active": active, "settings": settings}));
        }
        ("GET", [p]) if p == "organization" => {
            let db = cms.db.lock().unwrap();
            return ok(db["organization"].clone());
        }
        ("PATCH", [p]) if p == "organization" => {
            if let Err(r) = auth.require("org:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            for k in ["name", "slug", "mfaPolicy", "notifications"] {
                if !body[k].is_null() {
                    db["organization"][k] = body[k].clone();
                }
            }
            audit(&mut db, &auth.actor, "organization.update", "organization", "");
            return ok(db["organization"].clone());
        }
        ("GET", [p]) if p == "users" => {
            if let Err(r) = auth.require("user:manage") { return r; }
            let db = cms.db.lock().unwrap();
            return ok(json!({"items": arr(&db, "users").iter().map(public_user).collect::<Vec<_>>()}));
        }
        ("GET", [p, id]) if p == "users" => {
            if let Err(r) = auth.require("user:manage") { return r; }
            let db = cms.db.lock().unwrap();
            return match arr(&db, "users").iter().find(|u| u["id"].to_string() == *id) {
                Some(u) => ok(public_user(u)),
                None => fail(404, "not_found", "用户不存在"),
            };
        }
        ("PATCH", [p, id, action]) if p == "users" && (action == "profile" || action == "role") => {
            let is_self = auth.user.as_ref().map(|u| u["id"].to_string() == *id).unwrap_or(false);
            if action == "role" || !is_self {
                if let Err(r) = auth.require("user:manage") { return r; }
            }
            let mut db = cms.db.lock().unwrap();
            let Some(u) = db["users"].as_array_mut().unwrap()
                .iter_mut().find(|u| u["id"].to_string() == *id)
            else { return fail(404, "not_found", "用户不存在") };
            for k in ["displayName", "bio", "title", "timezone", "locale", "status"] {
                if !body[k].is_null() { u[k] = body[k].clone(); }
            }
            if action == "role" {
                if let Some(role) = body["role"].as_str() {
                    if ["owner", "admin", "editor", "writer", "viewer"].contains(&role) {
                        u["role"] = json!(role);
                    }
                }
                if !body["allowedPostTypes"].is_null() {
                    u["allowedPostTypes"] = body["allowedPostTypes"].clone();
                }
            }
            let out = public_user(u);
            audit(&mut db, &auth.actor, "user.update", id, action);
            return ok(out);
        }
        ("POST", [p, id, action]) if p == "users" => {
            if let Err(r) = auth.require("user:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            match action.as_str() {
                "revoke-sessions" => {
                    db["sessions"] = json!(arr(&db, "sessions").into_iter()
                        .filter(|x| x["userId"].to_string() != *id).collect::<Vec<_>>());
                    return ok(json!({"ok": true}));
                }
                "send-password-reset" => {
                    let token = rand_hex(24);
                    if let Some(u) = db["users"].as_array_mut().unwrap()
                        .iter_mut().find(|u| u["id"].to_string() == *id)
                    {
                        u["resetTokenHash"] = json!(sha256_hex(&token));
                        u["resetExpiresAt"] = json!(now() + 3600);
                    }
                    return ok(json!({"ok": true, "devResetToken": token}));
                }
                "reset-mfa" => {
                    if let Some(u) = db["users"].as_array_mut().unwrap()
                        .iter_mut().find(|u| u["id"].to_string() == *id)
                    {
                        u["totpEnabled"] = json!(false);
                        u["totpSecret"] = Json::Null;
                        u["totpPendingSecret"] = Json::Null;
                        u["recoveryCodeHashes"] = json!([]);
                        u["mfaTokenHash"] = Json::Null;
                        u["mfaExpiresAt"] = json!(0);
                    }
                    audit(&mut db, &auth.actor, "user.reset_mfa", id, "");
                    return ok(json!({"ok": true, "note": "已清除该用户的 MFA 绑定"}));
                }
                _ => return fail(404, "not_found", "操作不存在"),
            }
        }
        ("GET", [p]) if p == "invitations" => {
            if let Err(r) = auth.require("user:manage") { return r; }
            let db = cms.db.lock().unwrap();
            let items: Vec<Json> = arr(&db, "invitations").iter().map(|i| json!({
                "id": i["id"], "email": i["email"], "role": i["role"],
                "expiresAt": i["expiresAt"], "acceptedAt": i["acceptedAt"],
                "createdAt": i["createdAt"]})).collect();
            return ok(json!({"items": items}));
        }
        ("POST", [p]) if p == "invitations" => {
            if let Err(r) = auth.require("user:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            let token = rand_hex(24);
            let id = next_id(&mut db);
            let inv = json!({"id": id, "email": body["email"], "role": body["role"].as_str().unwrap_or("editor"),
                "allowedPostTypes": body["allowedPostTypes"].clone(),
                "tokenHash": sha256_hex(&token), "expiresAt": now() + 7 * 86400,
                "acceptedAt": null, "createdAt": now()});
            db["invitations"].as_array_mut().unwrap().push(inv);
            audit(&mut db, &auth.actor, "invitation.create", body["email"].as_str().unwrap_or(""), "");
            return created(json!({"id": id, "inviteToken": token,
                "acceptUrl": format!("/accept-invite?token={token}")}));
        }
        ("DELETE", [p, id]) if p == "invitations" => {
            if let Err(r) = auth.require("user:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            db["invitations"] = json!(arr(&db, "invitations").into_iter()
                .filter(|i| i["id"].to_string() != *id).collect::<Vec<_>>());
            return ok(json!({"ok": true}));
        }
        ("GET", [p]) if p == "audit-logs" => {
            if let Err(r) = auth.require("audit:read") { return r; }
            let db = cms.db.lock().unwrap();
            let mut items = arr(&db, "auditLogs");
            if let Some(a) = query.get("action") {
                items.retain(|x| x["action"].as_str().map(|s| s.contains(a.as_str())).unwrap_or(false));
            }
            items.reverse();
            return ok(json!({"items": items.into_iter().take(200).collect::<Vec<_>>()}));
        }
        ("GET", [p, s]) if p == "audit-logs" && s == "export" => {
            if let Err(r) = auth.require("audit:read") { return r; }
            let db = cms.db.lock().unwrap();
            let out = arr(&db, "auditLogs").iter()
                .map(|x| x.to_string()).collect::<Vec<_>>().join("\n");
            return text_resp("application/x-ndjson", out);
        }
        ("GET", [p, s]) if p == "system" && s == "runtime" => {
            return ok(json!({
                "version": "0.2.0", "kernel": "Laravel for Rust 0.4",
                "pluginRuntime": "Lumen (sandbox process)",
                "planes": ["admin", "agent", "delivery", "mcp"],
                "storage": cms.storage.describe(),
                "mediaStorage": "local disk (/media-files/)",
                "auth": {"password": true, "mfa": true, "passkey": false, "oidc": false},
                "ai": {"providersConfigured": cms.db.lock().unwrap()["aiSettings"]["providers"].as_array().map(|a| a.len()).unwrap_or(0)},
                "collab": false
            }));
        }
        ("GET", [p]) if p == "templates" => {
            let items: Vec<Json> = builtin_templates().iter().map(|t| json!({
                "slug": t["slug"], "kind": t["kind"], "name": t["name"],
                "category": t["category"], "summary": t["summary"]})).collect();
            return ok(json!({"items": items}));
        }
        ("GET", [p]) if p == "sites" => {
            let db = cms.db.lock().unwrap();
            let items: Vec<Json> = arr(&db, "sites").into_iter()
                .filter(|s| s["deletedAt"].is_null()).collect();
            return ok(json!({"items": items}));
        }
        ("GET", [p, s]) if p == "sites" && s == "trash" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let db = cms.db.lock().unwrap();
            let items: Vec<Json> = arr(&db, "sites").into_iter()
                .filter(|x| !x["deletedAt"].is_null()).collect();
            return ok(json!({"items": items}));
        }
        ("POST", [p]) if p == "sites" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            let slug = slugify(body["slug"].as_str().unwrap_or(body["name"].as_str().unwrap_or("site")));
            if arr(&db, "sites").iter().any(|s| s["slug"] == slug && s["deletedAt"].is_null()) {
                return fail(409, "conflict", "站点 slug 已存在");
            }
            let id = next_id(&mut db);
            let site = json!({"id": id, "slug": slug,
                "name": body["name"].as_str().unwrap_or("新站点"),
                "baseUrl": body["baseUrl"].as_str().unwrap_or(""),
                "timezone": body["timezone"].as_str().unwrap_or("Asia/Shanghai"),
                "defaultLocale": body["defaultLocale"].as_str().unwrap_or("zh-CN"),
                "locales": body["locales"].clone(),
                "instruction": body["instruction"].as_str().unwrap_or(""),
                "agentWritesPaused": false, "deletedAt": null,
                "visibility": default_visibility(), "createdAt": now()});
            db["sites"].as_array_mut().unwrap().push(site.clone());
            audit(&mut db, &auth.actor, "site.create", &slug, "");
            return created(site);
        }
        _ => {}
    }

    // ---- AI 服务商配置 ----
    if parts.first().map(|s| s.as_str()) == Some("ai") {
        return ai_api(cms, method, &parts[1..], body, auth).await;
    }

    // ---- 站点作用域 ----
    if parts.len() >= 2 && parts[0] == "sites" {
        return site_scoped(cms, method, &parts[1], &parts[2..], query, body, auth, idem).await;
    }
    fail(404, "not_found", "路由不存在")
}

async fn site_scoped(
    cms: &Cms, method: &str, site_slug: &str, parts: &[String],
    query: &HashMap<String, String>, body: &Json, auth: &Auth, idem: Option<&str>,
) -> Resp {
    {
        let mut db = cms.db.lock().unwrap();
        ensure_db(&mut db);
        apply_schedules(&mut db);
        if site_of(&db, site_slug).is_none()
            && !(method == "POST" && parts == ["restore"])
        {
            return fail(404, "not_found", "站点不存在");
        }
    }
    match (method, parts) {
        ("GET", []) => {
            let db = cms.db.lock().unwrap();
            return ok(site_of(&db, site_slug).cloned().unwrap_or(Json::Null));
        }
        ("PATCH", []) => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            let Some(s) = db["sites"].as_array_mut().unwrap()
                .iter_mut().find(|x| x["slug"] == site_slug)
            else { return fail(404, "not_found", "站点不存在") };
            for k in ["name", "baseUrl", "timezone", "defaultLocale", "locales", "instruction"] {
                if !body[k].is_null() { s[k] = body[k].clone(); }
            }
            let out = s.clone();
            audit(&mut db, &auth.actor, "site.update", site_slug, "");
            return ok(out);
        }
        ("DELETE", []) => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            if query.get("permanent").map(|s| s.as_str()) == Some("true") {
                db["sites"] = json!(arr(&db, "sites").into_iter()
                    .filter(|x| x["slug"] != site_slug).collect::<Vec<_>>());
                for key in ["postTypes", "components", "entries", "media", "redirects", "webhooks", "apiKeys"] {
                    db[key] = json!(arr(&db, key).into_iter()
                        .filter(|x| x["siteSlug"] != site_slug).collect::<Vec<_>>());
                }
            } else if let Some(s) = db["sites"].as_array_mut().unwrap()
                .iter_mut().find(|x| x["slug"] == site_slug)
            {
                s["deletedAt"] = json!(now());
            }
            audit(&mut db, &auth.actor, "site.delete", site_slug, "");
            return ok(json!({"ok": true}));
        }
        ("POST", [p]) if p == "restore" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            if let Some(s) = db["sites"].as_array_mut().unwrap()
                .iter_mut().find(|x| x["slug"] == site_slug)
            {
                s["deletedAt"] = Json::Null;
                return ok(s.clone());
            }
            return fail(404, "not_found", "站点不存在");
        }
        ("GET", [p]) if p == "visibility" => {
            let db = cms.db.lock().unwrap();
            return ok(site_of(&db, site_slug).map(|s| s["visibility"].clone()).unwrap_or(Json::Null));
        }
        ("PATCH", [p]) if p == "visibility" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            let Some(s) = db["sites"].as_array_mut().unwrap()
                .iter_mut().find(|x| x["slug"] == site_slug)
            else { return fail(404, "not_found", "站点不存在") };
            // 深合并一层
            if let Some(obj) = body.as_object() {
                for (k, v) in obj {
                    if v.is_object() && s["visibility"][k].is_object() {
                        for (k2, v2) in v.as_object().unwrap() {
                            s["visibility"][k][k2] = v2.clone();
                        }
                    } else {
                        s["visibility"][k] = v.clone();
                    }
                }
            }
            let out = s["visibility"].clone();
            audit(&mut db, &auth.actor, "visibility.update", site_slug, "");
            return ok(out);
        }
        ("GET", [p, _v, name]) if p == "visibility" => {
            let db = cms.db.lock().unwrap();
            return match artifact(&db, site_slug, name) {
                Some((ct, b)) => text_resp(&ct, b),
                None => fail(404, "not_found", "产物不存在"),
            };
        }
        ("POST", [p, action]) if p == "agent-writes" => {
            if let Err(r) = auth.require("api_key:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            if let Some(s) = db["sites"].as_array_mut().unwrap()
                .iter_mut().find(|x| x["slug"] == site_slug)
            {
                s["agentWritesPaused"] = json!(action == "pause");
            }
            audit(&mut db, &auth.actor, &format!("agent-writes.{action}"), site_slug, "");
            return ok(json!({"ok": true, "agentWritesPaused": action == "pause"}));
        }
        ("GET", [p]) if p == "export" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let db = cms.db.lock().unwrap();
            let mut lines = vec![json!({"type": "header", "data": {
                "format": "lumen-ndjson", "formatVersion": 1, "siteSlug": site_slug,
                "exportedAt": now()}}).to_string()];
            lines.push(json!({"type": "schema", "data": {
                "components": arr(&db, "components").into_iter()
                    .filter(|c| c["siteSlug"] == site_slug).collect::<Vec<_>>(),
                "postTypes": arr(&db, "postTypes").into_iter()
                    .filter(|c| c["siteSlug"] == site_slug).collect::<Vec<_>>()}}).to_string());
            for e in arr(&db, "entries").iter().filter(|e| e["siteSlug"] == site_slug) {
                lines.push(json!({"type": "entry", "data": e}).to_string());
            }
            for r in arr(&db, "redirects").iter().filter(|r| r["siteSlug"] == site_slug) {
                lines.push(json!({"type": "redirect", "data": r}).to_string());
            }
            for m in arr(&db, "media").iter().filter(|m| m["siteSlug"] == site_slug) {
                lines.push(json!({"type": "media", "data": m}).to_string());
            }
            return text_resp("application/x-ndjson", lines.join("\n"));
        }
        ("POST", [p]) if p == "import" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let dry = query.get("dryRun").map(|s| s.as_str()) == Some("true")
                || body["dryRun"].as_bool().unwrap_or(false);
            let ndjson = body["ndjson"].as_str().unwrap_or("");
            let mut db = cms.db.lock().unwrap();
            let mut counts = json!({"entries": 0, "redirects": 0, "media": 0, "schema": 0});
            for line in ndjson.lines().filter(|l| !l.trim().is_empty()) {
                let Ok(rec) = serde_json::from_str::<Json>(line) else { continue };
                match rec["type"].as_str().unwrap_or("") {
                    "schema" => {
                        counts["schema"] = json!(counts["schema"].as_i64().unwrap() + 1);
                        if !dry {
                            apply_schema(&mut db, site_slug, &rec["data"], &auth.actor);
                        }
                    }
                    "entry" => {
                        counts["entries"] = json!(counts["entries"].as_i64().unwrap() + 1);
                        if !dry {
                            let mut e = rec["data"].clone();
                            e["siteSlug"] = json!(site_slug);
                            let exists = arr(&db, "entries").iter().any(|x|
                                x["siteSlug"] == site_slug && x["postType"] == e["postType"]
                                && x["slug"] == e["slug"] && x["locale"] == e["locale"]);
                            if !exists {
                                e["id"] = json!(next_id(&mut db));
                                db["entries"].as_array_mut().unwrap().push(e);
                            }
                        }
                    }
                    "redirect" => {
                        counts["redirects"] = json!(counts["redirects"].as_i64().unwrap() + 1);
                        if !dry {
                            let mut r = rec["data"].clone();
                            r["siteSlug"] = json!(site_slug);
                            r["id"] = json!(next_id(&mut db));
                            db["redirects"].as_array_mut().unwrap().push(r);
                        }
                    }
                    "media" => {
                        counts["media"] = json!(counts["media"].as_i64().unwrap() + 1);
                        if !dry {
                            let mut m = rec["data"].clone();
                            m["siteSlug"] = json!(site_slug);
                            m["id"] = json!(next_id(&mut db));
                            db["media"].as_array_mut().unwrap().push(m);
                        }
                    }
                    _ => {}
                }
            }
            audit(&mut db, &auth.actor, "site.import", site_slug,
                  &format!("dryRun={dry} {counts}"));
            return ok(json!({"ok": true, "dryRun": dry, "counts": counts}));
        }
        ("GET", [p]) if p == "schema" => {
            if let Err(r) = auth.require("schema:read") { return r; }
            let db = cms.db.lock().unwrap();
            return ok(json!({
                "siteSlug": site_slug,
                "postTypes": arr(&db, "postTypes").into_iter()
                    .filter(|x| x["siteSlug"] == site_slug).collect::<Vec<_>>(),
                "components": arr(&db, "components").into_iter()
                    .filter(|x| x["siteSlug"] == site_slug).collect::<Vec<_>>(),
                "fieldTypes": FIELD_TYPES,
                "instructionCoverage": instruction_coverage(&db, site_slug),
            }));
        }
        ("POST", [p, s]) if p == "schema" && s == "apply" => {
            if let Err(r) = auth.require("schema:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            return ok(apply_schema(&mut db, site_slug, body, &auth.actor));
        }
        ("GET", [p]) if p == "codegen" => {
            if let Err(r) = auth.require("schema:read") { return r; }
            let db = cms.db.lock().unwrap();
            return text_resp("text/typescript", codegen_ts(&db, site_slug));
        }
        ("POST", [p, slug, s]) if p == "templates" && s == "install" => {
            if let Err(r) = auth.require("schema:manage") { return r; }
            let Some(tpl) = builtin_templates().into_iter().find(|t| t["slug"] == *slug)
            else { return fail(404, "not_found", "模板不存在") };
            let mut db = cms.db.lock().unwrap();
            let applied = apply_schema(&mut db, site_slug, &tpl["schema"], &auth.actor);
            let mut seeded = 0;
            for seed in tpl["seed"].as_array().cloned().unwrap_or_default() {
                let exists = arr(&db, "entries").iter().any(|e|
                    e["siteSlug"] == site_slug && e["postType"] == seed["postType"]
                    && e["slug"] == seed["slug"]);
                if !exists {
                    let id = next_id(&mut db);
                    let status = seed["status"].as_str().unwrap_or("draft");
                    db["entries"].as_array_mut().unwrap().push(json!({
                        "id": id, "siteSlug": site_slug, "postType": seed["postType"],
                        "slug": seed["slug"], "locale": "zh-CN", "status": status,
                        "draftData": seed["data"],
                        "publishedData": if status == "published" { seed["data"].clone() } else { Json::Null },
                        "version": 1, "authorId": null, "createdAt": now(), "updatedAt": now(),
                        "publishedAt": if status == "published" { json!(now()) } else { Json::Null },
                        "scheduledAt": null, "unpublishAt": null, "trashedAt": null, "versions": []}));
                    seeded += 1;
                }
            }
            audit(&mut db, &auth.actor, "template.install", slug, "");
            return ok(json!({"ok": true, "applied": applied, "seeded": seeded}));
        }
        _ => {}
    }

    // 通用集合 CRUD：components / post-types / redirects / webhooks / api-keys
    if let Some(resp) = collection_crud(cms, method, site_slug, parts, query, body, auth) {
        return resp;
    }
    match parts {
        [p, pt, rest @ ..] if p == "collections" => {
            return entries_api(cms, method, site_slug, pt, rest, query, body, auth, idem).await;
        }
        [p, slug] if p == "singletons" => {
            return singleton_api(cms, method, site_slug, slug, body, auth).await;
        }
        [p, rest @ ..] if p == "media" => {
            return media_api(cms, method, site_slug, rest, query, body, auth);
        }
        [p, key] if p == "operations" => {
            let db = cms.db.lock().unwrap();
            let op = db["operations"][key].clone();
            if op.is_null() {
                return fail(404, "not_found", "幂等回执不存在");
            }
            return ok(op);
        }
        _ => {}
    }
    fail(404, "not_found", "路由不存在")
}

fn collection_crud(
    cms: &Cms, method: &str, site: &str, parts: &[String],
    _query: &HashMap<String, String>, body: &Json, auth: &Auth,
) -> Option<Resp> {
    let (key, cap_read, cap_write) = match parts.first().map(|s| s.as_str()) {
        Some("components") => ("components", "schema:read", "schema:manage"),
        Some("post-types") => ("postTypes", "schema:read", "schema:manage"),
        Some("redirects") => ("redirects", "site:manage", "site:manage"),
        Some("webhooks") => ("webhooks", "site:manage", "site:manage"),
        Some("api-keys") => ("apiKeys", "api_key:manage", "api_key:manage"),
        _ => return None,
    };
    let mut db = cms.db.lock().unwrap();
    let id_of = |x: &Json| -> String {
        if key == "components" || key == "postTypes" {
            x["slug"].as_str().unwrap_or("").to_string()
        } else {
            x["id"].to_string()
        }
    };
    match (method, parts) {
        ("GET", [_]) => {
            if let Err(r) = auth.require(cap_read) { return Some(r); }
            let items: Vec<Json> = arr(&db, key).into_iter()
                .filter(|x| x["siteSlug"] == site)
                .map(|mut x| {
                    if key == "apiKeys" { x.as_object_mut().unwrap().remove("secretHash"); }
                    if key == "webhooks" { x.as_object_mut().unwrap().remove("secretHash"); }
                    x
                }).collect();
            Some(ok(json!({"items": items})))
        }
        ("POST", [_]) => {
            if let Err(r) = auth.require(cap_write) { return Some(r); }
            let mut item = body.clone();
            item["siteSlug"] = json!(site);
            item["id"] = json!(next_id(&mut db));
            item["createdAt"] = json!(now());
            let mut secret = Json::Null;
            if key == "apiKeys" {
                let preset = body["preset"].as_str().unwrap_or("public_read");
                let raw = format!("lumen_{}_{}", preset, rand_hex(24));
                item["prefix"] = json!(raw.chars().take(18).collect::<String>());
                item["secretHash"] = json!(sha256_hex(&raw));
                item["scopes"] = json!(preset_scopes(preset));
                item["preset"] = json!(preset);
                item["revokedAt"] = Json::Null;
                item["lastUsedAt"] = Json::Null;
                if item["rateLimitPerMinute"].is_null() {
                    item["rateLimitPerMinute"] = json!(120);
                }
                if item["dailyQuota"].is_null() {
                    item["dailyQuota"] = json!(10000);
                }
                item["usageMinute"] = json!({"window": 0, "count": 0});
                item["usageDay"] = json!({"window": 0, "count": 0});
                secret = json!(raw);
            }
            if key == "webhooks" {
                let raw = rand_hex(24);
                item["secretHash"] = json!(sha256_hex(&raw));
                item["deliveries"] = json!([]);
                if item["enabled"].is_null() { item["enabled"] = json!(true); }
                secret = json!(raw);
            }
            if key == "redirects" && item["statusCode"].is_null() {
                item["statusCode"] = json!(301);
                item["hits"] = json!(0);
            }
            if (key == "components" || key == "postTypes")
                && arr(&db, key).iter().any(|x| x["siteSlug"] == site && x["slug"] == item["slug"])
            {
                return Some(fail(409, "conflict", "slug 已存在"));
            }
            if key == "postTypes" {
                // schema 版本快照
                let snap = item.clone();
                db["schemaVersions"].as_array_mut().unwrap().push(json!({
                    "siteSlug": site, "postType": item["slug"], "at": now(),
                    "actor": auth.actor, "fingerprint": sha256_hex(&snap.to_string()),
                    "snapshot": snap}));
            }
            db[key].as_array_mut().unwrap().push(item.clone());
            audit(&mut db, &auth.actor, &format!("{key}.create"), &id_of(&item), "");
            let mut out = item;
            out.as_object_mut().unwrap().remove("secretHash");
            if !secret.is_null() {
                out["secret"] = secret;
            }
            Some(created(out))
        }
        ("GET", [_, id]) => {
            if let Err(r) = auth.require(cap_read) { return Some(r); }
            match arr(&db, key).into_iter()
                .find(|x| x["siteSlug"] == site && id_of(x) == *id)
            {
                Some(mut x) => {
                    x.as_object_mut().unwrap().remove("secretHash");
                    Some(ok(x))
                }
                None => Some(fail(404, "not_found", "不存在")),
            }
        }
        ("GET", [_, id, sub]) if key == "postTypes" && sub == "schema-versions" => {
            if let Err(r) = auth.require(cap_read) { return Some(r); }
            let items: Vec<Json> = arr(&db, "schemaVersions").into_iter()
                .filter(|x| x["siteSlug"] == site && x["postType"] == *id).collect();
            Some(ok(json!({"items": items})))
        }
        ("PATCH", [_, id]) => {
            if let Err(r) = auth.require(cap_write) { return Some(r); }
            let Some(stored) = db[key].as_array_mut().unwrap()
                .iter_mut().find(|x| x["siteSlug"] == site && id_of(x) == *id)
            else { return Some(fail(404, "not_found", "不存在")) };
            if let Some(obj) = body.as_object() {
                for (k, v) in obj {
                    if k != "id" && k != "siteSlug" {
                        stored[k] = v.clone();
                    }
                }
            }
            let out = stored.clone();
            if key == "postTypes" {
                db["schemaVersions"].as_array_mut().unwrap().push(json!({
                    "siteSlug": site, "postType": id, "at": now(),
                    "actor": auth.actor, "fingerprint": sha256_hex(&out.to_string()),
                    "snapshot": out.clone()}));
            }
            audit(&mut db, &auth.actor, &format!("{key}.update"), id, "");
            Some(ok(out))
        }
        ("DELETE", [_, id]) => {
            if let Err(r) = auth.require(cap_write) { return Some(r); }
            if key == "apiKeys" {
                if let Some(stored) = db[key].as_array_mut().unwrap()
                    .iter_mut().find(|x| x["siteSlug"] == site && id_of(x) == *id)
                {
                    stored["revokedAt"] = json!(now());
                }
            } else {
                db[key] = json!(arr(&db, key).into_iter()
                    .filter(|x| !(x["siteSlug"] == site && id_of(x) == *id))
                    .collect::<Vec<_>>());
            }
            audit(&mut db, &auth.actor, &format!("{key}.delete"), id, "");
            Some(ok(json!({"ok": true})))
        }
        ("POST", [_, id, sub]) if key == "webhooks" && sub == "test" => {
            if let Err(r) = auth.require(cap_write) { return Some(r); }
            let payload = json!({"test": true, "webhookId": id});
            // 直接对该 webhook 投递
            let hook = arr(&db, "webhooks").into_iter()
                .find(|w| w["siteSlug"] == site && w["id"].to_string() == *id);
            match hook {
                Some(h) => {
                    let url = h["url"].as_str().unwrap_or("").to_string();
                    let (status, detail) = http_post(&url,
                        &json!({"event": "webhook.test", "data": payload}).to_string());
                    let did = next_id(&mut db);
                    if let Some(stored) = db["webhooks"].as_array_mut().unwrap()
                        .iter_mut().find(|w| w["id"] == h["id"])
                    {
                        stored["deliveries"].as_array_mut().unwrap().push(json!({
                            "id": did, "event": "webhook.test", "status": status,
                            "detail": detail, "at": now(), "attempts": 1, "payload": payload}));
                    }
                    Some(ok(json!({"ok": true, "status": status, "detail": detail})))
                }
                None => Some(fail(404, "not_found", "webhook 不存在")),
            }
        }
        ("GET", [_, id, sub]) if key == "webhooks" && sub == "deliveries" => {
            if let Err(r) = auth.require(cap_read) { return Some(r); }
            let hook = arr(&db, "webhooks").into_iter()
                .find(|w| w["siteSlug"] == site && w["id"].to_string() == *id);
            match hook {
                Some(h) => Some(ok(json!({"items": h["deliveries"]}))),
                None => Some(fail(404, "not_found", "webhook 不存在")),
            }
        }
        ("POST", [_, id, sub, did, replay])
            if key == "webhooks" && sub == "deliveries" && replay == "replay" =>
        {
            if let Err(r) = auth.require(cap_write) { return Some(r); }
            let hook = arr(&db, "webhooks").into_iter()
                .find(|w| w["siteSlug"] == site && w["id"].to_string() == *id);
            match hook {
                Some(h) => {
                    let delivery = h["deliveries"].as_array().cloned().unwrap_or_default()
                        .into_iter().find(|d| d["id"].to_string() == *did);
                    let url = h["url"].as_str().unwrap_or("").to_string();
                    let payload = delivery.map(|d| d["payload"].clone()).unwrap_or(json!({}));
                    let (status, detail) = http_post(&url,
                        &json!({"event": "replay", "data": payload}).to_string());
                    let nid = next_id(&mut db);
                    if let Some(stored) = db["webhooks"].as_array_mut().unwrap()
                        .iter_mut().find(|w| w["id"] == h["id"])
                    {
                        stored["deliveries"].as_array_mut().unwrap().push(json!({
                            "id": nid, "event": "replay", "status": status,
                            "detail": detail, "at": now(), "attempts": 1, "payload": payload}));
                    }
                    Some(ok(json!({"ok": true, "status": status})))
                }
                None => Some(fail(404, "not_found", "webhook 不存在")),
            }
        }
        _ => None,
    }
}

fn find_entry(db: &Json, site: &str, pt: &str, id_or_slug: &str) -> Option<Json> {
    arr(db, "entries").into_iter().find(|e| {
        e["siteSlug"] == site && e["postType"] == pt
            && (e["id"].to_string() == id_or_slug || e["slug"].as_str() == Some(id_or_slug))
    })
}

async fn entries_api(
    cms: &Cms, method: &str, site: &str, pt_slug: &str, parts: &[String],
    query: &HashMap<String, String>, body: &Json, auth: &Auth, idem: Option<&str>,
) -> Resp {
    // 幂等回放
    if method == "POST" {
        if let Some(key) = idem {
            let db = cms.db.lock().unwrap();
            let op = db["operations"][key].clone();
            if !op.is_null() && op["actor"] == auth.actor {
                return ok(op["result"].clone());
            }
        }
    }
    let pt = {
        let db = cms.db.lock().unwrap();
        post_type(&db, site, pt_slug).cloned()
    };
    let Some(pt) = pt else {
        return fail(404, "not_found", "内容类型不存在");
    };
    match (method, parts) {
        ("GET", [p]) if p == "entries" => {
            if let Err(r) = auth.require("entry:read") { return r; }
            let db = cms.db.lock().unwrap();
            let status = query.get("status").cloned();
            let q = query.get("q").cloned().unwrap_or_default().to_lowercase();
            let locale = query.get("locale").cloned();
            let base: Vec<Json> = arr(&db, "entries").into_iter()
                .filter(|e| e["siteSlug"] == site && e["postType"] == pt_slug)
                .filter(|e| locale.is_none() || e["locale"].as_str() == locale.as_deref())
                .filter(|e| q.is_empty() || e["draftData"].to_string().to_lowercase().contains(&q))
                .collect();
            // 状态 Tab 计数（随搜索词变化，不随当前 Tab 变化）
            let mut counts = json!({"all": 0, "draft": 0, "scheduled": 0,
                "published": 0, "archived": 0, "trashed": 0});
            for e in &base {
                if let Some(s) = e["status"].as_str() {
                    if s != "trashed" { counts["all"] = json!(counts["all"].as_i64().unwrap_or(0) + 1); }
                    if counts.get(s).is_some() {
                        counts[s] = json!(counts[s].as_i64().unwrap_or(0) + 1);
                    }
                }
            }
            let mut items: Vec<Json> = base.into_iter()
                .filter(|e| status.is_none()
                    || status.as_deref() == Some("all") && e["status"] != "trashed"
                    || e["status"].as_str() == status.as_deref())
                .collect();
            // filter[field]=value
            for (k, v) in query {
                if let Some(field) = k.strip_prefix("filter[").and_then(|s| s.strip_suffix(']')) {
                    items.retain(|e| e["draftData"][field].as_str() == Some(v.as_str())
                        || e["draftData"][field].to_string() == *v);
                }
            }
            let sort = query.get("sort").map(|s| s.as_str()).unwrap_or("-updatedAt");
            let (desc, field) = match sort.strip_prefix('-') {
                Some(f) => (true, f),
                None => (false, sort),
            };
            let title_of = |e: &Json| -> String {
                e["draftData"]["title"].as_str()
                    .or_else(|| e["draftData"]["name"].as_str())
                    .unwrap_or("").to_lowercase()
            };
            items.sort_by(|a, b| {
                let ord = if field == "title" {
                    title_of(a).cmp(&title_of(b))
                } else if field == "updatedAt" || field == "createdAt" {
                    a[field].as_i64().unwrap_or(0).cmp(&b[field].as_i64().unwrap_or(0))
                } else {
                    std::cmp::Ordering::Equal
                };
                if desc { ord.reverse() } else { ord }
            });
            let total = items.len();
            let limit: usize = query.get("limit").and_then(|s| s.parse().ok()).unwrap_or(50).min(200);
            ok(json!({"items": items.into_iter().take(limit)
                        .map(|e| entry_view(&e, Some(&pt))).collect::<Vec<_>>(),
                      "total": total, "counts": counts}))
        }
        ("POST", [p]) if p == "entries" => {
            if let Err(r) = auth.require("entry:create") { return r; }
            let mut db = cms.db.lock().unwrap();
            let data = if body["data"].is_object() { body["data"].clone() } else { body.clone() };
            let issues = validate_entry(&db, &pt, &data, false, None);
            if !issues.is_empty() {
                return fail_issues(issues);
            }
            let title = data[pt["slugSourceField"].as_str().unwrap_or("title")].as_str()
                .or(data["title"].as_str()).or(data["name"].as_str()).unwrap_or("entry");
            let slug = body["slug"].as_str().map(|s| slugify(s))
                .or(data["slug"].as_str().map(slugify))
                .unwrap_or_else(|| slugify(title));
            let id = next_id(&mut db);
            let entry = json!({
                "id": id, "siteSlug": site, "postType": pt_slug, "slug": slug,
                "locale": body["locale"].as_str().unwrap_or("zh-CN"),
                "status": "draft", "draftData": data, "publishedData": null,
                "version": 1,
                "authorId": auth.user.as_ref().map(|u| u["id"].clone()).unwrap_or(Json::Null),
                "createdAt": now(), "updatedAt": now(), "publishedAt": null,
                "scheduledAt": null, "unpublishAt": null, "trashedAt": null,
                "versions": []});
            let mut entry = entry;
            push_version(&mut entry, &auth.actor, "创建");
            db["entries"].as_array_mut().unwrap().push(entry.clone());
            audit(&mut db, &auth.actor, "entry.create", &format!("{pt_slug}/{id}"), "");
            fire_webhooks(&mut db, site, "entry.created", &entry_view(&entry, Some(&pt)));
            let result = entry_view(&entry, Some(&pt));
            if let Some(key) = idem {
                db["operations"][key] = json!({"actor": auth.actor, "result": result, "at": now()});
            }
            created(result)
        }
        ("POST", [p]) if p == "batch" => {
            if let Err(r) = auth.require("entry:edit_all") { return r; }
            let action = body["action"].as_str().unwrap_or("");
            let ids: Vec<i64> = body["ids"].as_array().cloned().unwrap_or_default()
                .iter().filter_map(|v| v.as_i64()).collect();
            let mut results = Vec::new();
            for id in ids {
                let resp = entry_transition(cms, site, pt_slug, &id.to_string(), action, body, auth).await;
                results.push(json!({"id": id, "ok": resp.status < 300,
                                    "error": resp.body["error"]["message"]}));
            }
            ok(json!({"results": results}))
        }
        ("GET", [p, field_key, s]) if p == "fields" && s == "options" => {
            if let Err(r) = auth.require("entry:read") { return r; }
            let db = cms.db.lock().unwrap();
            let field = pt["fields"].as_array().cloned().unwrap_or_default()
                .into_iter().find(|f| f["key"] == *field_key);
            let targets: Vec<String> = field.as_ref()
                .and_then(|f| f["constraints"]["targets"].as_array().cloned())
                .unwrap_or_default().iter()
                .filter_map(|t| t.as_str().map(|s| s.to_string())).collect();
            let q = query.get("q").cloned().unwrap_or_default().to_lowercase();
            let items: Vec<Json> = arr(&db, "entries").into_iter()
                .filter(|e| e["siteSlug"] == site && e["status"] != "trashed"
                    && (targets.is_empty() || targets.contains(&e["postType"].as_str().unwrap_or("").to_string())))
                .filter(|e| q.is_empty() || e["draftData"].to_string().to_lowercase().contains(&q))
                .take(50)
                .map(|e| {
                    let t = post_type(&db, site, e["postType"].as_str().unwrap_or(""));
                    json!({"id": e["id"], "postType": e["postType"], "slug": e["slug"],
                           "label": entry_view(&e, t)["title"]})
                }).collect();
            ok(json!({"items": items}))
        }
        ("GET", [p, id]) if p == "entries" => {
            if let Err(r) = auth.require("entry:read") { return r; }
            let db = cms.db.lock().unwrap();
            match find_entry(&db, site, pt_slug, id) {
                Some(e) => ok(entry_view(&e, Some(&pt))),
                None => fail(404, "not_found", "条目不存在"),
            }
        }
        ("PATCH", [p, id]) if p == "entries" => {
            let mut db = cms.db.lock().unwrap();
            let Some(existing) = find_entry(&db, site, pt_slug, id) else {
                return fail(404, "not_found", "条目不存在");
            };
            // 权限：edit_all 或 edit_own
            let own = auth.user.as_ref().map(|u| u["id"] == existing["authorId"]).unwrap_or(false);
            if !auth.has("entry:edit_all") && !(auth.has("entry:edit_own") && own) {
                return fail(403, "forbidden", "无编辑权限（writer 只能改自己的）");
            }
            if let Some(expected) = body["expectedVersion"].as_i64() {
                if expected != existing["version"].as_i64().unwrap_or(1) {
                    return fail(409, "version_conflict", "版本冲突，请刷新后重试");
                }
            }
            let mut data = existing["draftData"].clone();
            let patch = if body["data"].is_object() { &body["data"] } else { body };
            if let Some(obj) = patch.as_object() {
                for (k, v) in obj {
                    if ["expectedVersion", "slug", "locale", "message"].contains(&k.as_str()) {
                        continue;
                    }
                    if v.is_null() {
                        data.as_object_mut().unwrap().remove(k);
                    } else {
                        data[k] = v.clone();
                    }
                }
            }
            let issues = validate_entry(&db, &pt, &data, false, existing["id"].as_i64());
            if !issues.is_empty() {
                return fail_issues(issues);
            }
            let eid = existing["id"].clone();
            let old_slug = existing["slug"].as_str().unwrap_or("").to_string();
            let was_published = existing["status"] == "published";
            let new_slug = body["slug"].as_str().map(slugify);
            let Some(stored) = db["entries"].as_array_mut().unwrap()
                .iter_mut().find(|e| e["id"] == eid)
            else { return fail(404, "not_found", "条目不存在") };
            stored["draftData"] = data;
            if let Some(ns) = &new_slug {
                stored["slug"] = json!(ns);
            }
            if stored["status"] == "trashed" {
                // 回收站内编辑保持 trashed
            } else if stored["status"] == "archived" {
                stored["status"] = json!("draft");
            }
            stored["version"] = json!(stored["version"].as_i64().unwrap_or(1) + 1);
            stored["updatedAt"] = json!(now());
            push_version(stored, &auth.actor, body["message"].as_str().unwrap_or("更新草稿"));
            let out = entry_view(stored, Some(&pt));
            if was_published {
                if let Some(ns) = &new_slug {
                    if *ns != old_slug {
                        let tpl = pt["urlTemplate"].as_str().unwrap_or("");
                        let from = if tpl.is_empty() { format!("/{pt_slug}/{old_slug}") }
                            else { tpl.replace("{slug}", &old_slug) };
                        let to = if tpl.is_empty() { format!("/{pt_slug}/{ns}") }
                            else { tpl.replace("{slug}", ns) };
                        let rid = next_id(&mut db);
                        db["redirects"].as_array_mut().unwrap().push(json!({
                            "id": rid, "siteSlug": site, "fromPath": from, "toPath": to,
                            "statusCode": 301, "hits": 0, "createdAt": now()}));
                    }
                }
            }
            audit(&mut db, &auth.actor, "entry.update", &format!("{pt_slug}/{eid}"), "");
            fire_webhooks(&mut db, site, "entry.updated", &out);
            ok(out)
        }
        ("DELETE", [p, id]) if p == "entries" => {
            if let Err(r) = auth.require("entry:delete") { return r; }
            let purge = query.get("purge").map(|s| s.as_str()) == Some("true")
                || body["purge"].as_bool().unwrap_or(false);
            let mut db = cms.db.lock().unwrap();
            let Some(existing) = find_entry(&db, site, pt_slug, id) else {
                return fail(404, "not_found", "条目不存在");
            };
            let eid = existing["id"].clone();
            if purge {
                // 引用保护
                let referenced = arr(&db, "entries").iter().any(|e| {
                    e["id"] != eid && e["draftData"].to_string()
                        .contains(&format!("\"{}\"", eid.as_i64().unwrap_or(-1)))
                        && e["status"] != "trashed"
                });
                if referenced && !body["force"].as_bool().unwrap_or(false) {
                    return fail(409, "reference_in_use", "条目被其他内容引用，需 force 才能永久删除");
                }
                db["entries"] = json!(arr(&db, "entries").into_iter()
                    .filter(|e| e["id"] != eid).collect::<Vec<_>>());
                audit(&mut db, &auth.actor, "entry.purge", &format!("{pt_slug}/{eid}"), "");
                fire_webhooks(&mut db, site, "entry.purged", &json!({"id": eid}));
            } else {
                if let Some(stored) = db["entries"].as_array_mut().unwrap()
                    .iter_mut().find(|e| e["id"] == eid)
                {
                    stored["status"] = json!("trashed");
                    stored["trashedAt"] = json!(now());
                    stored["version"] = json!(stored["version"].as_i64().unwrap_or(1) + 1);
                    push_version(stored, &auth.actor, "移入回收站");
                }
                audit(&mut db, &auth.actor, "entry.trash", &format!("{pt_slug}/{eid}"), "");
                fire_webhooks(&mut db, site, "entry.trashed", &json!({"id": eid}));
            }
            ok(json!({"ok": true}))
        }
        ("POST", [p, id, action]) if p == "entries" => {
            entry_transition(cms, site, pt_slug, id, action, body, auth).await
        }
        ("GET", [p, id, s]) if p == "entries" && s == "versions" => {
            if let Err(r) = auth.require("entry:read") { return r; }
            let db = cms.db.lock().unwrap();
            match find_entry(&db, site, pt_slug, id) {
                Some(e) => {
                    let mut vs = e["versions"].as_array().cloned().unwrap_or_default();
                    vs.reverse();
                    ok(json!({"items": vs}))
                }
                None => fail(404, "not_found", "条目不存在"),
            }
        }
        ("GET", [p, id, s, from, d, to]) if p == "entries" && s == "versions" && d == "diff" => {
            if let Err(r) = auth.require("entry:read") { return r; }
            let db = cms.db.lock().unwrap();
            let Some(e) = find_entry(&db, site, pt_slug, id) else {
                return fail(404, "not_found", "条目不存在");
            };
            let get_v = |v: &str| e["versions"].as_array().cloned().unwrap_or_default()
                .into_iter().find(|x| x["version"].to_string() == v)
                .map(|x| x["data"].clone()).unwrap_or(Json::Null);
            let (a, b) = (get_v(from), get_v(to));
            let mut changes = Vec::new();
            let mut keys: std::collections::HashSet<String> = a.as_object()
                .map(|o| o.keys().cloned().collect()).unwrap_or_default();
            if let Some(o) = b.as_object() {
                keys.extend(o.keys().cloned());
            }
            for k in keys {
                if a[&k] != b[&k] {
                    changes.push(json!({"field": k, "from": a[&k], "to": b[&k]}));
                }
            }
            ok(json!({"from": from, "to": to, "changes": changes}))
        }
        ("POST", [p, id, s, version, r]) if p == "entries" && s == "versions" && r == "restore" => {
            if let Err(r2) = auth.require("entry:edit_all") { return r2; }
            let mut db = cms.db.lock().unwrap();
            let Some(existing) = find_entry(&db, site, pt_slug, id) else {
                return fail(404, "not_found", "条目不存在");
            };
            let snap = existing["versions"].as_array().cloned().unwrap_or_default()
                .into_iter().find(|x| x["version"].to_string() == *version);
            let Some(snap) = snap else {
                return fail(404, "not_found", "版本不存在");
            };
            let eid = existing["id"].clone();
            let Some(stored) = db["entries"].as_array_mut().unwrap()
                .iter_mut().find(|e| e["id"] == eid)
            else { return fail(404, "not_found", "条目不存在") };
            stored["draftData"] = snap["data"].clone();
            stored["version"] = json!(stored["version"].as_i64().unwrap_or(1) + 1);
            stored["updatedAt"] = json!(now());
            push_version(stored, &auth.actor, &format!("恢复到版本 {version}"));
            let out = entry_view(stored, Some(&pt));
            audit(&mut db, &auth.actor, "entry.version.restore",
                  &format!("{pt_slug}/{eid}"), version);
            ok(out)
        }
        _ => fail(404, "not_found", "路由不存在"),
    }
}

async fn entry_transition(
    cms: &Cms, site: &str, pt_slug: &str, id: &str, action: &str,
    body: &Json, auth: &Auth,
) -> Resp {
    let (pt, existing) = {
        let db = cms.db.lock().unwrap();
        (post_type(&db, site, pt_slug).cloned(), find_entry(&db, site, pt_slug, id))
    };
    let (Some(pt), Some(existing)) = (pt, existing) else {
        return fail(404, "not_found", "条目或类型不存在");
    };
    let eid = existing["id"].clone();
    match action {
        "publish" | "schedule" => {
            if let Err(r) = auth.require("entry:publish") { return r; }
            {
                let db = cms.db.lock().unwrap();
                let issues = validate_entry(&db, &pt, &existing["draftData"], true,
                                            eid.as_i64());
                if !issues.is_empty() {
                    return fail_issues(issues);
                }
            }
            // 插件发布钩子（SEO 评分等 waterfall）
            let mut payload = flatten(&existing);
            payload["_role"] = json!(auth.role);
            let checked = match cms.kernel.dispatch("entry.beforePublish", payload).await {
                Ok(v) => v,
                Err(e) => return fail(422, "hook_rejected", &e),
            };
            let out = {
            let mut db = cms.db.lock().unwrap();
            let Some(stored) = db["entries"].as_array_mut().unwrap()
                .iter_mut().find(|e| e["id"] == eid)
            else { return fail(404, "not_found", "条目不存在") };
            // 钩子写回的字段（如 seoScore）同步进 draftData
            if let Some(obj) = checked.as_object() {
                for (k, v) in obj {
                    if !["id", "type", "status", "slug", "rev", "_role", "title"].contains(&k.as_str())
                        || stored["draftData"][k] != *v && k == "title"
                    {
                        if k != "_role" {
                            stored["draftData"][k] = v.clone();
                        }
                    }
                }
            }
            if action == "schedule" {
                stored["status"] = json!("scheduled");
                stored["scheduledAt"] = body["scheduledAt"].clone();
                stored["unpublishAt"] = body["unpublishAt"].clone();
            } else {
                stored["status"] = json!("published");
                stored["publishedData"] = stored["draftData"].clone();
                stored["publishedAt"] = json!(now());
                stored["unpublishAt"] = body["unpublishAt"].clone();
            }
            stored["version"] = json!(stored["version"].as_i64().unwrap_or(1) + 1);
            stored["updatedAt"] = json!(now());
            push_version(stored, &auth.actor,
                         if action == "publish" { "发布" } else { "定时发布" });
            let out = entry_view(stored, Some(&pt));
            audit(&mut db, &auth.actor, &format!("entry.{action}"),
                  &format!("{pt_slug}/{eid}"), "");
            fire_webhooks(&mut db, site,
                          if action == "publish" { "entry.published" } else { "entry.scheduled" },
                          &out);
            out
            };
            let _ = cms.kernel.dispatch("entry.afterPublish", out.clone()).await;
            ok(out)
        }
        "unpublish" | "archive" | "restore" => {
            if let Err(r) = auth.require("entry:edit_all") { return r; }
            let mut db = cms.db.lock().unwrap();
            let Some(stored) = db["entries"].as_array_mut().unwrap()
                .iter_mut().find(|e| e["id"] == eid)
            else { return fail(404, "not_found", "条目不存在") };
            stored["status"] = json!(match action {
                "unpublish" => "draft",
                "archive" => "archived",
                _ => "draft",
            });
            if action == "restore" {
                stored["trashedAt"] = Json::Null;
            }
            stored["version"] = json!(stored["version"].as_i64().unwrap_or(1) + 1);
            stored["updatedAt"] = json!(now());
            push_version(stored, &auth.actor, action);
            let out = entry_view(stored, Some(&pt));
            audit(&mut db, &auth.actor, &format!("entry.{action}"),
                  &format!("{pt_slug}/{eid}"), "");
            fire_webhooks(&mut db, site, &format!("entry.{}",
                match action { "unpublish" => "unpublished", "archive" => "archived", _ => "restored" }),
                &out);
            ok(out)
        }
        "preview-token" => {
            if let Err(r) = auth.require("entry:read") { return r; }
            let token = rand_hex(24);
            let mut db = cms.db.lock().unwrap();
            if let Some(stored) = db["entries"].as_array_mut().unwrap()
                .iter_mut().find(|e| e["id"] == eid)
            {
                stored["previewTokenHash"] = json!(sha256_hex(&token));
                stored["previewExpiresAt"] = json!(now() + 3600);
            }
            ok(json!({"token": token, "expiresIn": 3600,
                      "previewUrl": format!("/delivery/v1/{pt_slug}/{}?preview={token}",
                                            existing["slug"].as_str().unwrap_or(""))}))
        }
        _ => fail(404, "not_found", "操作不存在"),
    }
}

async fn singleton_api(
    cms: &Cms, method: &str, site: &str, slug: &str, body: &Json, auth: &Auth,
) -> Resp {
    let pt = {
        let db = cms.db.lock().unwrap();
        post_type(&db, site, slug).cloned()
    };
    let Some(pt) = pt else {
        return fail(404, "not_found", "单例类型不存在");
    };
    match method {
        "GET" => {
            if let Err(r) = auth.require("entry:read") { return r; }
            let db = cms.db.lock().unwrap();
            match arr(&db, "entries").iter()
                .find(|e| e["siteSlug"] == site && e["postType"] == slug)
            {
                Some(e) => ok(entry_view(e, Some(&pt))),
                None => ok(json!({"postType": slug, "status": "draft", "draftData": {},
                                  "publishedData": null, "version": 0})),
            }
        }
        "PATCH" => {
            if let Err(r) = auth.require("entry:edit_all") { return r; }
            let mut db = cms.db.lock().unwrap();
            let data = if body["data"].is_object() { body["data"].clone() } else { body.clone() };
            let issues = validate_entry(&db, &pt, &data, false, None);
            if !issues.is_empty() {
                return fail_issues(issues);
            }
            let publish = body["publish"].as_bool().unwrap_or(true);
            let existing = arr(&db, "entries").into_iter()
                .find(|e| e["siteSlug"] == site && e["postType"] == slug);
            let out = match existing {
                Some(e) => {
                    let eid = e["id"].clone();
                    let stored = db["entries"].as_array_mut().unwrap()
                        .iter_mut().find(|x| x["id"] == eid).unwrap();
                    stored["draftData"] = data;
                    if publish {
                        stored["publishedData"] = stored["draftData"].clone();
                        stored["status"] = json!("published");
                        stored["publishedAt"] = json!(now());
                    }
                    stored["version"] = json!(stored["version"].as_i64().unwrap_or(1) + 1);
                    stored["updatedAt"] = json!(now());
                    push_version(stored, &auth.actor, "更新单例");
                    entry_view(stored, Some(&pt))
                }
                None => {
                    let id = next_id(&mut db);
                    let entry = json!({
                        "id": id, "siteSlug": site, "postType": slug, "slug": slug,
                        "locale": "zh-CN",
                        "status": if publish { "published" } else { "draft" },
                        "draftData": data.clone(),
                        "publishedData": if publish { data } else { Json::Null },
                        "version": 1, "authorId": null, "createdAt": now(),
                        "updatedAt": now(), "publishedAt": json!(now()),
                        "scheduledAt": null, "unpublishAt": null, "trashedAt": null,
                        "versions": []});
                    db["entries"].as_array_mut().unwrap().push(entry.clone());
                    entry_view(&entry, Some(&pt))
                }
            };
            audit(&mut db, &auth.actor, "singleton.update", slug, "");
            ok(out)
        }
        _ => fail(404, "not_found", "路由不存在"),
    }
}

fn media_api(
    cms: &Cms, method: &str, site: &str, parts: &[String],
    query: &HashMap<String, String>, body: &Json, auth: &Auth,
) -> Resp {
    let mut db = cms.db.lock().unwrap();
    match (method, parts) {
        ("GET", []) => {
            if let Err(r) = auth.require("media:read") { return r; }
            let kind = query.get("kind").cloned();
            let q = query.get("q").cloned().unwrap_or_default().to_lowercase();
            let items: Vec<Json> = arr(&db, "media").into_iter()
                .filter(|m| m["siteSlug"] == site)
                .filter(|m| kind.is_none() || m["kind"].as_str() == kind.as_deref())
                .filter(|m| q.is_empty()
                    || m["filename"].as_str().unwrap_or("").to_lowercase().contains(&q)
                    || m["alt"].as_str().unwrap_or("").to_lowercase().contains(&q))
                .collect();
            ok(json!({"items": items, "total": items.len()}))
        }
        ("POST", [] | [_]) => {
            if let Err(r) = auth.require("media:upload") { return r; }
            // URL sideload：只登记元数据（抓取后置，防 SSRF）
            let filename = body["filename"].as_str().unwrap_or("upload.bin").to_string();
            let mime = body["mimeType"].as_str().unwrap_or("application/octet-stream").to_string();
            let kind = if mime.starts_with("image/") { "image" }
                else if mime.starts_with("audio/") { "audio" }
                else if mime.starts_with("video/") { "video" } else { "file" };
            let data_url = body["dataUrl"].as_str().unwrap_or("");
            let byte_size = body["byteSize"].as_i64()
                .unwrap_or((data_url.len() * 3 / 4) as i64);
            if byte_size > 20 * 1024 * 1024 {
                return fail(413, "too_large", "媒体超过 20MB 上限");
            }
            let sha = sha256_hex(if data_url.is_empty() { &filename } else { data_url });
            if let Some(existing) = arr(&db, "media").iter()
                .find(|m| m["siteSlug"] == site && m["sha256"] == sha).cloned()
            {
                let mut out = existing;
                out["deduplicated"] = json!(true);
                return ok(out);
            }
            // 媒体存储：配了 S3 走对象存储，否则落盘 /media-files/
            let (stored_url, stored_data_url) = {
                let s3_url = match crate::infra::s3_config() {
                    Some(cfg) => {
                        let comma = data_url.find(',');
                        match comma.filter(|c| data_url[..*c].contains(";base64")) {
                            Some(c) => {
                                let bytes = base64_decode(&data_url[c + 1..])
                                    .unwrap_or_default();
                                let safe: String = filename.chars().map(|ch| {
                                    if ch.is_ascii_alphanumeric() || ".-_".contains(ch) {
                                        ch
                                    } else { '-' }
                                }).collect();
                                let key = format!("{}/{}-{safe}", cfg.prefix,
                                    &sha[..16.min(sha.len())]);
                                // media_api 是同步函数：在独立线程跑 async 上传
                                let mime_owned = mime.to_string();
                                let joined = std::thread::spawn(move || {
                                    let rt = tokio::runtime::Builder::new_current_thread()
                                        .enable_all().build().unwrap();
                                    rt.block_on(crate::infra::s3_put(
                                        &cfg, &key, bytes, &mime_owned))
                                }).join();
                                match joined.unwrap_or_else(|_| Err("S3 线程异常".into())) {
                                    Ok(u) => Some(u),
                                    Err(e) => {
                                        eprintln!("[cms] S3 上传失败，回退本地：{e}");
                                        None
                                    }
                                }
                            }
                            None => None,
                        }
                    }
                    None => None,
                };
                match s3_url {
                    Some(u) => (u, ""),
                    None => store_media_file(data_url, &filename, &sha)
                        .map(|u| (u, ""))
                        .unwrap_or_else(|| (
                            body["url"].as_str().unwrap_or("").to_string(), data_url)),
                }
            };
            let id = next_id(&mut db);
            let item = json!({
                "id": id, "siteSlug": site, "filename": filename, "mimeType": mime,
                "kind": kind, "byteSize": byte_size,
                "width": body["width"], "height": body["height"],
                "url": stored_url,
                "dataUrl": stored_data_url,
                "alt": body["alt"].as_str().unwrap_or(""),
                "caption": body["caption"].as_str().unwrap_or(""),
                "title": body["title"].as_str().unwrap_or(""),
                "credit": body["credit"].as_str().unwrap_or(""),
                "focalPoint": {"x": 0.5, "y": 0.5}, "sha256": sha,
                "createdAt": now(), "createdBy": auth.actor});
            db["media"].as_array_mut().unwrap().push(item.clone());
            audit(&mut db, &auth.actor, "media.create", &id.to_string(), &filename);
            fire_webhooks(&mut db, site, "media.created", &item);
            created(item)
        }
        ("GET", [id]) => {
            if let Err(r) = auth.require("media:read") { return r; }
            match arr(&db, "media").iter().find(|m| m["id"].to_string() == *id) {
                Some(m) => ok(m.clone()),
                None => fail(404, "not_found", "媒体不存在"),
            }
        }
        ("PATCH", [id]) => {
            if let Err(r) = auth.require("media:upload") { return r; }
            let Some(stored) = db["media"].as_array_mut().unwrap()
                .iter_mut().find(|m| m["id"].to_string() == *id)
            else { return fail(404, "not_found", "媒体不存在") };
            for k in ["alt", "caption", "title", "credit", "focalPoint", "filename"] {
                if !body[k].is_null() {
                    stored[k] = body[k].clone();
                }
            }
            let out = stored.clone();
            audit(&mut db, &auth.actor, "media.update", id, "");
            ok(out)
        }
        ("DELETE", [id]) => {
            if let Err(r) = auth.require("media:delete") { return r; }
            let referenced = arr(&db, "entries").iter().any(|e| {
                e["status"] != "trashed"
                    && e["draftData"].to_string().contains(&format!("\"{id}\""))
            });
            if referenced && query.get("force").map(|s| s.as_str()) != Some("true") {
                return fail(409, "media_in_use", "媒体被内容引用，需 force 删除");
            }
            db["media"] = json!(arr(&db, "media").into_iter()
                .filter(|m| m["id"].to_string() != *id).collect::<Vec<_>>());
            audit(&mut db, &auth.actor, "media.delete", id, "");
            fire_webhooks(&mut db, site, "media.deleted", &json!({"id": id}));
            ok(json!({"ok": true}))
        }
        ("POST", [id, p]) if p == "complete" => {
            if let Err(r) = auth.require("media:upload") { return r; }
            match arr(&db, "media").iter().find(|m| m["id"].to_string() == *id) {
                Some(m) => ok(m.clone()),
                None => fail(404, "not_found", "媒体不存在"),
            }
        }
        _ => fail(404, "not_found", "路由不存在"),
    }
}


async fn ai_api(cms: &Cms, method: &str, parts: &[String], body: &Json, auth: &Auth) -> Resp {
    if parts.first().map(|s| s.as_str()) == Some("plugins") {
        return ai_plugin_api(cms, method, &parts[1..], body, auth).await;
    }
    match (method, parts) {
        ("GET", [p]) if p == "presets" => ok(json!({"items": crate::ai::provider_presets()})),
        ("GET", [p]) if p == "providers" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            crate::ai::ensure_ai(&mut db);
            let items: Vec<Json> = db["aiSettings"]["providers"].as_array().cloned()
                .unwrap_or_default().iter().map(crate::ai::mask_provider).collect();
            ok(json!({"items": items,
                      "defaultProviderId": db["aiSettings"]["defaultProviderId"],
                      "presets": crate::ai::provider_presets()}))
        }
        ("POST", [p]) if p == "providers" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            crate::ai::ensure_ai(&mut db);
            let id = body["id"].as_str().filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("provider-{}", rand_hex(3)));
            if db["aiSettings"]["providers"].as_array().unwrap()
                .iter().any(|x| x["id"] == id)
            {
                return fail(409, "conflict", "服务商 id 已存在");
            }
            let provider = json!({
                "id": id,
                "name": body["name"].as_str().unwrap_or("自定义"),
                "type": body["type"].as_str().unwrap_or("openai-compatible"),
                "baseUrl": body["baseUrl"].as_str().unwrap_or(""),
                "model": body["model"].as_str().unwrap_or(""),
                "apiKey": body["apiKey"].as_str().unwrap_or(""),
                "apiKeyEnv": body["apiKeyEnv"].as_str().unwrap_or(""),
                "temperature": body["temperature"].as_f64().unwrap_or(0.7),
                "maxTokens": body["maxTokens"].as_i64().unwrap_or(4096),
                "enabled": body["enabled"].as_bool().unwrap_or(true),
            });
            db["aiSettings"]["providers"].as_array_mut().unwrap().push(provider.clone());
            if db["aiSettings"]["defaultProviderId"].is_null() {
                db["aiSettings"]["defaultProviderId"] = json!(id);
            }
            audit(&mut db, &auth.actor, "ai.provider.create", &id, "");
            created(crate::ai::mask_provider(&provider))
        }
        ("PATCH", [p, id]) if p == "providers" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            crate::ai::ensure_ai(&mut db);
            let Some(stored) = db["aiSettings"]["providers"].as_array_mut().unwrap()
                .iter_mut().find(|x| x["id"] == *id)
            else { return fail(404, "not_found", "服务商不存在") };
            for k in ["name", "type", "baseUrl", "model", "apiKeyEnv", "temperature", "maxTokens", "enabled"] {
                if !body[k].is_null() {
                    stored[k] = body[k].clone();
                }
            }
            // apiKey 只在非空时更新（掩码回填不覆盖）
            if let Some(k) = body["apiKey"].as_str().filter(|s| !s.is_empty() && !s.contains('…')) {
                stored["apiKey"] = json!(k);
            }
            let out = crate::ai::mask_provider(stored);
            if body["isDefault"].as_bool().unwrap_or(false) {
                db["aiSettings"]["defaultProviderId"] = json!(id);
            }
            audit(&mut db, &auth.actor, "ai.provider.update", id, "");
            ok(out)
        }
        ("DELETE", [p, id]) if p == "providers" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            crate::ai::ensure_ai(&mut db);
            db["aiSettings"]["providers"] = json!(
                db["aiSettings"]["providers"].as_array().cloned().unwrap_or_default()
                    .into_iter().filter(|x| x["id"] != *id).collect::<Vec<_>>());
            if db["aiSettings"]["defaultProviderId"].as_str() == Some(id.as_str()) {
                db["aiSettings"]["defaultProviderId"] = Json::Null;
            }
            audit(&mut db, &auth.actor, "ai.provider.delete", id, "");
            ok(json!({"ok": true}))
        }
        ("POST", [p, id, t]) if p == "providers" && t == "test" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let provider = {
                let db = cms.db.lock().unwrap();
                crate::ai::active_provider(&db, Some(id))
            };
            let Some(provider) = provider else {
                return fail(404, "not_found", "服务商不存在或未启用");
            };
            let messages = json!([{"role": "user", "content": "回复 OK 两个字母即可"}]);
            match crate::ai::chat(&provider, &messages).await {
                Ok(r) => ok(json!({"ok": true, "provider": r.provider_name,
                                    "model": r.model, "reply": r.text.chars().take(100).collect::<String>(),
                                    "usage": {"promptTokens": r.prompt_tokens,
                                              "completionTokens": r.completion_tokens}})),
                Err(e) => fail(502, "provider_error", &e),
            }
        }
        ("POST", [p]) if p == "chat" => {
            if let Err(r) = auth.require("ai:generate") { return r; }
            let provider = {
                let db = cms.db.lock().unwrap();
                crate::ai::active_provider(&db, body["providerId"].as_str())
            };
            let Some(provider) = provider else {
                return fail(400, "no_provider", "未配置 AI 服务商（后台 AI 页添加，或设 AI_BASE_URL/AI_MODEL）");
            };
            let messages = if body["messages"].is_array() {
                body["messages"].clone()
            } else {
                json!([
                    {"role": "system", "content": body["system"].as_str().unwrap_or("你是 CMS 内容助手。")},
                    {"role": "user", "content": body["prompt"].as_str().unwrap_or("")}])
            };
            match crate::ai::chat(&provider, &messages).await {
                Ok(r) => {
                    {
                        let mut db = cms.db.lock().unwrap();
                        crate::ai::record_usage(&mut db, &r, "ai.chat");
                    }
                    ok(json!({"text": r.text, "provider": r.provider_name, "model": r.model,
                              "usage": {"promptTokens": r.prompt_tokens,
                                        "completionTokens": r.completion_tokens}}))
                }
                Err(e) => fail(502, "provider_error", &e),
            }
        }
        ("GET", [p]) if p == "usage" => {
            if let Err(r) = auth.require("site:manage") { return r; }
            let db = cms.db.lock().unwrap();
            let usage = db["aiSettings"]["usage"].as_array().cloned().unwrap_or_default();
            let total_prompt: i64 = usage.iter().map(|u| u["promptTokens"].as_i64().unwrap_or(0)).sum();
            let total_completion: i64 = usage.iter().map(|u| u["completionTokens"].as_i64().unwrap_or(0)).sum();
            ok(json!({"items": usage.iter().rev().take(50).cloned().collect::<Vec<_>>(),
                      "totalPromptTokens": total_prompt,
                      "totalCompletionTokens": total_completion,
                      "calls": usage.len()}))
        }
        _ => fail(404, "not_found", "路由不存在"),
    }
}

/* ---- AI 插件生成 ---- */

fn plugin_summary(p: &Json) -> Json {
    json!({
        "id": p["id"], "name": p["manifest"]["name"],
        "description": p["manifest"]["description"],
        "version": p["manifest"]["version"],
        "status": p["status"], "source": p["source"], "trust": p["trust"], "publisher": p["publisher"],
        "permissions": p["manifest"]["permissions"],
        "permissionDetails": p["manifest"]["permissions"].as_array().cloned()
            .unwrap_or_default().iter()
            .map(|c| json!({"cap": c, "description": crate::genplugin::cap_description(c.as_str().unwrap_or(""))}))
            .collect::<Vec<_>>(),
        "tools": p["manifest"]["contributes"]["tools"],
        "hooks": p["manifest"]["contributes"]["hooks"],
        "pages": p["manifest"]["contributes"]["pages"].as_array().cloned()
            .unwrap_or_default().iter()
            .map(|pg| json!({"id": pg["id"], "title": pg["title"]}))
            .collect::<Vec<_>>(),
        "issues": p["issues"], "trial": p["trial"],
        "prompt": p["prompt"], "createdAt": p["createdAt"], "updatedAt": p["updatedAt"],
    })
}

async fn generate_package(
    cms: &Cms,
    history: &[Json],
    provider_id: Option<&str>,
) -> (Json, String, String) {
    // 返回 (manifest, code, source)
    let provider = {
        let db = cms.db.lock().unwrap();
        crate::ai::active_provider(&db, provider_id)
    };
    let prompt = history.last()
        .and_then(|m| m["content"].as_str()).unwrap_or("").to_string();
    if let Some(provider) = provider {
        let tool_names: Vec<String> = crate::cms::tool_infos(&cms.kernel)
            .keys().cloned().collect();
        let mut messages = vec![json!({"role": "system",
            "content": crate::genplugin::llm_system_prompt(&tool_names)})];
        messages.extend(history.iter().cloned());
        for attempt in 0..2 {
            match crate::ai::chat(&provider, &json!(messages)).await {
                Ok(result) => {
                    {
                        let mut db = cms.db.lock().unwrap();
                        crate::ai::record_usage(&mut db, &result, "ai.plugin.generate");
                    }
                    let cleaned = result.text.trim()
                        .trim_start_matches("```json").trim_start_matches("```")
                        .trim_end_matches("```").trim().to_string();
                    if let Ok(pkg) = serde_json::from_str::<Json>(&cleaned) {
                        let manifest = pkg["manifest"].clone();
                        let code = pkg["code"].as_str().unwrap_or("").to_string();
                        let issues = crate::genplugin::validate_package(
                            &manifest, &code, &crate::cms::tool_infos(&cms.kernel));
                        if issues.is_empty() {
                            return (manifest, code, "llm".to_string());
                        }
                        if attempt == 0 {
                            messages.push(json!({"role": "assistant", "content": result.text}));
                            messages.push(json!({"role": "user", "content":
                                format!("校验未通过，请修复后重新只输出 JSON：{}", issues.join("；"))}));
                            continue;
                        }
                        eprintln!("[cms] LLM 插件生成校验失败，回退模拟: {issues:?}");
                    }
                }
                Err(e) => {
                    eprintln!("[cms] LLM 插件生成失败，回退模拟: {e}");
                    break;
                }
            }
        }
    }
    let (manifest, code) = crate::genplugin::mock_generate(&prompt);
    (manifest, code, "mock".to_string())
}

async fn ai_plugin_api(
    cms: &Cms, method: &str, parts: &[String], body: &Json, auth: &Auth,
) -> Resp {
    match (method, parts) {
        ("GET", []) => {
            let db = cms.db.lock().unwrap();
            let items: Vec<Json> = db["generatedPlugins"].as_array().cloned()
                .unwrap_or_default().iter().map(plugin_summary).collect();
            ok(json!({"items": items}))
        }
        ("POST", [g]) if g == "generate" => {
            if let Err(r) = auth.require("ai:generate") { return r; }
            let prompt = body["prompt"].as_str().unwrap_or("").trim().to_string();
            if prompt.is_empty() {
                return fail(400, "validation", "prompt 不能为空");
            }
            let history = vec![json!({"role": "user", "content": prompt})];
            let (manifest, code, source) =
                generate_package(cms, &history, body["providerId"].as_str()).await;
            let issues = crate::genplugin::validate_package(
                &manifest, &code, &crate::cms::tool_infos(&cms.kernel));
            let trial = if issues.is_empty() {
                match serde_json::from_value::<cms_kernel::Manifest>(manifest.clone()) {
                    Ok(m) => cms.trial_plugin(&m, &code).await,
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            } else {
                json!({"ok": false, "error": "静态检查未通过，未试运行"})
            };
            let id = manifest["id"].as_str().unwrap_or("ai.plugin").to_string();
            let record = json!({
                "id": id, "manifest": manifest, "code": code,
                "status": "draft", "source": source, "prompt": prompt,
                "history": history, "issues": issues, "trial": trial,
                "createdAt": now(), "updatedAt": now(),
            });
            {
                let mut db = cms.db.lock().unwrap();
                if db["generatedPlugins"].is_null() {
                    db["generatedPlugins"] = json!([]);
                }
                let list = db["generatedPlugins"].as_array_mut().unwrap();
                if let Some(existing) = list.iter_mut().find(|p| p["id"] == id) {
                    if existing["status"] == "installed" {
                        return fail(409, "conflict",
                            "同 id 插件已安装，请用「迭代」修改或先删除");
                    }
                    *existing = record.clone();
                } else {
                    list.push(record.clone());
                }
                audit(&mut db, &auth.actor, "ai.plugin.generate", &id, &source);
            }
            cms.save();
            created(json!({"plugin": plugin_summary(&record), "code": record["code"],
                           "manifest": record["manifest"]}))
        }
        ("GET", [id]) => {
            let db = cms.db.lock().unwrap();
            match db["generatedPlugins"].as_array().cloned().unwrap_or_default()
                .iter().find(|p| p["id"] == *id)
            {
                Some(p) => ok(json!({"plugin": plugin_summary(p), "code": p["code"],
                                     "manifest": p["manifest"], "history": p["history"]})),
                None => fail(404, "not_found", "生成插件不存在"),
            }
        }
        ("POST", [id, r]) if r == "refine" => {
            if let Err(r) = auth.require("ai:generate") { return r; }
            let instruction = body["prompt"].as_str().unwrap_or("").trim().to_string();
            if instruction.is_empty() {
                return fail(400, "validation", "prompt 不能为空");
            }
            let mut history = {
                let db = cms.db.lock().unwrap();
                match db["generatedPlugins"].as_array().cloned().unwrap_or_default()
                    .iter().find(|p| p["id"] == *id)
                {
                    Some(p) => p["history"].as_array().cloned().unwrap_or_default(),
                    None => return fail(404, "not_found", "生成插件不存在"),
                }
            };
            history.push(json!({"role": "user", "content":
                format!("在上一个插件基础上修改（保持 id 不变：{id}）：{instruction}")}));
            let (mut manifest, code, source) =
                generate_package(cms, &history, body["providerId"].as_str()).await;
            manifest["id"] = json!(id);
            let issues = crate::genplugin::validate_package(
                &manifest, &code, &crate::cms::tool_infos(&cms.kernel));
            let trial = if issues.is_empty() {
                match serde_json::from_value::<cms_kernel::Manifest>(manifest.clone()) {
                    Ok(m) => cms.trial_plugin(&m, &code).await,
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            } else {
                json!({"ok": false, "error": "静态检查未通过，未试运行"})
            };
            let was_installed = {
                let mut db = cms.db.lock().unwrap();
                let list = db["generatedPlugins"].as_array_mut().unwrap();
                let Some(rec) = list.iter_mut().find(|p| p["id"] == *id) else {
                    return fail(404, "not_found", "生成插件不存在");
                };
                let was = rec["status"] == "installed";
                rec["manifest"] = manifest.clone();
                rec["code"] = json!(code);
                rec["source"] = json!(source);
                rec["history"] = json!(history);
                rec["issues"] = json!(issues);
                rec["trial"] = trial;
                rec["status"] = json!("draft");
                rec["updatedAt"] = json!(now());
                audit(&mut db, &auth.actor, "ai.plugin.refine", id, &source);
                was
            };
            if was_installed {
                cms.kernel.remove_plugin(id);
            }
            cms.save();
            let db = cms.db.lock().unwrap();
            let rec = db["generatedPlugins"].as_array().unwrap()
                .iter().find(|p| p["id"] == *id).unwrap().clone();
            ok(json!({"plugin": plugin_summary(&rec), "code": rec["code"],
                      "manifest": rec["manifest"]}))
        }
        ("POST", [id, r]) if r == "install" => {
            if let Err(r) = auth.require("plugin:manage") { return r; }
            let record = {
                let db = cms.db.lock().unwrap();
                db["generatedPlugins"].as_array().cloned().unwrap_or_default()
                    .into_iter().find(|p| p["id"] == *id)
            };
            let Some(record) = record else {
                return fail(404, "not_found", "生成插件不存在");
            };
            if !record["issues"].as_array().map(|a| a.is_empty()).unwrap_or(false) {
                return fail(422, "validation", "静态检查未通过，不能安装");
            }
            if record["trial"]["ok"].as_bool() != Some(true) {
                return fail(422, "trial_failed", "沙箱试运行未通过，不能安装");
            }
            // 权限审批：approvedCaps 必须覆盖 manifest 申请的全部能力
            let approved: Vec<String> = body["approvedCaps"].as_array().cloned()
                .unwrap_or_default().iter()
                .filter_map(|c| c.as_str().map(|s| s.to_string())).collect();
            let required: Vec<String> = record["manifest"]["permissions"]
                .as_array().cloned().unwrap_or_default().iter()
                .filter_map(|c| c.as_str().map(|s| s.to_string())).collect();
            let missing: Vec<&String> = required.iter()
                .filter(|c| !approved.contains(c)).collect();
            if !missing.is_empty() {
                return fail(403, "approval_required",
                    &format!("未批准能力: {}", missing.iter().map(|s| s.as_str())
                        .collect::<Vec<_>>().join(", ")));
            }
            let manifest: cms_kernel::Manifest =
                match serde_json::from_value(record["manifest"].clone()) {
                    Ok(m) => m,
                    Err(e) => return fail(422, "validation", &e.to_string()),
                };
            cms.kernel.remove_plugin(id);
            cms.register_sandbox_plugin(
                manifest, record["code"].as_str().unwrap_or("").to_string(), "ai-generated");
            {
                let mut db = cms.db.lock().unwrap();
                if let Some(rec) = db["generatedPlugins"].as_array_mut().unwrap()
                    .iter_mut().find(|p| p["id"] == *id)
                {
                    rec["status"] = json!("installed");
                    rec["approvedCaps"] = json!(approved);
                    rec["updatedAt"] = json!(now());
                }
                audit(&mut db, &auth.actor, "ai.plugin.install", id,
                      &required.join(","));
            }
            cms.save();
            ok(json!({"ok": true, "id": id,
                      "fiberState": format!("{:?}", cms.kernel.fiber_state(id))}))
        }
        ("POST", [id, r]) if r == "disable" => {
            if let Err(r) = auth.require("plugin:manage") { return r; }
            cms.kernel.disable_plugin(id);
            {
                let mut db = cms.db.lock().unwrap();
                if let Some(rec) = db["generatedPlugins"].as_array_mut().unwrap()
                    .iter_mut().find(|p| p["id"] == *id)
                {
                    rec["status"] = json!("disabled");
                    rec["updatedAt"] = json!(now());
                }
                audit(&mut db, &auth.actor, "ai.plugin.disable", id, "");
            }
            cms.save();
            ok(json!({"ok": true}))
        }
        ("DELETE", [id]) => {
            if let Err(r) = auth.require("plugin:manage") { return r; }
            // 卸载钩子：删除前调用（清理插件自有数据），失败不阻断删除
            {
                let record = {
                    let db = cms.db.lock().unwrap();
                    db["generatedPlugins"].as_array().cloned().unwrap_or_default()
                        .into_iter().find(|p| p["id"] == *id)
                };
                if let Some(record) = record {
                    let hook = record["manifest"]["lifecycle"]["uninstall"]
                        .as_str().unwrap_or("").to_string();
                    if !hook.is_empty() {
                        let perms: Vec<String> = record["manifest"]["permissions"]
                            .as_array().cloned().unwrap_or_default().iter()
                            .filter_map(|c| c.as_str().map(|x| x.to_string()))
                            .collect();
                        let actor = cms_kernel::Actor {
                            label: format!("lifecycle:{id}:uninstall"),
                            role: "system".into(),
                            user_caps: perms.clone(),
                            plugin_caps: Some(perms),
                        };
                        let _ = cms.kernel.call_tool(&hook, json!({}), &actor).await;
                    }
                }
            }
            cms.kernel.remove_plugin(id);
            {
                let mut db = cms.db.lock().unwrap();
                if db["generatedPlugins"].is_array() {
                    db["generatedPlugins"] = json!(
                        db["generatedPlugins"].as_array().cloned().unwrap_or_default()
                            .into_iter().filter(|p| p["id"] != *id).collect::<Vec<_>>());
                }
                audit(&mut db, &auth.actor, "ai.plugin.delete", id, "");
            }
            cms.save();
            ok(json!({"ok": true}))
        }
        ("GET", [id, r]) if r == "export-signed" => {
            if let Err(r) = auth.require("plugin:manage") { return r; }
            let mut db = cms.db.lock().unwrap();
            let found = db["generatedPlugins"].as_array().cloned().unwrap_or_default()
                .into_iter().find(|p| p["id"] == *id);
            match found {
                Some(p) => {
                    let code = p["code"].as_str().unwrap_or("").to_string();
                    let (public_key, signature) =
                        sign_package(&mut db, &p["manifest"], &code);
                    ok(json!({"package": {
                        "manifest": p["manifest"], "code": code,
                        "publisher": "本实例", "publisherPublicKey": public_key,
                        "signature": signature},
                        "note": "把 package 发给其他实例，在插件市场粘贴安装；对方把你的公钥加入信任名单后显示为已验证"}))
                }
                None => fail(404, "not_found", "生成插件不存在"),
            }
        }
        ("GET", [id, r]) if r == "export" => {
            let db = cms.db.lock().unwrap();
            match db["generatedPlugins"].as_array().cloned().unwrap_or_default()
                .iter().find(|p| p["id"] == *id)
            {
                Some(p) => ok(json!({
                    "plugin.json": p["manifest"],
                    "index.js": p["code"],
                    "note": "把 plugin.json 与 index.js 放到 plugins/<name>/ 即可作为目录插件加载",
                })),
                None => fail(404, "not_found", "生成插件不存在"),
            }
        }
        _ => fail(404, "not_found", "路由不存在"),
    }
}

#[cfg(test)]
mod signing_tests {
    use super::*;
    #[test]
    fn sign_verify_roundtrip() {
        let mut db = json!({"settings": {}});
        let manifest = json!({"id": "acme.x", "name": "测试", "permissions": ["content:read"],
                              "contributes": {"menus": [{"id": "m", "order": 50}]}});
        let code = "export default {}";
        let (pk, sig) = sign_package(&mut db, &manifest, code);
        assert!(verify_package(&pk, &sig, &manifest, code));
        // 字段顺序不同也应通过（规范化）
        let reordered: Json = serde_json::from_str(
            r#"{"contributes":{"menus":[{"order":50,"id":"m"}]},"permissions":["content:read"],"name":"测试","id":"acme.x"}"#).unwrap();
        assert!(verify_package(&pk, &sig, &reordered, code));
        assert!(!verify_package(&pk, &sig, &manifest, "tampered"));
    }
}
