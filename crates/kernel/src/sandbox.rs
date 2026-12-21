//! 插件沙箱 supervisor：spawn cms-plugin-host（Lumen）子进程，
//! IPC JSON 行协议，超时 kill、熔断、定期回收。应对 Lumen 无中断点/无真 GC。

use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value as Json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::Mutex;

use crate::{BoxFut, Manifest};

pub type Gateway = Arc<
    dyn Fn(Manifest, String, Json, String) -> BoxFut<Result<Json, String>> + Send + Sync,
>;

struct Proc {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

pub struct SandboxPlugin {
    pub manifest: Manifest,
    code: String,
    host_bin: String,
    gateway: Gateway,
    timeout: Duration,
    proc_: Mutex<Option<Proc>>,
    seq: Mutex<u64>,
    failures: Mutex<u32>,
    calls: Mutex<u32>,
}

impl SandboxPlugin {
    pub fn new(
        manifest: Manifest,
        code: String,
        host_bin: String,
        gateway: Gateway,
    ) -> Arc<Self> {
        Arc::new(Self {
            manifest,
            code,
            host_bin,
            gateway,
            timeout: Duration::from_millis(2000),
            proc_: Mutex::new(None),
            seq: Mutex::new(0),
            failures: Mutex::new(0),
            calls: Mutex::new(0),
        })
    }

    async fn ensure_proc(&self, guard: &mut Option<Proc>) -> Result<(), String> {
        if guard.is_some() {
            return Ok(());
        }
        let mut child = Command::new(&self.host_bin)
            .env_clear()
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("启动插件宿主失败 {}: {e}", self.host_bin))?;
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut proc_ = Proc {
            child,
            stdin,
            stdout,
        };
        write_line(
            &mut proc_.stdin,
            &json!({"kind": "init", "pluginId": self.manifest.id, "code": self.code}),
        )
        .await?;
        let resp = read_line(&mut proc_.stdout).await?;
        if resp["kind"] != "ready" {
            return Err(format!(
                "插件初始化失败: {}",
                resp["error"].as_str().unwrap_or("unknown")
            ));
        }
        *guard = Some(proc_);
        Ok(())
    }

    pub async fn invoke(
        &self,
        ty: &str,
        name: &str,
        payload: Json,
        role: &str,
    ) -> Result<Json, String> {
        if *self.failures.lock().await >= 5 {
            return Err("插件已熔断（连续失败 5 次）".to_string());
        }
        let result = tokio::time::timeout(
            self.timeout,
            self.invoke_inner(ty, name, payload, role),
        )
        .await;
        match result {
            Ok(Ok(v)) => {
                *self.failures.lock().await = 0;
                Ok(v)
            }
            Ok(Err(e)) => {
                *self.failures.lock().await += 1;
                Err(e)
            }
            Err(_) => {
                // 无中断点时的唯一解：杀进程，下次调用自动重启
                self.kill().await;
                *self.failures.lock().await += 1;
                Err(format!(
                    "插件调用超时 {}ms，已 kill 进程",
                    self.timeout.as_millis()
                ))
            }
        }
    }

    async fn invoke_inner(
        &self,
        ty: &str,
        name: &str,
        payload: Json,
        role: &str,
    ) -> Result<Json, String> {
        let mut guard = self.proc_.lock().await;
        {
            let mut calls = self.calls.lock().await;
            *calls += 1;
            if *calls > 200 {
                *calls = 0;
                if let Some(mut p) = guard.take() {
                    let _ = p.child.kill().await; // 定期回收（无真 GC）
                }
            }
        }
        self.ensure_proc(&mut guard).await?;
        let proc_ = guard.as_mut().unwrap();
        let id = {
            let mut seq = self.seq.lock().await;
            *seq += 1;
            *seq
        };
        write_line(
            &mut proc_.stdin,
            &json!({"kind": "invoke", "id": id, "type": ty, "name": name, "payload": payload}),
        )
        .await?;
        loop {
            let msg = read_line(&mut proc_.stdout).await?;
            match msg["kind"].as_str() {
                Some("cap") => {
                    let method = msg["method"].as_str().unwrap_or("").to_string();
                    let params = msg["params"].clone();
                    let cap_id = msg["id"].clone();
                    let outcome = (self.gateway)(
                        self.manifest.clone(),
                        method,
                        params,
                        role.to_string(),
                    )
                    .await;
                    let resp = match outcome {
                        Ok(value) => json!({"kind": "cap-result", "id": cap_id, "ok": true, "value": value}),
                        Err(e) => json!({"kind": "cap-result", "id": cap_id, "ok": false, "error": e}),
                    };
                    write_line(&mut proc_.stdin, &resp).await?;
                }
                Some("result") => {
                    if msg["ok"].as_bool().unwrap_or(false) {
                        return Ok(msg["value"].clone());
                    }
                    return Err(msg["error"]
                        .as_str()
                        .unwrap_or("plugin error")
                        .to_string());
                }
                _ => continue,
            }
        }
    }

    pub async fn kill(&self) {
        if let Some(mut p) = self.proc_.lock().await.take() {
            let _ = p.child.kill().await;
        }
    }
    pub fn kill_blocking(&self) {
        if let Ok(mut guard) = self.proc_.try_lock() {
            if let Some(mut p) = guard.take() {
                let _ = p.child.start_kill();
            }
        }
    }
}

async fn write_line(stdin: &mut ChildStdin, msg: &Json) -> Result<(), String> {
    stdin
        .write_all(format!("{msg}\n").as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    stdin.flush().await.map_err(|e| e.to_string())
}

async fn read_line(stdout: &mut BufReader<ChildStdout>) -> Result<Json, String> {
    let mut line = String::new();
    let n = stdout
        .read_line(&mut line)
        .await
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err("插件进程退出".to_string());
    }
    serde_json::from_str(&line).map_err(|e| format!("插件协议错误: {e}"))
}
