//! AI 服务商配置与调用：OpenAI 兼容协议（DeepSeek/通义/Moonshot/OpenAI/Ollama…）
//! + Anthropic Messages 适配。配置存 db.aiSettings，密钥只回掩码；
//! 也支持 apiKeyEnv 引用环境变量、以及 AI_BASE_URL/AI_API_KEY/AI_MODEL 环境兜底。

use serde_json::{json, Value as Json};

pub fn ensure_ai(db: &mut Json) {
    if db["aiSettings"].is_null() {
        db["aiSettings"] = json!({
            "providers": [],
            "defaultProviderId": null,
            "usage": [],
        });
    }
}

/// 内置服务商预设（后台一键填充）
pub fn provider_presets() -> Json {
    json!([
        {"id": "deepseek", "name": "DeepSeek", "type": "openai-compatible",
         "baseUrl": "https://api.deepseek.com/v1", "model": "deepseek-chat",
         "apiKeyEnv": "DEEPSEEK_API_KEY"},
        {"id": "openai", "name": "OpenAI", "type": "openai-compatible",
         "baseUrl": "https://api.openai.com/v1", "model": "gpt-4o-mini",
         "apiKeyEnv": "OPENAI_API_KEY"},
        {"id": "qwen", "name": "通义千问", "type": "openai-compatible",
         "baseUrl": "https://dashscope.aliyuncs.com/compatible-mode/v1", "model": "qwen-plus",
         "apiKeyEnv": "DASHSCOPE_API_KEY"},
        {"id": "moonshot", "name": "Moonshot Kimi", "type": "openai-compatible",
         "baseUrl": "https://api.moonshot.cn/v1", "model": "moonshot-v1-8k",
         "apiKeyEnv": "MOONSHOT_API_KEY"},
        {"id": "anthropic", "name": "Anthropic Claude", "type": "anthropic",
         "baseUrl": "https://api.anthropic.com", "model": "claude-sonnet-4-5",
         "apiKeyEnv": "ANTHROPIC_API_KEY"},
        {"id": "ollama", "name": "Ollama（本地）", "type": "openai-compatible",
         "baseUrl": "http://localhost:11434/v1", "model": "qwen2.5:7b",
         "apiKeyEnv": ""},
        {"id": "custom", "name": "自定义 OpenAI 兼容", "type": "openai-compatible",
         "baseUrl": "", "model": "", "apiKeyEnv": ""}
    ])
}

fn resolve_key(p: &Json) -> String {
    if let Some(env) = p["apiKeyEnv"].as_str().filter(|s| !s.is_empty()) {
        if let Ok(v) = std::env::var(env) {
            if !v.is_empty() {
                return v;
            }
        }
    }
    p["apiKey"].as_str().unwrap_or("").to_string()
}

/// 取当前可用服务商：指定 id > 默认 > 第一个启用 > 环境变量兜底
pub fn active_provider(db: &Json, provider_id: Option<&str>) -> Option<Json> {
    let providers = db["aiSettings"]["providers"].as_array().cloned().unwrap_or_default();
    let enabled: Vec<&Json> = providers
        .iter()
        .filter(|p| p["enabled"].as_bool().unwrap_or(true))
        .collect();
    let chosen = provider_id
        .and_then(|id| enabled.iter().find(|p| p["id"] == id).copied())
        .or_else(|| {
            let def = db["aiSettings"]["defaultProviderId"].as_str();
            def.and_then(|id| enabled.iter().find(|p| p["id"] == id).copied())
        })
        .or_else(|| enabled.first().copied());
    if let Some(p) = chosen {
        let mut p = p.clone();
        p["_resolvedKey"] = json!(resolve_key(&p));
        return Some(p);
    }
    // 环境变量兜底
    let base = std::env::var("AI_BASE_URL").unwrap_or_default();
    let model = std::env::var("AI_MODEL").unwrap_or_default();
    if !base.is_empty() && !model.is_empty() {
        return Some(json!({
            "id": "env", "name": "环境变量", "type": "openai-compatible",
            "baseUrl": base, "model": model,
            "_resolvedKey": std::env::var("AI_API_KEY").unwrap_or_default(),
        }));
    }
    None
}

/// 对外展示：密钥掩码
pub fn mask_provider(p: &Json) -> Json {
    let key = resolve_key(p);
    let masked = if key.len() > 8 {
        format!("{}…{}", &key[..4], &key[key.len() - 4..])
    } else if key.is_empty() {
        String::new()
    } else {
        "****".to_string()
    };
    json!({
        "id": p["id"], "name": p["name"], "type": p["type"],
        "baseUrl": p["baseUrl"], "model": p["model"],
        "apiKeyEnv": p["apiKeyEnv"], "apiKeyMasked": masked,
        "hasKey": !key.is_empty(),
        "temperature": p["temperature"], "maxTokens": p["maxTokens"],
        "enabled": p["enabled"].as_bool().unwrap_or(true),
    })
}

pub struct ChatResult {
    pub text: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub provider_name: String,
    pub model: String,
}

/// 调用服务商 chat。messages: [{role, content}]
pub async fn chat(provider: &Json, messages: &Json) -> Result<ChatResult, String> {
    let base = provider["baseUrl"].as_str().unwrap_or("").trim_end_matches('/');
    let model = provider["model"].as_str().unwrap_or("");
    let key = provider["_resolvedKey"].as_str().unwrap_or("");
    if base.is_empty() || model.is_empty() {
        return Err("服务商未配置 baseUrl/model".into());
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;
    let temperature = provider["temperature"].as_f64().unwrap_or(0.7);
    let max_tokens = provider["maxTokens"].as_i64().unwrap_or(4096);

    if provider["type"].as_str() == Some("anthropic") {
        // Anthropic Messages API：system 单独字段
        let system: Vec<String> = messages.as_array().cloned().unwrap_or_default()
            .iter()
            .filter(|m| m["role"] == "system")
            .filter_map(|m| m["content"].as_str().map(|s| s.to_string()))
            .collect();
        let msgs: Vec<Json> = messages.as_array().cloned().unwrap_or_default()
            .into_iter()
            .filter(|m| m["role"] != "system")
            .collect();
        let resp = client
            .post(format!("{base}/v1/messages"))
            .header("x-api-key", key)
            .header("anthropic-version", "2023-06-01")
            .json(&json!({
                "model": model, "max_tokens": max_tokens,
                "temperature": temperature,
                "system": system.join("\n"),
                "messages": msgs,
            }))
            .send()
            .await
            .map_err(|e| format!("请求失败: {e}"))?;
        let status = resp.status();
        let body: Json = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("服务商返回 {status}: {}", body["error"]["message"].as_str().unwrap_or(&body.to_string())));
        }
        let text = body["content"].as_array().cloned().unwrap_or_default()
            .iter()
            .filter_map(|c| c["text"].as_str())
            .collect::<Vec<_>>()
            .join("");
        return Ok(ChatResult {
            text,
            prompt_tokens: body["usage"]["input_tokens"].as_i64().unwrap_or(0),
            completion_tokens: body["usage"]["output_tokens"].as_i64().unwrap_or(0),
            provider_name: provider["name"].as_str().unwrap_or("").to_string(),
            model: model.to_string(),
        });
    }

    // OpenAI 兼容
    let mut req = client.post(format!("{base}/chat/completions")).json(&json!({
        "model": model,
        "messages": messages,
        "temperature": temperature,
        "max_tokens": max_tokens,
    }));
    if !key.is_empty() {
        req = req.bearer_auth(key);
    }
    let resp = req.send().await.map_err(|e| format!("请求失败: {e}"))?;
    let status = resp.status();
    let body: Json = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!(
            "服务商返回 {status}: {}",
            body["error"]["message"].as_str().unwrap_or(&body.to_string())
        ));
    }
    let text = body["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .to_string();
    if text.is_empty() {
        return Err(format!("服务商返回空内容: {}", body.to_string().chars().take(300).collect::<String>()));
    }
    Ok(ChatResult {
        text,
        prompt_tokens: body["usage"]["prompt_tokens"].as_i64().unwrap_or(0),
        completion_tokens: body["usage"]["completion_tokens"].as_i64().unwrap_or(0),
        provider_name: provider["name"].as_str().unwrap_or("").to_string(),
        model: body["model"].as_str().unwrap_or(model).to_string(),
    })
}

/// 记录用量到 db（调用方持有锁时调用）
pub fn record_usage(db: &mut Json, r: &ChatResult, purpose: &str) {
    ensure_ai(db);
    if db["aiSettings"]["usage"].is_null() {
        db["aiSettings"]["usage"] = json!([]);
    }
    db["aiSettings"]["usage"].as_array_mut().unwrap().push(json!({
        "at": crate::full::now(),
        "provider": r.provider_name,
        "model": r.model,
        "purpose": purpose,
        "promptTokens": r.prompt_tokens,
        "completionTokens": r.completion_tokens,
    }));
    // 只保留最近 200 条
    let usage = db["aiSettings"]["usage"].as_array_mut().unwrap();
    if usage.len() > 200 {
        let drop = usage.len() - 200;
        usage.drain(0..drop);
    }
}

/// 调用服务商 embeddings（OpenAI 兼容 /embeddings）
pub async fn embed(provider: &Json, texts: &[String], model: &str)
    -> Result<Vec<Vec<f64>>, String>
{
    let base = provider["baseUrl"].as_str().unwrap_or("").trim_end_matches('/');
    let key = provider["_resolvedKey"].as_str().unwrap_or("");
    let client = reqwest::Client::new();
    let resp = client.post(format!("{base}/embeddings"))
        .bearer_auth(key)
        .json(&json!({"model": model, "input": texts}))
        .send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    let body: Json = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("embeddings HTTP {status}: {body}"));
    }
    let mut out: Vec<(usize, Vec<f64>)> = body["data"].as_array().cloned()
        .unwrap_or_default().iter().map(|d| {
            (d["index"].as_u64().unwrap_or(0) as usize,
             d["embedding"].as_array().cloned().unwrap_or_default().iter()
                 .filter_map(|v| v.as_f64()).collect())
        }).collect();
    out.sort_by_key(|(i, _)| *i);
    Ok(out.into_iter().map(|(_, v)| v).collect())
}
