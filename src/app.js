"use strict";
/* 应用组装：信任微内核 + 第一方 bundle（同契约）+ 沙箱插件 + MCP。
一切功能都是插件；内核只管装配与信任（架构 §14）。 */
const fs = require("fs");
const path = require("path");
const {Kernel, ROLE_CAPS} = require("./kernel");
const {Store} = require("./store");
const {SandboxPlugin} = require("./sandbox");
const SchemaUI = require("./schema-ui");

const MCP_TOKENS = {
"demo-read": ROLE_CAPS.viewer,
"demo-write": ROLE_CAPS.editor,
"demo-admin": ROLE_CAPS.admin,
};

async function createApp(opts = {}) {
const kernel = new Kernel();
const store = new Store(opts.storeFile);
const db = store.db;
const sandboxes = new Map();

/* ---------- 第一方 bundle：内容引擎 ---------- */
await kernel.registerPlugin(
{id: "core.content", version: "0.1.0", provides: ["ctx.content"], requires: [],
permissions: ["content:read", "content:write", "content:publish"]},
(ctx) => {
ctx.defineEvent("entry.beforeSave", "waterfall");
ctx.defineEvent("entry.beforePublish", "waterfall");
ctx.defineEvent("entry.afterPublish", "emit");
ctx.defineEvent("entry.afterSave", "parallel");
ctx.provide("ctx.content", {store});
const list = (type) => db.entries.filter(e =>!type || e.type === type);
ctx.registerTool("content.list", {risk: "read", cap: "content:read", description: "列出条目",
handler: async (p) => ({items: list(p.type)})});
ctx.registerTool("content.get", {risk: "read", cap: "content:read", description: "读取条目",
handler: async (p) => db.entries.find(e => e.id === p.id) || null});
ctx.registerTool("content.create", {risk: "write", cap: "content:write", description: "创建条目（草稿）",
handler: async (p, actor) => {
let entry = {id: db.nextId++, type: p.type || "article", title: p.title || "未命名",
status: "draft", seoScore: null, body: p.body || "", rev: 1};
entry = await ctx.dispatch("entry.beforeSave", entry);
db.entries.push(entry); store.save();
ctx.dispatch("entry.afterSave", entry);
return entry;
}});
ctx.registerTool("content.update", {risk: "write", cap: "content:write", description: "更新条目",
handler: async (p) => {
const e = db.entries.find(x => x.id === p.id);
if (!e) throw new Error("条目不存在 " + p.id);
Object.assign(e, p.patch || {}); e.rev++; store.save();
return e;
}});
ctx.registerTool("content.publish", {risk: "publish", cap: "content:publish", description: "发布条目",
handler: async (p, actor) => {
const e = db.entries.find(x => x.id === p.id);
if (!e) throw new Error("条目不存在 " + p.id);
const checked = await ctx.dispatch("entry.beforePublish", {...e, _role: actor.role});
Object.assign(e, checked); delete e._role;
e.status = "published"; e.rev++; store.save();
ctx.dispatch("entry.afterPublish", e);
return e;
}});
ctx.registerTool("product.list", {risk: "read", cap: "content:read", description: "产品列表",
handler: async () => ({items: db.entries.filter(e => e.type === "product")
.map(e => ({name: e.title, sku: e.sku, stock: e.stock, status: e.status === "published"? "已上架": "草稿"}))})});
ctx.registerTool("product.summary", {risk: "read", cap: "content:read", description: "产品汇总",
handler: async () => { const ps = db.entries.filter(e => e.type === "product");
return {total: ps.length, lowStock: ps.filter(p => p.stock < 20).length,
published: ps.filter(p => p.status === "published").length};}});
ctx.registerTool("settings.save", {risk: "write", cap: "settings:write", description: "保存设置",
handler: async (p) => { Object.assign(db.settings, p); store.save(); return {ok: true};}});
}, {trust: "native"});

/* ---------- 第一方 bundle：AI（provider seam，MVP-0 为模拟实现） ---------- */
await kernel.registerPlugin(
{id: "core.ai", version: "0.1.0", provides: ["ctx.ai"], requires: ["ctx.content", "ctx.tools"],
permissions: ["ai:generate"]},
(ctx) => {
ctx.provide("ctx.ai", {provider: "mock"});
ctx.registerTool("ai.generate", {risk: "write", cap: "ai:generate", description: "AI 文本生成（模拟 provider）",
handler: async (p) => ({text: "已处理：" + String(p.prompt || p.task || "").slice(0, 80)})});
ctx.registerTool("ai.generate_page", {risk: "write", cap: "ai:generate", description: "聊天生成 Schema 页面",
handler: async (p) => {
const schema = SchemaUI.generateSchema(p.prompt || "");
const v = SchemaUI.validateSchema(schema, {tools: Object.fromEntries(kernel.tools)});
if (!v.ok) throw new Error("生成页面未通过校验: " + JSON.stringify(v.issues));
db.generatedPages.push({schema, at: new Date().toISOString()}); store.save();
return {schema, validation: {ok: true, nodes: v.nodes}};
}});
}, {trust: "native"});

/* ---------- 第一方 bundle：工具注册表 seam 本身 ---------- */
await kernel.registerPlugin(
{id: "core.tools", version: "0.1.0", provides: ["ctx.tools"], requires: [], permissions: []},
(ctx) => { ctx.provide("ctx.tools", {registry: kernel.tools});}, {trust: "native"});
// core.ai 依赖 ctx.tools，注册顺序故意错开以验证 pending→active 自动装配

/* ---------- 能力网关：沙箱插件 ctx.* 的唯一出口 ---------- */
async function gateway(manifest, method, params, actorCtx) {
const role = actorCtx.role || "viewer";
const actor = {label: "plugin:" + manifest.id, role,
pluginCaps: manifest.permissions || [], userCaps: ROLE_CAPS[role] || []};
if (method === "kv.get") return (db.kv[manifest.id] || {})[params.key]?? null;
if (method === "kv.set") {
db.kv[manifest.id] = db.kv[manifest.id] || {};
db.kv[manifest.id][params.key] = params.value; store.save(); return {ok: true};
}
if (method === "log") { kernel.audit("plugin:" + manifest.id, "log", params.msg); return {ok: true};}
if (method === "tools.call") return kernel.callTool(params.name, params.params, actor);
return kernel.callTool(method, params, actor);
}

/* ---------- 加载沙箱插件（plugins 目录下各 plugin.json） ---------- */
const pluginsDir = opts.pluginsDir || path.join(__dirname, "..", "plugins");
const pluginDirs = fs.existsSync(pluginsDir)
? fs.readdirSync(pluginsDir).filter(d => fs.existsSync(path.join(pluginsDir, d, "plugin.json")))
: [];
for (const dir of pluginDirs) {
const manifest = JSON.parse(fs.readFileSync(path.join(pluginsDir, dir, "plugin.json"), "utf8"));
const code = fs.readFileSync(path.join(pluginsDir, dir, manifest.entry || "index.js"), "utf8");
const sandbox = new SandboxPlugin(manifest, code, gateway, {timeoutMs: opts.pluginTimeoutMs});
sandboxes.set(manifest.id, sandbox);
await kernel.registerPlugin(manifest, (ctx) => {
const c = manifest.contributes || {};
for (const t of c.tools || []) {
ctx.registerTool(t.name, {risk: t.risk, cap: t.cap, description: t.description || "",
handler: async (params, actor) => sandbox.invoke("tool", t.name, params, {role: actor.role})});
}
for (const h of c.hooks || []) {
const mode = (kernel.events.get(h.event) || {}).mode || "emit";
ctx.on(h.event, async (payload, next) => {
const role = (payload && payload._role) || "editor";
const out = await sandbox.invoke("hook", h.name, payload, {role});
if (mode === "waterfall") return next(out == null? payload: out);
return out;
});
}
for (const page of c.pages || []) {
const v = SchemaUI.validateSchema(page, {tools: Object.fromEntries(kernel.tools)});
if (!v.ok) { kernel.audit("kernel", "page.reject", manifest.id + "/" + page.id + " " + JSON.stringify(v.issues), false); continue;}
ctx.registerPage(page);
}
ctx.effect("sandbox-process", () => sandbox.kill());
}, {trust: "sandbox"});
}

/* ---------- MCP Server（Streamable HTTP 形态的 JSON-RPC） ---------- */
async function handleMcp(body, token) {
const caps = MCP_TOKENS[token];
const reply = (result) => ({jsonrpc: "2.0", id: body.id?? null, result});
const fail = (code, message) => ({jsonrpc: "2.0", id: body.id?? null, error: {code, message}});
if (!caps) return fail(-32001, "未授权：需要有效的 MCP token（demo-read / demo-write / demo-admin）");
const actor = {label: "mcp-client", role: "editor", userCaps: caps};
try {
switch (body.method) {
case "server/discover":
return reply({protocolVersions: ["2026-07-28", "2025-11-25"],
serverInfo: {name: "lumen-cms", version: "0.1.0"},
capabilities: {tools: {}, resources: {}, prompts: {}}});
case "tools/list":
return reply({tools: [...kernel.tools.entries()]
.filter(([, t]) => caps.includes(t.cap))
.map(([name, t]) => ({name, description: t.description || "",
inputSchema: t.inputSchema || {type: "object", properties: {}},
_meta: {risk: t.risk, owner: t.owner}}))});
case "tools/call": {
const {name, arguments: args} = body.params || {};
const value = await kernel.callTool(name, args || {}, actor);
return reply({content: [{type: "text", text: JSON.stringify(value)}], structuredContent: value});
}
case "resources/list":
return reply({resources: [
{uri: "cms://content-types", name: "内容类型"},
{uri: "cms://composition", name: "插件组装树"},
]});
case "resources/read": {
const uri = body.params && body.params.uri;
const data = uri === "cms://composition"? kernel.dumpComposition()
: uri === "cms://content-types"? ["article", "product"]: null;
if (data === null) return fail(-32002, "资源不存在 " + uri);
return reply({contents: [{uri, mimeType: "application/json", text: JSON.stringify(data)}]});
}
case "prompts/list":
return reply({prompts: [{name: "draft-article", description: "起草文章"},
{name: "seo-review", description: "SEO 审查"}]});
case "prompts/get":
return reply({messages: [{role: "user",
content: {type: "text", text: "请使用 CMS 工具完成：" + (body.params && body.params.name)}}]});
default: return fail(-32601, "未知方法 " + body.method);
}
} catch (e) {
return fail(e.code === "FORBIDDEN"? -32003: -32603, String(e.message || e));
}
}

return {kernel, store, sandboxes, handleMcp, SchemaUI};
}

module.exports = {createApp, MCP_TOKENS};
