"use strict";
/* 沙箱插件进程入口（MVP-0 用 Node 子进程 + vm；MVP-1 换 Lumen host，IPC 协议不变）
   插件代码看不到 require / process / fs / net，只有 ctx 能力代理。 */
const vm = require("vm");

let plugin = null;
let capSeq = 0;
const capWaiters = new Map();

function send(msg) { if (process.send) process.send(msg); }

function makeCtx(invokeId) {
  const call = (method, params) => new Promise((resolve, reject) => {
    const id = ++capSeq;
    capWaiters.set(id, {resolve, reject});
    send({kind: "cap", id, invokeId, method, params: params || {}});
  });
  return {
    content: {
      list: (p) => call("content.list", p),
      get: (p) => call("content.get", p),
      create: (p) => call("content.create", p),
      update: (p) => call("content.update", p),
    },
    kv: {get: (key) => call("kv.get", {key}), set: (key, value) => call("kv.set", {key, value})},
    ai: {generate: (p) => call("ai.generate", p)},
    tools: {call: (name, params) => call("tools.call", {name, params})},
    log: (msg) => call("log", {msg: String(msg)}),
  };
}

process.on("message", async (msg) => {
  if (msg.kind === "init") {
    try {
      const moduleObj = {exports: {}};
      const sandbox = {
        module: moduleObj, exports: moduleObj.exports,
        console: {log: (...a) => send({kind: "log", msg: a.join(" ")}), error: (...a) => send({kind: "log", msg: a.join(" ")})},
        setTimeout, clearTimeout, setInterval, clearInterval,
        Promise, JSON, Math, Date, Object, Array, String, Number, Boolean, Error, Map, Set,
      };
      vm.createContext(sandbox);
      new vm.Script(msg.code, {filename: msg.pluginId + "/index.js"}).runInContext(sandbox, {timeout: 1000});
      plugin = moduleObj.exports;
      send({kind: "ready"});
    } catch (e) {
      send({kind: "init-error", error: String(e && e.message || e)});
    }
    return;
  }
  if (msg.kind === "cap-result") {
    const w = capWaiters.get(msg.id);
    if (w) { capWaiters.delete(msg.id); msg.ok ? w.resolve(msg.value) : w.reject(new Error(msg.error)); }
    return;
  }
  if (msg.kind === "invoke") {
    try {
      const table = msg.type === "hook" ? (plugin.hooks || {}) : (plugin.tools || {});
      const fn = table[msg.name];
      if (!fn) throw new Error("插件未实现 " + msg.type + " " + msg.name);
      const value = await fn(msg.payload, makeCtx(msg.id));
      send({kind: "result", id: msg.id, ok: true, value: value === undefined ? null : value});
    } catch (e) {
      send({kind: "result", id: msg.id, ok: false, error: String(e && e.message || e)});
    }
  }
});
