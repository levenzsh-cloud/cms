"use strict";
/* 插件沙箱 supervisor：进程隔离、超时 kill、熔断、能力回调网关。
   应对 Lumen 无中断点/无真 GC 的同一策略：进程可回收，状态外置。 */
const {fork} = require("child_process");
const path = require("path");

class SandboxPlugin {
  constructor(manifest, code, gateway, opts = {}) {
    this.manifest = manifest;
    this.code = code;
    this.gateway = gateway;           // async (plugin, method, params, actor) => value
    this.timeoutMs = opts.timeoutMs || 2000;
    this.child = null;
    this.seq = 0;
    this.waiters = new Map();
    this.invokeActors = new Map();
    this.failures = 0;
    this.calls = 0;
  }
  async _ensureChild() {
    if (this.child && !this.child.killed) return;
    const child = fork(path.join(__dirname, "plugin-host.js"), [], {
      env: {}, execArgv: [], silent: true,
    });
    this.child = child;
    child.on("message", async (msg) => {
      if (msg.kind === "cap") {
        const actor = this.invokeActors.get(msg.invokeId) || {role: "viewer"};
        try {
          const value = await this.gateway(this.manifest, msg.method, msg.params, actor);
          child.send({kind: "cap-result", id: msg.id, ok: true, value});
        } catch (e) {
          child.send({kind: "cap-result", id: msg.id, ok: false, error: String(e && e.message || e)});
        }
      } else if (msg.kind === "result") {
        const w = this.waiters.get(msg.id);
        if (w) { this.waiters.delete(msg.id); this.invokeActors.delete(msg.id);
          msg.ok ? w.resolve(msg.value) : w.reject(new Error(msg.error)); }
      }
    });
    child.on("exit", () => {
      for (const [id, w] of this.waiters) { w.reject(new Error("插件进程退出")); this.waiters.delete(id); }
      if (this.child === child) this.child = null;
    });
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("插件启动超时")), 3000);
      const onMsg = (msg) => {
        if (msg.kind === "ready") { clearTimeout(timer); child.off("message", onMsg); resolve(); }
        if (msg.kind === "init-error") { clearTimeout(timer); child.off("message", onMsg); reject(new Error(msg.error)); }
      };
      child.on("message", onMsg);
      child.send({kind: "init", pluginId: this.manifest.id, code: this.code});
    });
  }
  async invoke(type, name, payload, actor) {
    if (this.failures >= 5) throw new Error("插件已熔断（连续失败 " + this.failures + " 次）");
    await this._ensureChild();
    this.calls++;
    if (this.calls > 200) { this.kill(); this.calls = 0; await this._ensureChild(); } // 定期回收
    const id = ++this.seq;
    this.invokeActors.set(id, actor || {role: "viewer"});
    try {
      const value = await new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
          this.waiters.delete(id); this.invokeActors.delete(id);
          this.kill();  // 无中断点时的唯一解：杀进程
          reject(new Error("插件调用超时 " + this.timeoutMs + "ms，已 kill 进程"));
        }, this.timeoutMs);
        this.waiters.set(id, {
          resolve: (v) => { clearTimeout(timer); resolve(v); },
          reject: (e) => { clearTimeout(timer); reject(e); },
        });
        this.child.send({kind: "invoke", id, type, name, payload});
      });
      this.failures = 0;
      return value;
    } catch (e) {
      this.failures++;
      throw e;
    }
  }
  kill() { if (this.child) { try { this.child.kill("SIGKILL"); } catch {} this.child = null; } }
}
module.exports = {SandboxPlugin};
