//! 前端主题系统：主题 = 模板包（沙箱模板语言 minijinja，无任意代码），
//! SSR 渲染、多语言路由、SEO/hreflang/JSON-LD、页面缓存、询盘表单。
//! 主题目录 themes/{id}/（theme.json + templates/ + assets/），
//! 激活主题与设置存 db.settings（activeTheme / themeSettings）。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{json, Value as Json};

pub fn themes_dir() -> PathBuf {
    if let Ok(d) = std::env::var("CMS_THEMES_DIR") {
        return PathBuf::from(d);
    }
    crate::cms::workspace_root().join("themes")
}

pub fn list_themes() -> Vec<Json> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(themes_dir()) {
        for e in rd.flatten() {
            let meta = e.path().join("theme.json");
            if let Ok(s) = std::fs::read_to_string(&meta) {
                if let Ok(v) = serde_json::from_str::<Json>(&s) {
                    out.push(v);
                }
            }
        }
    }
    out
}

pub fn active_theme(db: &Json) -> (String, Json, Json) {
    let id = db["settings"]["activeTheme"].as_str().unwrap_or("trade-basic").to_string();
    let meta = list_themes().into_iter().find(|t| t["id"] == id.as_str())
        .unwrap_or_else(|| json!({"id": id, "templates": {}, "settingsDefaults": {}}));
    let mut settings = meta["settingsDefaults"].clone();
    // 设置按主题隔离；旧版扁平 themeSettings 视为 trade-basic 的设置（兼容迁移）
    let saved = db["settings"]["themeSettingsByTheme"][&id].as_object().cloned()
        .or_else(|| if id == "trade-basic" {
            db["settings"]["themeSettings"].as_object().cloned()
        } else { None });
    if let Some(saved) = saved {
        for (k, v) in saved {
            settings[k] = v.clone();
        }
    }
    (id, meta, settings)
}

fn site(db: &Json) -> Json {
    db["sites"].as_array().and_then(|a| a.iter().find(|s| s["deletedAt"].is_null()).cloned())
        .unwrap_or_else(|| json!({"slug":"default","name":"Site","baseUrl":"http://localhost:8000",
            "defaultLocale":"zh-CN","locales":["zh-CN","en"]}))
}

fn published(db: &Json, site_slug: &str, ty: &str, locale: &str, default_locale: &str) -> Vec<Json> {
    let all: Vec<Json> = db["entries"].as_array().cloned().unwrap_or_default().into_iter()
        .filter(|e| e["siteSlug"] == site_slug && e["postType"] == ty && e["status"] == "published")
        .collect();
    let exact: Vec<Json> = all.iter().filter(|e| e["locale"] == locale).cloned().collect();
    if !exact.is_empty() || locale == default_locale {
        return exact;
    }
    // 缺失译文回退默认语言
    all.into_iter().filter(|e| e["locale"] == default_locale).collect()
}

/// 渲染插件区块占位：<!--cms-block:{key} {json}-->
pub fn render_blocks(db: &Json, html: &str) -> String {
    let blocks = db["settings"]["pluginBlocks"].as_array().cloned().unwrap_or_default();
    if blocks.is_empty() || !html.contains("cms-block:") {
        return html.to_string();
    }
    let mut out = String::new();
    let mut rest = html;
    while let Some(start) = rest.find("<!--cms-block:") {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 14..];
        let Some(end) = tail.find("-->") else {
            out.push_str(&rest[start..]);
            return out;
        };
        let spec = tail[..end].trim();
        let (key, attrs_json) = match spec.split_once(' ') {
            Some((k, a)) => (k, a),
            None => (spec, "{}"),
        };
        let attrs: Json = serde_json::from_str(attrs_json).unwrap_or(json!({}));
        if let Some(block) = blocks.iter().find(|b| b["key"] == key) {
            let template = block["template"].as_str().unwrap_or("");
            let mut env = minijinja::Environment::new();
            env.set_auto_escape_callback(|_| minijinja::AutoEscape::Html);
            match env.template_from_str(template)
                .and_then(|t| t.render(minijinja::Value::from_serialize(&attrs)))
            {
                Ok(rendered) => out.push_str(&rendered),
                Err(_) => out.push_str("<!-- 区块渲染失败 -->"),
            }
        }
        rest = &tail[end + 3..];
    }
    out.push_str(rest);
    out
}

/// 前台可见的集合类型：postTypes 中 kind=collection 且非询盘（询盘是内部数据，不公开）
fn public_collection(db: &Json, slug: &str) -> Option<Json> {
    if slug == "inquiry" { return None; }
    db["postTypes"].as_array()?.iter()
        .find(|t| t["slug"] == slug && t["kind"] == "collection" && t["deletedAt"].is_null()
            && t["urlTemplate"].as_str().map(|u| !u.is_empty()).unwrap_or(false))
        .cloned()
}

fn type_label(db: &Json, slug: &str) -> String {
    match slug {
        "product" => return "Products".into(),
        "article" => return "Articles".into(),
        _ => {}
    }
    public_collection(db, slug)
        .and_then(|t| t["pluralName"].as_str().map(|s| s.to_string()))
        .unwrap_or_else(|| slug.to_string())
}

fn entry_view(db: &Json, e: &Json, locale_prefix: &str) -> Json {
    let d = if e["publishedData"].is_object() { &e["publishedData"] } else { &e["draftData"] };
    let body = d["body"].as_str().unwrap_or("");
    let excerpt = d["excerpt"].as_str().filter(|s| !s.is_empty())
        .or_else(|| d["summary"].as_str().filter(|s| !s.is_empty()))
        .map(|s| s.to_string())
        .unwrap_or_else(|| strip_tags(body).chars().take(140).collect());
    json!({
        "id": e["id"], "slug": e["slug"], "type": e["postType"],
        "typeLabel": type_label(db, e["postType"].as_str().unwrap_or("")),
        "title": d["title"].as_str().unwrap_or("Untitled"),
        "excerpt": excerpt,
        "bodyHtml": render_blocks(db, &if body.contains('<') { body.to_string() } else { format!("<p>{}</p>", escape_html(body)) }),
        "image": d["image"].as_str().or_else(|| d["cover"].as_str()).unwrap_or(""),
        "sku": d["sku"].as_str().unwrap_or(""),
        "stock": d["stock"],
        "url": format!("{locale_prefix}/{}/{}", e["postType"].as_str().unwrap_or(""), e["slug"].as_str().unwrap_or("")),
        "locale": e["locale"], "publishedAt": e["publishedAt"],
        "data": d,
    })
}

pub fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

static PAGE_CACHE: Mutex<Option<HashMap<String, (String, String)>>> = Mutex::new(None);

fn fingerprint(db: &Json) -> String {
    let mut parts = String::new();
    if let Some(entries) = db["entries"].as_array() {
        for e in entries {
            parts.push_str(&format!("{}:{}:{};", e["id"], e["status"].as_str().unwrap_or(""),
                e["version"].as_i64().unwrap_or(0)));
        }
    }
    parts.push_str(&db["settings"].to_string());
    crate::full::sha256_hex(&parts)
}

/// 渲染前端页面。path 为去掉前导 / 的路径（"" = 首页）。
/// 返回 (status, html)。
pub fn render_frontend(db: &Json, path: &str) -> (u16, String) {
    let fp = fingerprint(db);
    // Redis 页面缓存（可选）：key 带内容指纹，内容变化自动失效
    let redis_key = format!("cms:page:{fp}:{path}");
    if let Some(html) = crate::infra::redis_get(&redis_key) {
        return (200, html);
    }
    {
        let cache = PAGE_CACHE.lock().unwrap();
        if let Some(map) = cache.as_ref() {
            if let Some((cached_fp, html)) = map.get(path) {
                if cached_fp == &fp {
                    return (200, html.clone());
                }
            }
        }
    }
    let (status, html) = render_uncached(db, path);
    if status == 200 {
        crate::infra::redis_setex(&redis_key, 3600, &html);
        let mut cache = PAGE_CACHE.lock().unwrap();
        cache.get_or_insert_with(HashMap::new).insert(path.to_string(), (fp, html.clone()));
    }
    (status, html)
}

fn render_uncached(db: &Json, path: &str) -> (u16, String) {
    let site = site(db);
    let site_slug = site["slug"].as_str().unwrap_or("default");
    let default_locale = site["defaultLocale"].as_str().unwrap_or("zh-CN").to_string();
    let locales: Vec<String> = site["locales"].as_array().cloned().unwrap_or_default()
        .iter().filter_map(|l| l.as_str().map(|s| s.to_string())).collect();
    let base_url = site["baseUrl"].as_str().unwrap_or("http://localhost:8000").trim_end_matches('/').to_string();

    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    // 多语言前缀：/en/...（默认语言无前缀）
    let (locale, rest) = if !segments.is_empty()
        && locales.iter().any(|l| l == segments[0]) && segments[0] != default_locale {
        (segments[0].to_string(), &segments[1..])
    } else {
        (default_locale.clone(), &segments[..])
    };
    let prefix = if locale == default_locale { String::new() } else { format!("/{locale}") };
    let home_url = if prefix.is_empty() { "/".to_string() } else { format!("{prefix}/") };

    let (theme_id, _meta, settings) = active_theme(db);
    let brand = settings["brand"].as_str().unwrap_or("Site").to_string();

    let locale_links: Vec<Json> = locales.iter().map(|l| {
        let url = if l == &default_locale { "/".to_string() } else { format!("/{l}/") };
        json!({"locale": l, "label": l.to_uppercase(), "url": url, "active": l == &locale})
    }).collect();

    let hreflang: Vec<Json> = locales.iter().map(|l| {
        let p = if l == &default_locale { String::new() } else { format!("/{l}") };
        let suffix = if rest.is_empty() { "/".to_string() } else { format!("/{}", rest.join("/")) };
        json!({"locale": l, "url": format!("{base_url}{p}{suffix}")})
    }).collect();

    // 首页区块构建器：settings.homeSections [{block, attrs}] -> 渲染 HTML
    let home_sections_html = {
        let sections = settings["homeSections"].as_array().cloned().unwrap_or_default();
        let placeholders: Vec<String> = sections.iter().map(|sec| {
            format!("<!--cms-block:{} {}-->",
                sec["block"].as_str().unwrap_or(""),
                sec["attrs"].to_string())
        }).collect();
        render_blocks(db, &placeholders.join("\n"))
    };
    // 公开集合 slug 列表：主题导航据此显隐链接，没导入数据时不指向 404
    let public_types: Vec<String> = db["postTypes"].as_array().cloned().unwrap_or_default()
        .iter().filter_map(|t| t["slug"].as_str().map(|s| s.to_string()))
        .filter(|slug| public_collection(db, slug).is_some()).collect();
    let mut ctx = json!({
        "site": site, "settings": settings, "locale": locale,
        "publicTypes": public_types,
        "homeSectionsHtml": home_sections_html,
        "locales": locale_links, "localePrefix": prefix, "homeUrl": home_url,
        "year": 2026,
    });

    let (template, status, title, description, og_type, json_ld) = match rest {
        [] => {
            let products: Vec<Json> = published(db, site_slug, "product", &locale, &default_locale)
                .iter().map(|e| entry_view(db, e, &prefix)).collect();
            let articles: Vec<Json> = published(db, site_slug, "article", &locale, &default_locale)
                .iter().take(6).map(|e| entry_view(db, e, &prefix)).collect();
            ctx["products"] = json!(products);
            ctx["articles"] = json!(articles);
            // 通用集合：主题可按 collections.<slug> 渲染任意内容类型（项目案例/型号/指南…）
            let mut collections = serde_json::Map::new();
            if let Some(types) = db["postTypes"].as_array() {
                for t in types {
                    let slug = t["slug"].as_str().unwrap_or("");
                    if public_collection(db, slug).is_some() {
                        let views: Vec<Json> = published(db, site_slug, slug, &locale, &default_locale)
                            .iter().take(12).map(|e| entry_view(db, e, &prefix)).collect();
                        collections.insert(slug.to_string(), json!(views));
                    }
                }
            }
            // 常用集合键恒存在（空数组），主题模板不必判 undefined
            for key in ["project", "model", "guide", "product", "article"] {
                collections.entry(key.to_string()).or_insert_with(|| json!([]));
            }
            ctx["collections"] = Json::Object(collections);
            ("home.html", 200,
             format!("{brand} — {}", settings["tagline"].as_str().unwrap_or("")),
             settings["heroSubtitle"].as_str().unwrap_or("").to_string(),
             "website",
             json!({"@context":"https://schema.org","@type":"Organization",
                    "name":brand,"url":base_url,
                    "email":settings["contactEmail"]}))
        }
        [ty] if public_collection(db, ty).is_some() => {
            let entries: Vec<Json> = published(db, site_slug, ty, &locale, &default_locale)
                .iter().map(|e| entry_view(db, e, &prefix)).collect();
            let heading = type_label(db, ty);
            ctx["entries"] = json!(entries);
            ctx["heading"] = json!(heading);
            ("list.html", 200, format!("{heading} — {brand}"),
             format!("{heading} from {brand}"), "website",
             json!({"@context":"https://schema.org","@type":"CollectionPage","name":heading}))
        }
        [ty, slug] if public_collection(db, ty).is_some() => {
            let found = published(db, site_slug, ty, &locale, &default_locale)
                .into_iter().find(|e| e["slug"] == *slug);
            match found {
                Some(e) => {
                    let view = entry_view(db, &e, &prefix);
                    let related: Vec<Json> = published(db, site_slug, ty, &locale, &default_locale)
                        .iter().filter(|r| r["slug"] != *slug).take(3)
                        .map(|r| entry_view(db, r, &prefix)).collect();
                    ctx["entry"] = view.clone();
                    ctx["related"] = json!(related);
                    let is_product = *ty == "product";
                    // 每条目 SEO 覆盖（publishedData.seo）：title/description/ogImage/faq
                    let seo = &view["data"]["seo"];
                    let seo_title = seo["title"].as_str().filter(|t| !t.is_empty())
                        .map(|t| t.to_string())
                        .unwrap_or_else(|| format!("{} — {brand}", view["title"].as_str().unwrap_or("")));
                    let seo_desc = seo["description"].as_str().filter(|t| !t.is_empty())
                        .map(|t| t.to_string())
                        .unwrap_or_else(|| view["excerpt"].as_str().unwrap_or("").to_string());
                    ctx["ogImage"] = seo["ogImage"].clone();
                    let mut graphs = vec![if is_product {
                        json!({"@context":"https://schema.org","@type":"Product",
                               "name":view["title"],"sku":view["sku"],
                               "description":seo_desc,
                               "brand":{"@type":"Brand","name":brand}})
                    } else {
                        json!({"@context":"https://schema.org","@type":"Article",
                               "headline":view["title"],"description":seo_desc})
                    }];
                    // GEO：FAQ 结构化数据（AI 引擎最爱引用的形态）
                    if let Some(faq) = seo["faq"].as_array().filter(|f| !f.is_empty()) {
                        graphs.push(json!({"@context":"https://schema.org","@type":"FAQPage",
                            "mainEntity": faq.iter().map(|f| json!({
                                "@type":"Question","name":f["q"],
                                "acceptedAnswer":{"@type":"Answer","text":f["a"]}}))
                                .collect::<Vec<_>>()}));
                        ctx["faq"] = json!(faq);
                    }
                    ("detail.html", 200, seo_title, seo_desc,
                     if is_product { "product" } else { "article" },
                     json!(graphs))
                }
                None => ("404.html", 404, format!("Not found — {brand}"), String::new(),
                         "website", json!({})),
            }
        }
        _ => ("404.html", 404, format!("Not found — {brand}"), String::new(),
              "website", json!({})),
    };

    let canonical = format!("{base_url}{prefix}{}",
        if rest.is_empty() { "/".to_string() } else { format!("/{}", rest.join("/")) });
    ctx["seo"] = json!({
        "title": title, "description": description, "canonical": canonical,
        "hreflang": hreflang, "ogType": og_type, "ogImage": ctx["ogImage"],
        "jsonLd": json_ld.to_string(),
    });

    (status, render_template(&theme_id, template, &ctx))
}

fn render_template(theme_id: &str, template: &str, ctx: &Json) -> String {
    let dir = themes_dir().join(theme_id).join("templates");
    let mut env = minijinja::Environment::new();
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::Html);
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            if let Some(name) = e.file_name().to_str() {
                if name.ends_with(".html") {
                    if let Ok(src) = std::fs::read_to_string(e.path()) {
                        let _ = env.add_template_owned(name.to_string(), src);
                    }
                }
            }
        }
    }
    match env.get_template(template) {
        Ok(t) => t.render(ctx).unwrap_or_else(|e| format!("<h1>Template error</h1><pre>{e}</pre>")),
        Err(e) => format!("<h1>Theme template missing: {template}</h1><pre>{e}</pre>"),
    }
}

pub fn theme_asset(db: &Json, name: &str) -> Option<(String, Vec<u8>)> {
    if name.contains("..") || name.contains('/') {
        return None;
    }
    let (theme_id, _, _) = active_theme(db);
    let file = themes_dir().join(&theme_id).join("assets").join(name);
    let bytes = std::fs::read(file).ok()?;
    let ct = match name.rsplit('.').next().unwrap_or("") {
        "css" => "text/css", "js" => "text/javascript",
        "png" => "image/png", "svg" => "image/svg+xml",
        "jpg" | "jpeg" => "image/jpeg", "webp" => "image/webp",
        _ => "application/octet-stream",
    };
    Some((ct.to_string(), bytes))
}

/// Markdown twin：/{type}/{slug}.md —— 给 AI 引擎的干净文本版（GEO）
pub fn render_markdown(db: &Json, path: &str) -> Option<String> {
    let site = site(db);
    let site_slug = site["slug"].as_str().unwrap_or("default");
    let default_locale = site["defaultLocale"].as_str().unwrap_or("zh-CN").to_string();
    let locales: Vec<String> = site["locales"].as_array().cloned().unwrap_or_default()
        .iter().filter_map(|l| l.as_str().map(|s| s.to_string())).collect();
    let base_url = site["baseUrl"].as_str().unwrap_or("http://localhost:8000")
        .trim_end_matches('/').to_string();
    let clean = path.trim_end_matches(".md");
    let segments: Vec<&str> = clean.split('/').filter(|s| !s.is_empty()).collect();
    let (locale, rest) = if !segments.is_empty()
        && locales.iter().any(|l| l == segments[0]) && segments[0] != default_locale {
        (segments[0].to_string(), &segments[1..])
    } else {
        (default_locale.clone(), &segments[..])
    };
    let [ty, slug] = rest else { return None };
    let e = published(db, site_slug, ty, &locale, &default_locale)
        .into_iter().find(|e| e["slug"] == *slug)?;
    let view = entry_view(db, &e, "");
    let seo = &view["data"]["seo"];
    let mut md = format!("# {}\n\n", view["title"].as_str().unwrap_or(""));
    if let Some(d) = seo["description"].as_str().filter(|d| !d.is_empty()) {
        md.push_str(&format!("> {d}\n\n"));
    } else if let Some(x) = view["excerpt"].as_str().filter(|x| !x.is_empty()) {
        md.push_str(&format!("> {x}\n\n"));
    }
    md.push_str(&strip_tags(view["data"]["body"].as_str().unwrap_or("")));
    md.push_str("\n");
    if let Some(faq) = seo["faq"].as_array().filter(|f| !f.is_empty()) {
        md.push_str("\n## FAQ\n");
        for f in faq {
            md.push_str(&format!("\n### {}\n\n{}\n",
                f["q"].as_str().unwrap_or(""), f["a"].as_str().unwrap_or("")));
        }
    }
    md.push_str(&format!("\n---\nSource: {base_url}/{ty}/{slug}\n"));
    Some(md)
}
