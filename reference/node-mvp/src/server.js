"use strict";
/* HTTP 服务：后台（Schema 渲染）/ Delivery API / Tool API / MCP / 插件管理 */
const http = require("http");
const {ROLE_CAPS} = require("./kernel");

const esc = (s) => String(s ?? "").replace(/[&<>"']/g,
  c => ({"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"}[c]));

function renderNode(node, scope) {
  const val = (v) => (typeof v === "string" && v.startsWith("$"))
    ? v.slice(1).split(".").reduce((o, k) => (o == null ? undefined : o[k]), scope) : v;
  if (node.visibleWhen) {
    const m = node.visibleWhen.match(/^(\$\S+)\s*(>=|<=|>|<|==|!=)\s*(-?[\d.]+)$/);
    if (m) { const a = val(m[1]), b = +m[3];
      const ok = {">": a > b, "<": a < b, ">=": a >= b, "<=": a <= b, "==": a === b, "!=": a !== b}[m[2]];
      if (!ok) return ""; }
  }
  const kids = () => (node.children || []).map(c => renderNode(c, scope)).join("");
  switch (node.type) {
    case "stack": return `<div class="stack gap-${esc(node.gap || "md")}">${kids()}</div>`;
    case "grid": return `<div class="grid cols-${node.cols || 2}">${kids()}</div>`;
    case "card": return `<div class="card">${node.title ? `<h4>${esc(node.title)}</h4>` : ""}${kids()}</div>`;
    case "text": return `<div class="${node.variant === "muted" ? "muted" : ""}">${esc(val(node.value) ?? "—")}</div>`;
    case "divider": return "<hr>";
    case "alert": return `<div class="alert ${esc(node.level || "info")}">${esc(val(node.value))}</div>`;
    case "stat-row": return `<div class="stat-row">${node.items.map(it => {
      let v = val(it.value);
      if (it.format && it.format.startsWith("number:") && v != null) v = Number(v).toFixed(+it.format.split(":")[1]);
      return `<div class="stat"><div class="v">${esc(v ?? "—")}</div><div class="l">${esc(it.label)}</div></div>`;
    }).join("")}</div>`;
    case "progress": { const v = +val(node.value) || 0, m = +val(node.max) || 100;
      return `<div><div class="muted small">${esc(node.label || "")} ${v} / ${m}</div>
        <div class="progress"><i style="width:${Math.min(100, v / m * 100)}%"></i></div></div>`; }
    case "chart": { const rows = val(node.source) || [];
      const max = Math.max(...rows.map(r => r[node.valueField]), 1);
      return `<div class="chart">${rows.map(r =>
        `<div class="bar"><b>${esc(r[node.valueField])}</b><i style="height:${r[node.valueField] / max * 78}%"></i><span>${esc(r[node.labelField])}</span></div>`).join("")}</div>`; }
    case "list": { const rows = val(node.source) || [];
      return `<ul class="list">${rows.map(r =>
        `<li><span>${esc(r[node.titleField])} · ${esc(r[node.metaField] ?? "")}</span>${node.badgeField ? `<span class="badge">${esc(r[node.badgeField])}</span>` : ""}</li>`).join("")}</ul>`; }
    case "table": { const rows = val(node.source) || [];
      const head = node.columns.map(c => `<th>${esc(c.label)}</th>`).join("") +
        (node.rowActions && node.rowActions.length ? "<th>操作</th>" : "");
      const body = rows.map(r => `<tr>${node.columns.map(c => {
        const v = r[c.field];
        if (c.component === "score-badge") {
          const cls = v == null ? "" : v >= 80 ? "good" : v >= 60 ? "mid" : "low";
          return `<td><span class="badge ${cls}">${v == null ? "未评分" : esc(v)}</span></td>`;
        }
        if (c.component === "badge") return `<td><span class="badge">${esc(v ?? "—")}</span></td>`;
        return `<td>${esc(v ?? "—")}</td>`;
      }).join("")}${node.rowActions && node.rowActions.length ? `<td>${node.rowActions.map(a => {
        const params = {};
        for (const [k, v] of Object.entries(a.action.params || {}))
          params[k] = (typeof v === "string" && v.startsWith("$row.")) ? r[v.slice(5)] : v;
        return `<button class="btn small" data-tool="${esc(a.action.tool)}" data-params='${esc(JSON.stringify(params))}'>${esc(a.label)}</button>`;
      }).join("")}</td>` : ""}</tr>`).join("");
      return `<table><tr>${head}</tr>${body}</table>`; }
    case "button": return `<button class="btn ${node.variant === "primary" ? "primary" : ""}"
      data-tool="${esc(node.action.tool)}" data-params='${esc(JSON.stringify(node.action.params || {}))}'
      ${node.confirm ? `data-confirm="${esc(node.confirm.title || "确认执行？")}"` : ""}>${esc(node.label)}</button>`;
    case "form": return `<div>${node.fields.map(f => `<div class="field"><label>${esc(f.label)}</label>
      ${f.kind === "select"
        ? `<select name="${esc(f.name)}">${(f.options || []).map(o => `<option value="${esc(o.value)}">${esc(o.label)}</option>`).join("")}</select>`
        : f.kind === "textarea" ? `<textarea name="${esc(f.name)}">${esc(f.value ?? "")}</textarea>`
        : `<input type="${f.kind === "checkbox" ? "checkbox" : esc(f.kind || "text")}" name="${esc(f.name)}" value="${esc(f.value ?? "")}" ${f.kind === "checkbox" && f.value ? "checked" : ""}>`}
      </div>`).join("")}
      <button class="btn primary" data-tool="${esc(node.action.tool)}" data-params="{}">${esc(node.submitLabel || "提交")}</button></div>`;
    default: return `<div class="muted">[未实现组件 ${esc(node.type)}]</div>`;
  }
}

const CSS = `body{font:14px/1.55 -apple-system,"PingFang SC","Microsoft YaHei",sans-serif;margin:0;background:#f4f5f7;color:#1a1d23}
header{background:#14161c;color:#fff;padding:12px 20px;display:flex;gap:16px;align-items:center;flex-wrap:wrap}
header a{color:#c7cad1;text-decoration:none}header b{color:#fff}
main{max-width:1080px;margin:20px auto;padding:0 16px 40px}
.panel{background:#fff;border:1px solid #e5e7eb;border-radius:12px;padding:18px;margin-bottom:16px}
.stack{display:flex;flex-direction:column}.gap-sm{gap:8px}.gap-md{gap:14px}.gap-lg{gap:22px}
.grid{display:grid;gap:14px}.cols-2{grid-template-columns:1fr 1fr}.cols-3{grid-template-columns:repeat(3,1fr)}
@media(max-width:700px){.cols-2,.cols-3{grid-template-columns:1fr}}
.card{border:1px solid #e5e7eb;border-radius:12px;padding:14px}.card h4{margin:0 0 10px}
.stat-row{display:grid;grid-template-columns:repeat(auto-fit,minmax(130px,1fr));gap:12px}
.stat{border:1px solid #e5e7eb;border-radius:12px;padding:12px}.stat .v{font-size:24px;font-weight:700}.stat .l{color:#6b7280;font-size:12px}
table{width:100%;border-collapse:collapse}th,td{text-align:left;padding:8px;border-bottom:1px solid #e5e7eb;font-size:13px}th{color:#6b7280}
.btn{border:1px solid #e5e7eb;background:#fff;border-radius:8px;padding:7px 13px;cursor:pointer;font:inherit;font-size:13px}
.btn.primary{background:#4f46e5;color:#fff;border-color:#4f46e5}.btn.small{padding:3px 9px;font-size:12px}
.badge{display:inline-block;padding:1px 8px;border-radius:99px;font-size:12px;background:#eef2f7}
.badge.good{background:#dcfce7;color:#166534}.badge.mid{background:#fef3c7;color:#92400e}.badge.low{background:#fee2e2;color:#991b1b}
.alert{border-radius:10px;padding:10px 12px;border:1px solid #fde68a;background:#fffbeb;color:#92400e}
.progress{height:8px;background:#eef2f7;border-radius:99px;overflow:hidden}.progress i{display:block;height:100%;background:#4f46e5}
.chart{display:flex;align-items:flex-end;gap:10px;height:150px}.chart .bar{flex:1;display:flex;flex-direction:column;align-items:center;gap:6px;height:100%;justify-content:flex-end}
.chart .bar i{display:block;width:70%;background:#4f46e5;border-radius:6px 6px 0 0;min-height:3px}.chart span{font-size:11px;color:#6b7280}
.list{list-style:none;margin:0;padding:0}.list li{display:flex;justify-content:space-between;padding:8px 2px;border-bottom:1px solid #e5e7eb}
.muted{color:#6b7280}.small{font-size:12px}pre{background:#14161c;color:#d6deeb;padding:12px;border-radius:10px;overflow:auto;font-size:11.5px;max-height:360px}
.field{margin-bottom:12px}.field label{display:block;font-size:12px;color:#6b7280;margin-bottom:4px}
input,select,textarea{font:inherit;border:1px solid #e5e7eb;border-radius:8px;padding:7px 10px}
.tag{font-size:11px;padding:2px 8px;border-radius:99px;background:#eef2ff;color:#4f46e5}`;

const CLIENT_JS = `<script>
const role=new URLSearchParams(location.search).get('role')||'editor';
document.querySelectorAll('[data-tool]').forEach(b=>b.onclick=async()=>{
  if(b.dataset.confirm&&!confirm(b.dataset.confirm))return;
  const r=await fetch('/api/tools/'+encodeURIComponent(b.dataset.tool),{method:'POST',
    headers:{'content-type':'application/json','x-role':role},body:JSON.stringify({params:JSON.parse(b.dataset.params||'{}')})});
  const j=await r.json();alert(j.ok?'完成：'+JSON.stringify(j.result).slice(0,200):'失败：'+j.error);
  if(j.ok)location.reload();});
document.querySelectorAll('[data-plugin-toggle]').forEach(b=>b.onclick=async()=>{
  const r=await fetch('/api/plugins/'+encodeURIComponent(b.dataset.pluginToggle)+'/'+b.dataset.action,
    {method:'POST',headers:{'x-role':role}});
  const j=await r.json();alert(j.ok?'已'+(b.dataset.action==='disable'?'禁用':'启用'):'失败：'+j.error);location.reload();});
const gen=document.getElementById('genBtn');
if(gen)gen.onclick=async()=>{const prompt=document.getElementById('genPrompt').value;
  const r=await fetch('/api/ai/generate-page',{method:'POST',headers:{'content-type':'application/json','x-role':role},
    body:JSON.stringify({prompt})});const j=await r.json();
  if(j.ok)location.href='/admin/generated/'+encodeURIComponent(j.result.schema.id)+'?role='+role;
  else alert('生成失败：'+j.error);};
</script>`;

function layout(title, role, body) {
  const roles = ["admin", "editor", "viewer"].map(r =>
    `<a href="?role=${r}" ${r === role ? 'style="color:#fff;font-weight:700"' : ""}>${r}</a>`).join(" ");
  return `<!DOCTYPE html><html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>${esc(title)} · Lumen CMS MVP</title>
<style>${CSS}</style></head><body>
<header><b>Lumen CMS</b><span class="muted">MVP-0 · 一切皆插件</span>
<a href="/?role=${role}">后台首页</a><a href="/api/composition">组装树</a><a href="/api/audit">审计</a>
<span style="flex:1"></span><span class="small">角色 ${roles}</span></header>
<main>${body}</main>${CLIENT_JS}</body></html>`;
}

function createServer(app) {
  const {kernel, store} = app;
  const actorOf = (req, url) => {
    const role = req.headers["x-role"] || url.searchParams.get("role") || "editor";
    return {label: "user:" + role, role, userCaps: ROLE_CAPS[role] || []};
  };
  const json = (res, code, obj) => { res.writeHead(code, {"content-type": "application/json; charset=utf-8"});
    res.end(JSON.stringify(obj, null, 2)); };
  const html = (res, s) => { res.writeHead(200, {"content-type": "text/html; charset=utf-8"}); res.end(s); };
  const readBody = (req) => new Promise((resolve) => {
    let d = ""; req.on("data", c => d += c); req.on("end", () => {
      try { resolve(d ? JSON.parse(d) : {}); } catch { resolve({}); } });
  });

  async function renderSchemaPage(res, schema, source, role) {
    const actor = {label: "user:" + role, role, userCaps: ROLE_CAPS[role] || []};
    const data = {};
    for (const [name, q] of Object.entries(schema.data || {})) {
      try { data[name] = await kernel.callTool(q.query, q.params || {}, actor); }
      catch (e) { data[name] = {}; }
    }
    html(res, layout(schema.title, role,
      `<div class="panel"><h2>${esc(schema.title)} <span class="tag">${esc(source)}</span></h2>
       ${renderNode(schema.layout, {data, state: schema.state || {}, context: {}})}
       <details style="margin-top:14px"><summary class="muted small">Schema JSON</summary>
       <pre>${esc(JSON.stringify(schema, null, 2))}</pre></details></div>`));
  }

  return http.createServer(async (req, res) => {
    const url = new URL(req.url, "http://localhost");
    const role = req.headers["x-role"] || url.searchParams.get("role") || "editor";
    try {
      if (url.pathname === "/" && req.method === "GET") {
        const comp = kernel.dumpComposition();
        const entries = store.db.entries;
        const body = `
        <div class="panel"><h2>插件（fiber 状态机）</h2>
          <table><tr><th>插件</th><th>信任</th><th>状态</th><th>提供</th><th>依赖</th><th>操作</th></tr>
          ${comp.plugins.map(p => `<tr><td>${esc(p.id)} <span class="muted">v${esc(p.version)}</span></td>
            <td>${esc(p.trust)}</td><td><span class="badge ${p.state === "ACTIVE" ? "good" : p.state === "FAILED" ? "low" : "mid"}">${esc(p.state)}</span></td>
            <td>${esc(p.provides.join(", ") || "—")}</td><td>${esc(p.requires.join(", ") || "—")}</td>
            <td>${p.state === "ACTIVE"
              ? `<button class="btn small" data-plugin-toggle="${esc(p.id)}" data-action="disable">禁用</button>`
              : `<button class="btn small" data-plugin-toggle="${esc(p.id)}" data-action="enable">启用</button>`}</td></tr>`).join("")}
          </table>
          <p class="muted small">禁用插件后其钩子 / Tool / 页面立即消失（effect 账本回滚）。</p></div>
        <div class="panel"><h2>插件页面（Schema UI）</h2>
          ${comp.pages.map(k => { const [pid, page] = k.split("/");
            return `<p><a href="/admin/page/${encodeURIComponent(pid)}/${encodeURIComponent(page)}?role=${role}">${esc(k)}</a></p>`; }).join("") || "<p class=muted>无</p>"}
          <h3>AI 生成页面</h3>
          <input id="genPrompt" placeholder="例如：做一个产品库存看板" style="width:60%">
          <button class="btn primary" id="genBtn">生成</button></div>
        <div class="panel"><h2>内容条目</h2>
          <table><tr><th>ID</th><th>类型</th><th>标题</th><th>状态</th><th>SEO</th><th>操作</th></tr>
          ${entries.map(e => `<tr><td>${e.id}</td><td>${esc(e.type)}</td><td>${esc(e.title)}</td>
            <td><span class="badge">${esc(e.status)}</span></td><td>${e.seoScore ?? "—"}</td>
            <td>${e.status !== "published"
              ? `<button class="btn small" data-tool="content.publish" data-params='{"id":${e.id}}' data-confirm="确认发布？（发布前钩子将运行）">发布</button>` : ""}</td></tr>`).join("")}
          </table><p class="muted small">发布需要 content:publish 能力（仅 admin）；发布前 SEO 插件钩子会自动补分。</p></div>
        <div class="panel"><h2>MCP</h2><p class="small">POST /mcp，Header <code>Authorization: Bearer demo-write</code>，
          方法 server/discover、tools/list、tools/call、resources/list、prompts/list。</p></div>`;
        return html(res, layout("后台", role, body));
      }
      const pageMatch = url.pathname.match(/^\/admin\/page\/([^/]+)\/([^/]+)$/);
      if (pageMatch && req.method === "GET") {
        const entry = kernel.pages.get(decodeURIComponent(pageMatch[1]) + "/" + decodeURIComponent(pageMatch[2]));
        if (!entry) return json(res, 404, {ok: false, error: "页面不存在（插件可能已禁用）"});
        return renderSchemaPage(res, entry.page, "插件 " + entry.pluginId, role);
      }
      const genMatch = url.pathname.match(/^\/admin\/generated\/([^/]+)$/);
      if (genMatch && req.method === "GET") {
        const found = [...store.db.generatedPages].reverse()
          .find(g => g.schema.id === decodeURIComponent(genMatch[1]));
        if (!found) return json(res, 404, {ok: false, error: "生成页面不存在"});
        return renderSchemaPage(res, found.schema, "AI 生成 · 已校验", role);
      }
      if (url.pathname.startsWith("/api/tools/") && req.method === "POST") {
        const name = decodeURIComponent(url.pathname.slice("/api/tools/".length));
        const body = await readBody(req);
        const result = await kernel.callTool(name, body.params || {}, actorOf(req, url));
        return json(res, 200, {ok: true, result});
      }
      if (url.pathname === "/api/ai/generate-page" && req.method === "POST") {
        const body = await readBody(req);
        const result = await kernel.callTool("ai.generate_page", {prompt: body.prompt || ""}, actorOf(req, url));
        return json(res, 200, {ok: true, result});
      }
      const pluginMatch = url.pathname.match(/^\/api\/plugins\/([^/]+)\/(enable|disable)$/);
      if (pluginMatch && req.method === "POST") {
        const actor = actorOf(req, url);
        if (!actor.userCaps.includes("plugin:manage"))
          return json(res, 403, {ok: false, error: "需要 plugin:manage 能力（admin）"});
        const id = decodeURIComponent(pluginMatch[1]);
        const ok = pluginMatch[2] === "disable" ? await kernel.disablePlugin(id) : await kernel.enablePlugin(id);
        return json(res, ok ? 200 : 404, {ok, state: kernel.fibers.get(id)?.state});
      }
      if (url.pathname === "/api/composition") return json(res, 200, kernel.dumpComposition());
      if (url.pathname === "/api/audit") return json(res, 200, kernel.auditLog.slice(-100));
      if (url.pathname.startsWith("/api/content/")) {
        const type = decodeURIComponent(url.pathname.slice("/api/content/".length));
        return json(res, 200, {items: store.db.entries.filter(e => e.type === type && e.status === "published")});
      }
      if (url.pathname === "/mcp" && req.method === "POST") {
        const body = await readBody(req);
        const token = String(req.headers.authorization || "").replace(/^Bearer\s+/i, "");
        return json(res, 200, await app.handleMcp(body, token));
      }
      return json(res, 404, {ok: false, error: "not found: " + url.pathname});
    } catch (e) {
      return json(res, e.code === "FORBIDDEN" ? 403 : 500, {ok: false, error: String(e.message || e)});
    }
  });
}

module.exports = {createServer, renderNode};
