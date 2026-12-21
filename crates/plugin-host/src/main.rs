//! cms-plugin-host：Lumen 插件沙箱进程。
//!
//! 一个进程跑一个插件（Lumen 无中断点、无真 GC，进程隔离是唯一可靠边界）。
//! 插件 JS 运行在 Lumen 引擎里，看不到 fs/net/process/require，
//! 唯一出口是 ctx 能力代理 —— 经 stdin/stdout JSON 行协议回调宿主复检。
//!
//! 协议（与 MVP-0 参考实现一致）：
//!   宿主 -> {"kind":"init","pluginId":"..","code":".."}
//!   本进程 -> {"kind":"ready"} | {"kind":"init-error","error":".."}
//!   宿主 -> {"kind":"invoke","id":1,"type":"tool"|"hook","name":"..","payload":{}}
//!   本进程 -> {"kind":"cap","id":n,"invokeId":1,"method":"content.list","params":{}}
//!   宿主 -> {"kind":"cap-result","id":n,"ok":true,"value":..}
//!   本进程 -> {"kind":"result","id":1,"ok":true,"value":..}

use std::cell::RefCell;
use std::io::{BufRead, Write};

use lumen::embed::{Ctx, Value};
use lumen::{Completion, Engine};
use serde_json::{json, Value as Json};

thread_local! {
    static STDIN: RefCell<std::io::Lines<std::io::BufReader<std::io::Stdin>>> =
        RefCell::new(std::io::BufReader::new(std::io::stdin()).lines());
    static CAP_SEQ: RefCell<u64> = const { RefCell::new(0) };
    static INVOKE_ID: RefCell<u64> = const { RefCell::new(0) };
}

fn send(msg: &Json) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{msg}");
    let _ = out.flush();
}

fn read_line() -> Option<Json> {
    STDIN.with(|s| {
        s.borrow_mut()
            .next()
            .and_then(|r| r.ok())
            .and_then(|line| serde_json::from_str(&line).ok())
    })
}

/// JS 侧唯一原生函数：__host_cap(method, paramsJson) -> resultJson（同步阻塞 IPC）。
/// 能力调用在宿主侧逐项复检（插件能力 ∩ 用户权限）后才执行。
fn host_cap(ctx: &mut Ctx, _this: Value, args: &[Value]) -> Result<Value, Value> {
    let method = ctx
        .coerce_string(args.first().unwrap_or(&Value::Undefined))?
        .to_string();
    let params_json = ctx
        .coerce_string(args.get(1).unwrap_or(&Value::Undefined))?
        .to_string();
    let params: Json = serde_json::from_str(&params_json).unwrap_or(Json::Null);
    let id = CAP_SEQ.with(|s| {
        *s.borrow_mut() += 1;
        *s.borrow()
    });
    let invoke_id = INVOKE_ID.with(|s| *s.borrow());
    send(&json!({
        "kind": "cap", "id": id, "invokeId": invoke_id,
        "method": method, "params": params,
    }));
    // 等待宿主回包（单插件单调用串行，协议简单且可审计）
    loop {
        match read_line() {
            Some(msg) if msg["kind"] == "cap-result" && msg["id"].as_u64() == Some(id) => {
                let out = if msg["ok"].as_bool().unwrap_or(false) {
                    msg["value"].clone()
                } else {
                    json!({"__cms_error": msg["error"].as_str().unwrap_or("capability denied")})
                };
                return Ok(Value::str(&out.to_string()));
            }
            Some(_) => continue,
            None => {
                return Ok(Value::str(
                    &json!({"__cms_error": "host disconnected"}).to_string(),
                ))
            }
        }
    }
}

const SHIM: &str = r#"
globalThis.__cms_ctx = (() => {
  const call = (method, params) => {
    const out = JSON.parse(__host_cap(method, JSON.stringify(params || {})));
    if (out && out.__cms_error) throw new Error(out.__cms_error);
    return Promise.resolve(out);
  };
  return {
    content: {
      list: (p) => call("content.list", p),
      get: (p) => call("content.get", p),
      create: (p) => call("content.create", p),
      update: (p) => call("content.update", p),
    },
    kv: {
      get: (key) => call("kv.get", { key }),
      set: (key, value) => call("kv.set", { key, value }),
    },
    ai: { generate: (p) => call("ai.generate", p) },
    tools: { call: (name, params) => call("tools.call", { name, params }) },
    log: (msg) => call("log", { msg: String(msg) }),
  };
})();
globalThis.console = {
  log: (...a) => { try { __host_cap("log", JSON.stringify({ msg: a.join(" ") })); } catch (e) {} },
  error: (...a) => { try { __host_cap("log", JSON.stringify({ msg: a.join(" ") })); } catch (e) {} },
};
globalThis.__cms_run = async (type, name, payloadJson) => {
  const table = type === "hook" ? (globalThis.__cms_plugin.hooks || {})
                               : (globalThis.__cms_plugin.tools || {});
  const fn = table[name];
  if (!fn) throw new Error("插件未实现 " + type + " " + name);
  const value = await fn(JSON.parse(payloadJson), globalThis.__cms_ctx);
  return JSON.stringify(value === undefined ? null : value);
};
"#;

fn eval_ok(engine: &mut Engine, src: &str) -> Result<String, String> {
    match engine.eval(src, false) {
        Ok(Completion::Value(v)) => Ok(v),
        Ok(Completion::Throw { name, message }) => Err(format!("{name}: {message}")),
        Err(e) => Err(format!("parse error: {}", e.message)),
    }
}

fn main() {
    let mut engine = Engine::new();
    engine.define_global("__host_cap", 2, host_cap);
    if let Err(e) = eval_ok(&mut engine, SHIM) {
        send(&json!({"kind": "init-error", "error": format!("shim: {e}")}));
        return;
    }

    while let Some(msg) = read_line() {
        match msg["kind"].as_str() {
            Some("init") => {
                let code = msg["code"].as_str().unwrap_or("");
                let wrapped = format!(
                    "(function() {{ const module = {{ exports: {{}} }}; const exports = module.exports;\n{code}\n; globalThis.__cms_plugin = module.exports; }})();"
                );
                match eval_ok(&mut engine, &wrapped) {
                    Ok(_) => send(&json!({"kind": "ready"})),
                    Err(e) => send(&json!({"kind": "init-error", "error": e})),
                }
            }
            Some("invoke") => {
                let id = msg["id"].as_u64().unwrap_or(0);
                INVOKE_ID.with(|s| *s.borrow_mut() = id);
                let ty = msg["type"].as_str().unwrap_or("tool");
                let name = msg["name"].as_str().unwrap_or("");
                let payload = msg["payload"].to_string();
                let src = format!(
                    "globalThis.__cms_out = null; \
                     __cms_run({}, {}, {}).then(\
                       v => {{ globalThis.__cms_out = v; }}, \
                       e => {{ globalThis.__cms_out = JSON.stringify({{__error: String(e && e.message || e)}}); }});",
                    serde_json::to_string(ty).unwrap(),
                    serde_json::to_string(name).unwrap(),
                    serde_json::to_string(&payload).unwrap(),
                );
                let result = (|| -> Result<Json, String> {
                    eval_ok(&mut engine, &src)?;
                    // 能力调用是同步 IPC，Promise 在微任务内即结算
                    for _ in 0..1000 {
                        engine.run_microtasks();
                        let out = eval_ok(
                            &mut engine,
                            "globalThis.__cms_out === null ? '' : globalThis.__cms_out",
                        )?;
                        if !out.is_empty() {
                            let parsed: Json =
                                serde_json::from_str(&out).unwrap_or(Json::Null);
                            if let Some(err) = parsed["__error"].as_str() {
                                return Err(err.to_string());
                            }
                            return Ok(parsed);
                        }
                        if !engine.has_pending_jobs() {
                            break;
                        }
                    }
                    Err("插件未结算（可能在等待不存在的异步源）".to_string())
                })();
                match result {
                    Ok(value) => send(&json!({"kind": "result", "id": id, "ok": true, "value": value})),
                    Err(e) => send(&json!({"kind": "result", "id": id, "ok": false, "error": e})),
                }
            }
            _ => {}
        }
    }
}
