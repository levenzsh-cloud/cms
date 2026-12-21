import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

/* Lumen CMS 完整后台：schema 驱动（导航/列表/表单由内容模型生成），
   功能面参考 OvertCMS Default Admin；插件页面走 Schema UI 声明式渲染。 */

type Json = any;
const SITE = 'default';
const apiBase = `/admin-api/v1/sites/${SITE}`;

function token() { return localStorage.getItem('cms-token') || ''; }

async function api(path: string, opts: Json = {}): Promise<Json> {
    const r = await fetch(path, {
        method: opts.method || 'GET',
        headers: { 'content-type': 'application/json', authorization: `Bearer ${token()}`, ...(opts.headers || {}) },
        body: opts.body !== undefined ? JSON.stringify(opts.body) : undefined,
    });
    const text = await r.text();
    let j: Json = null;
    try { j = JSON.parse(text); } catch { /* text */ }
    if (!r.ok) {
        const msg = j?.error?.message || text || `HTTP ${r.status}`;
        const issues = j?.error?.issues;
        throw new Error(issues ? `${msg}：${issues.map((i: Json) => i.message).join('；')}` : msg);
    }
    return j ?? text;
}

async function callTool(name: string, params: Json, role: string): Promise<Json> {
    const r = await fetch(`/api/tools/${encodeURIComponent(name)}`, {
        method: 'POST',
        headers: { 'content-type': 'application/json', 'x-role': role, authorization: `Bearer ${token()}` },
        body: JSON.stringify({ params }),
    });
    const j = await r.json();
    if (!j.ok) throw new Error(j.error);
    return j.result;
}

const btn = 'rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-sm hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:hover:bg-slate-800';
const primary = 'rounded-lg bg-indigo-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-indigo-500 disabled:opacity-50';
const danger = 'rounded-lg border border-red-300 bg-white px-3 py-1.5 text-sm text-red-600 hover:bg-red-50 dark:bg-slate-900';
const input = 'w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm dark:border-slate-700 dark:bg-slate-900';
const label = 'mb-1 block text-sm font-medium text-slate-700 dark:text-slate-300';
const card = 'rounded-xl border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-slate-900';
const badge = 'inline-block rounded-full bg-slate-100 px-2 py-0.5 text-xs dark:bg-slate-800';

function statusBadge(s: string) {
    const colors: Json = {
        published: 'bg-emerald-100 text-emerald-700', draft: 'bg-amber-100 text-amber-700',
        scheduled: 'bg-sky-100 text-sky-700', archived: 'bg-slate-200 text-slate-600',
        trashed: 'bg-red-100 text-red-700',
    };
    const names: Json = { published: '已发布', draft: '草稿', scheduled: '定时', archived: '已归档', trashed: '回收站' };
    return <span className={`inline-block rounded-full px-2 py-0.5 text-xs ${colors[s] || 'bg-slate-100'}`}>{names[s] || s}</span>;
}

function fmtTime(ts: number) {
    if (!ts) return '—';
    return new Date(ts * 1000).toLocaleString('zh-CN', { hour12: false });
}

/* ---------- Schema UI 渲染器（插件页面 / AI 生成页面） ---------- */
function resolve(v: Json, scope: Json): Json {
    if (typeof v === 'string' && v.startsWith('$')) {
        return v.slice(1).split('.').reduce((o: Json, k: string) => (o == null ? undefined : o[k]), scope);
    }
    return v;
}
function visible(node: Json, scope: Json): boolean {
    if (!node.visibleWhen) return true;
    const m = String(node.visibleWhen).match(/^(\$\S+)\s*(>=|<=|>|<|==|!=)\s*(-?[\d.]+)$/);
    if (!m) return true;
    const a = resolve(m[1], scope); const b = Number(m[3]);
    return ({ '>': a > b, '<': a < b, '>=': a >= b, '<=': a <= b, '==': a === b, '!=': a !== b } as Json)[m[2]] ?? true;
}

function SchemaNode({ node, scope, role, refresh, notify }: Json) {
    const [busy, setBusy] = useState(false);
    if (!node || !visible(node, scope)) return null;
    const kids = (node.children || []).map((c: Json, i: number) =>
        <SchemaNode key={i} node={c} scope={scope} role={role} refresh={refresh} notify={notify} />);
    switch (node.type) {
        case 'stack': return <div className="space-y-3">{kids}</div>;
        case 'grid': return <div className="grid gap-3" style={{ gridTemplateColumns: `repeat(${node.columns || 2},1fr)` }}>{kids}</div>;
        case 'card': return <div className={card}>{node.title && <h3 className="mb-2 font-semibold">{node.title}</h3>}{kids}</div>;
        case 'text': return <p className={node.variant === 'muted' ? 'text-sm text-slate-500' : ''}>{String(resolve(node.text ?? node.value, scope) ?? '')}</p>;
        case 'divider': return <hr className="border-slate-200 dark:border-slate-800" />;
        case 'alert': return <div className="rounded-lg bg-amber-50 p-3 text-sm text-amber-800 dark:bg-amber-950">{String(resolve(node.text, scope) ?? '')}</div>;
        case 'stat-row': return <div className="flex gap-6">{(node.items || []).map((it: Json, i: number) => (
            <div key={i}><div className="text-2xl font-bold">{String(resolve(it.value, scope) ?? '—')}</div>
            <div className="text-xs text-slate-500">{it.label}</div></div>))}</div>;
        case 'progress': {
            const v = Number(resolve(node.value, scope) ?? 0);
            return <div><div className="mb-1 flex justify-between text-xs"><span>{node.label}</span><span>{v}%</span></div>
                <div className="h-2 rounded bg-slate-200"><div className="h-2 rounded bg-indigo-500" style={{ width: `${Math.min(100, v)}%` }} /></div></div>;
        }
        case 'list': {
            const items = resolve(node.items, scope) || [];
            return <ul className="space-y-1 text-sm">{items.map((it: Json, i: number) =>
                <li key={i}>{typeof it === 'object' ? Object.values(it).join(' · ') : String(it)}</li>)}</ul>;
        }
        case 'table': {
            const rows = resolve(node.rows || node.source, scope) || [];
            const cols = node.columns || [];
            return <div className="overflow-auto"><table className="w-full text-sm"><thead><tr>
                {cols.map((c: Json, i: number) => <th key={i} className="border-b px-2 py-1 text-left">{c.label || c.key || c.field}</th>)}
                {(node.rowActions || node.rowAction) && <th className="border-b" />}</tr></thead>
                <tbody>{rows.map((row: Json, i: number) => <tr key={i}>
                    {cols.map((c: Json, j: number) => <td key={j} className="border-b px-2 py-1">{String(row[c.key || c.field] ?? '—')}</td>)}
                    {(node.rowActions || node.rowAction) && <td className="border-b px-2 py-1">{(node.rowActions || [node.rowAction]).map((a: Json, k: number) => (
                        <button key={k} className={btn} disabled={busy} onClick={async () => {
                            if (a.confirm && !confirm(a.confirm)) return;
                            setBusy(true);
                            try {
                                const params: Json = {};
                                for (const [pk, pv] of Object.entries(a.params || {})) params[pk] = resolve(pv, { ...scope, row });
                                await callTool(a.tool, params, role); notify('已执行'); refresh();
                            } catch (e: Json) { notify(e.message); } finally { setBusy(false); }
                        }}>{a.label}</button>))}</td>}
                </tr>)}</tbody></table></div>;
        }
        case 'chart': {
            const data = resolve(node.data, scope) || [];
            const max = Math.max(1, ...data.map((d: Json) => Number(d.value ?? d) || 0));
            return <div className="flex items-end gap-2" style={{ height: 120 }}>{data.map((d: Json, i: number) => (
                <div key={i} className="flex flex-1 flex-col items-center gap-1">
                    <div className="w-full rounded-t bg-indigo-500" style={{ height: `${(Number(d.value ?? d) / max) * 100}%` }} />
                    <span className="text-xs text-slate-500">{d.label ?? i}</span></div>))}</div>;
        }
        case 'button': return <button className={primary} disabled={busy} onClick={async () => {
            if (node.action?.confirm && !confirm(node.action.confirm)) return;
            setBusy(true);
            try { await callTool(node.action.tool, node.action.params || {}, role); notify('已执行'); refresh(); }
            catch (e: Json) { notify(e.message); } finally { setBusy(false); }
        }}>{node.label}</button>;
        default: return <div className="text-sm text-slate-400">[{node.type}]</div>;
    }
}

function SchemaPage({ schema, role, notify }: Json) {
    const [data, setData] = useState<Json>({});
    const load = useCallback(async () => {
        const out: Json = {};
        const queries = schema?.queries
            || Object.entries(schema?.data || {}).map(([key, q]: Json) => ({ key, tool: q.query, params: q.params }));
        for (const q of queries) {
            try { out[q.key] = await callTool(q.tool, q.params || {}, role); }
            catch (e: Json) { out[q.key] = { error: e.message }; }
        }
        setData(out);
    }, [schema, role]);
    useEffect(() => { load(); }, [load]);
    if (!schema) return null;
    return <SchemaNode node={schema.layout || schema.root || schema} scope={{ data }} role={role} refresh={load} notify={notify} />;
}

/* ---------- 动态字段编辑器（19 种字段类型） ---------- */
function RichText({ value, onChange }: Json) {
    const ref = useRef<HTMLDivElement>(null);
    const [html, setHtml] = useState(false);
    useEffect(() => {
        if (ref.current && ref.current.innerHTML !== (value || '')) ref.current.innerHTML = value || '';
    }, []);
    const cmd = (c: string, arg?: string) => { document.execCommand(c, false, arg); sync(); };
    const sync = () => onChange(ref.current?.innerHTML || '');
    return <div className="rounded-lg border border-slate-300 dark:border-slate-700">
        <div className="flex flex-wrap gap-1 border-b border-slate-200 p-1 dark:border-slate-800">
            {[['B', 'bold'], ['I', 'italic'], ['U', 'underline'], ['H2', 'formatBlock:h2'], ['H3', 'formatBlock:h3'],
              ['• 列表', 'insertUnorderedList'], ['1. 列表', 'insertOrderedList'], ['引用', 'formatBlock:blockquote']]
                .map(([t, c]) => <button key={c} type="button" className="rounded px-2 py-0.5 text-sm hover:bg-slate-100 dark:hover:bg-slate-800"
                    onClick={() => c.includes(':') ? cmd(c.split(':')[0], c.split(':')[1]) : cmd(c)}>{t}</button>)}
            <button type="button" className="rounded px-2 py-0.5 text-sm hover:bg-slate-100 dark:hover:bg-slate-800"
                onClick={() => { const u = prompt('链接 URL'); if (u) cmd('createLink', u); }}>链接</button>
            <button type="button" className="rounded px-2 py-0.5 text-sm hover:bg-slate-100 dark:hover:bg-slate-800"
                onClick={() => {
                    const block = prompt('插入 CMS 块类型（如 block_hero）');
                    if (block) cmd('insertHTML', `<cms-block type="${block}" data-props='{}'></cms-block><p></p>`);
                }}>+ CMS 块</button>
            <button type="button" className="ml-auto rounded px-2 py-0.5 text-sm hover:bg-slate-100 dark:hover:bg-slate-800"
                onClick={() => setHtml(!html)}>{html ? '可视化' : 'HTML'}</button>
        </div>
        {html
            ? <textarea className="w-full p-3 font-mono text-sm dark:bg-slate-900" rows={8} value={value || ''}
                onChange={(e) => onChange(e.target.value)} />
            : <div ref={ref} contentEditable suppressContentEditableWarning
                className="min-h-32 p-3 text-sm outline-none [&_h2]:text-xl [&_h2]:font-bold [&_h3]:text-lg [&_h3]:font-semibold"
                onInput={sync} />}
    </div>;
}

function FieldEditor({ field, value, onChange, components, postType }: Json) {
    const [options, setOptions] = useState<Json[]>([]);
    const [media, setMedia] = useState<Json[]>([]);
    const ty = field.type;
    useEffect(() => {
        if (ty === 'reference') {
            api(`${apiBase}/collections/${postType}/fields/${field.key}/options`).then((d) => setOptions(d.items || [])).catch(() => {});
        }
        if (['image', 'audio', 'video', 'file'].includes(ty)) {
            api(`${apiBase}/media`).then((d) => setMedia(d.items || [])).catch(() => {});
        }
    }, [ty]);
    const wrap = (el: Json) => (
        <div>
            <label className={label}>{field.label}{field.required && <span className="text-red-500"> *</span>}
                <span className="ml-2 text-xs font-normal text-slate-400">{field.key} · {ty}</span></label>
            {el}
            {field.instruction && <p className="mt-1 text-xs text-slate-400">AI 指引：{field.instruction}</p>}
        </div>
    );
    switch (ty) {
        case 'text': return wrap(<textarea className={input} rows={3} value={value || ''} onChange={(e) => onChange(e.target.value)} />);
        case 'rich_html': return wrap(<RichText value={value} onChange={onChange} />);
        case 'number': return wrap(<input type="number" className={input} value={value ?? ''}
            onChange={(e) => onChange(e.target.value === '' ? null : Number(e.target.value))} />);
        case 'boolean': return wrap(<label className="flex items-center gap-2 text-sm">
            <input type="checkbox" checked={!!value} onChange={(e) => onChange(e.target.checked)} /> 是</label>);
        case 'date': return wrap(<input type="date" className={input} value={value || ''} onChange={(e) => onChange(e.target.value)} />);
        case 'datetime': return wrap(<input type="datetime-local" className={input} value={value || ''} onChange={(e) => onChange(e.target.value)} />);
        case 'time': return wrap(<input type="time" className={input} value={value || ''} onChange={(e) => onChange(e.target.value)} />);
        case 'select': {
            const opts = field.constraints?.options || [];
            return wrap(<select className={input} value={value || ''} onChange={(e) => onChange(e.target.value)}>
                <option value="">（未选）</option>
                {opts.map((o: Json) => <option key={o.value} value={o.value}>{o.label || o.value}</option>)}
            </select>);
        }
        case 'reference': return wrap(<select className={input} value={value ?? ''}
            onChange={(e) => onChange(e.target.value ? Number(e.target.value) : null)}>
            <option value="">（未选）</option>
            {options.map((o: Json) => <option key={o.id} value={o.id}>{o.label}（{o.postType}）</option>)}
        </select>);
        case 'image': case 'audio': case 'video': case 'file': {
            const current = media.find((m) => String(m.id) === String(value));
            return wrap(<div className="space-y-2">
                {current?.dataUrl && ty === 'image' && <img src={current.dataUrl} alt={current.alt} className="h-24 rounded-lg object-cover" />}
                <select className={input} value={value ?? ''} onChange={(e) => onChange(e.target.value ? Number(e.target.value) : null)}>
                    <option value="">（从媒体库选择）</option>
                    {media.map((m: Json) => <option key={m.id} value={m.id}>{m.filename}</option>)}
                </select>
                <input className={input} placeholder="或直接填 URL" value={typeof value === 'string' ? value : ''}
                    onChange={(e) => onChange(e.target.value)} />
            </div>);
        }
        case 'object': {
            const comp = components?.find((c: Json) => c.slug === field.constraints?.componentRef);
            const subFields = comp?.fields || field.constraints?.fields || [];
            if (!subFields.length) return wrap(<textarea className={`${input} font-mono`} rows={4}
                value={JSON.stringify(value || {}, null, 2)}
                onChange={(e) => { try { onChange(JSON.parse(e.target.value)); } catch { /* typing */ } }} />);
            return wrap(<div className="space-y-3 rounded-lg border border-slate-200 p-3 dark:border-slate-800">
                {subFields.map((sf: Json) => <FieldEditor key={sf.key} field={sf} value={(value || {})[sf.key]}
                    components={components} postType={postType}
                    onChange={(v: Json) => onChange({ ...(value || {}), [sf.key]: v })} />)}
            </div>);
        }
        case 'list': {
            const items: Json[] = Array.isArray(value) ? value : [];
            const itemType = field.constraints?.of?.type || 'string';
            return wrap(<div className="space-y-2">
                {items.map((it, i) => <div key={i} className="flex gap-2">
                    <input className={input} value={typeof it === 'object' ? JSON.stringify(it) : it ?? ''}
                        onChange={(e) => {
                            const next = [...items];
                            next[i] = itemType === 'number' ? Number(e.target.value) : e.target.value;
                            onChange(next);
                        }} />
                    <button className={btn} onClick={() => onChange(items.filter((_, j) => j !== i))}>删</button>
                </div>)}
                <button className={btn} onClick={() => onChange([...items, itemType === 'number' ? 0 : ''])}>+ 添加</button>
            </div>);
        }
        case 'json': return wrap(<textarea className={`${input} font-mono`} rows={5}
            value={typeof value === 'string' ? value : JSON.stringify(value ?? {}, null, 2)}
            onChange={(e) => { try { onChange(JSON.parse(e.target.value)); } catch { onChange(e.target.value); } }} />);
        default: return wrap(<input className={input} value={value ?? ''}
            placeholder={field.constraints?.placeholder || ''} onChange={(e) => onChange(e.target.value)} />);
    }
}

/* ---------- 页面：Dashboard / 内容列表 / 编辑器 / 媒体 / Schema ---------- */
function Dashboard({ schema, go, notify }: Json) {
    const [audit, setAudit] = useState<Json[]>([]);
    const [mediaCount, setMediaCount] = useState(0);
    const [templates, setTemplates] = useState<Json[]>([]);
    useEffect(() => {
        api('/admin-api/v1/audit-logs').then((d) => setAudit(d.items || [])).catch(() => {});
        api(`${apiBase}/media`).then((d) => setMediaCount(d.total || 0)).catch(() => {});
        api('/admin-api/v1/templates').then((d) => setTemplates(d.items || [])).catch(() => {});
    }, []);
    const cov = schema?.instructionCoverage;
    return <div className="space-y-4">
        <h1 className="text-2xl font-bold">Dashboard</h1>
        <div className="grid gap-3 md:grid-cols-4">
            <div className={card}><div className="text-3xl font-bold">{schema?.postTypes?.length ?? 0}</div><div className="text-sm text-slate-500">内容模型</div></div>
            <div className={card}><div className="text-3xl font-bold">{mediaCount}</div><div className="text-sm text-slate-500">媒体资产</div></div>
            <div className={card}><div className="text-3xl font-bold">{cov ? `${Math.round(cov.ratio * 100)}%` : '—'}</div>
                <div className="text-sm text-slate-500">AI instruction 覆盖率</div>
                {cov?.missing?.length > 0 && <div className="mt-1 text-xs text-amber-600">缺失：{cov.missing.slice(0, 3).join('、')}</div>}</div>
            <div className={card}><div className="text-3xl font-bold">MCP</div>
                <div className="text-sm text-slate-500">/mcp · Agent 平面 /agent/v1</div>
                <button className={`${btn} mt-2`} onClick={() => go('agents')}>管理 Agent 访问</button></div>
        </div>
        <div className={card}>
            <h2 className="mb-3 font-semibold">内容模型</h2>
            <div className="grid gap-2 md:grid-cols-2">
                {(schema?.postTypes || []).map((pt: Json) => (
                    <div key={pt.slug} className="flex items-center justify-between rounded-lg border border-slate-200 p-3 dark:border-slate-800">
                        <div><div className="font-medium">{pt.pluralName} <span className={badge}>{pt.kind}</span></div>
                            <div className="text-xs text-slate-500">{pt.slug} · {pt.fields?.length} 字段 · {pt.instruction}</div></div>
                        <div className="flex gap-2">
                            <button className={btn} onClick={() => go(pt.kind === 'singleton' ? `singleton:${pt.slug}` : `content:${pt.slug}`)}>打开</button>
                            {pt.kind === 'collection' && <button className={primary} onClick={() => go(`edit:${pt.slug}:new`)}>新建</button>}
                        </div>
                    </div>))}
            </div>
        </div>
        <div className={card}>
            <h2 className="mb-3 font-semibold">Starter 模板（一键安装 schema + seed）</h2>
            <div className="flex flex-wrap gap-2">
                {templates.map((t: Json) => <button key={t.slug} className={btn} onClick={async () => {
                    try {
                        const r = await api(`${apiBase}/templates/${t.slug}/install`, { method: 'POST', body: {} });
                        notify(`模板 ${t.name} 已安装（seed ${r.seeded} 条），刷新页面查看新模型`);
                    } catch (e: Json) { notify(e.message); }
                }}>{t.name} · {t.summary}</button>)}
            </div>
        </div>
        <div className={card}>
            <h2 className="mb-3 font-semibold">最近活动</h2>
            <ul className="space-y-1 text-sm">
                {audit.slice(0, 8).map((a: Json) => <li key={a.id} className="flex justify-between">
                    <span>{a.actor} · {a.action} · {a.resource}</span><span className="text-slate-400">{fmtTime(a.at)}</span></li>)}
                {!audit.length && <li className="text-slate-400">暂无记录</li>}
            </ul>
        </div>
    </div>;
}

function ContentList({ pt, go, notify }: Json) {
    const [status, setStatus] = useState('all');
    const [q, setQ] = useState('');
    const [items, setItems] = useState<Json[]>([]);
    const [selected, setSelected] = useState<Set<number>>(new Set());
    const load = useCallback(async () => {
        const params = new URLSearchParams({ status, q });
        const d = await api(`${apiBase}/collections/${pt.slug}/entries?${params}`);
        setItems(d.items || []);
    }, [pt.slug, status, q]);
    useEffect(() => { load().catch((e) => notify(e.message)); }, [load]);
    const act = async (id: number, action: string) => {
        try {
            if (action === 'trash') await api(`${apiBase}/collections/${pt.slug}/entries/${id}`, { method: 'DELETE' });
            else if (action === 'purge') {
                if (!confirm('永久删除？不可恢复')) return;
                await api(`${apiBase}/collections/${pt.slug}/entries/${id}?purge=true`, { method: 'DELETE', body: { force: true } });
            } else await api(`${apiBase}/collections/${pt.slug}/entries/${id}/${action}`, { method: 'POST', body: {} });
            notify('已完成'); load();
        } catch (e: Json) { notify(e.message); }
    };
    const batch = async (action: string) => {
        try {
            const r = await api(`${apiBase}/collections/${pt.slug}/batch`, { method: 'POST', body: { action, ids: [...selected] } });
            notify(`批量${action}：${r.results.filter((x: Json) => x.ok).length}/${r.results.length} 成功`);
            setSelected(new Set()); load();
        } catch (e: Json) { notify(e.message); }
    };
    return <div className="space-y-4">
        <div className="flex items-center justify-between">
            <h1 className="text-2xl font-bold">{pt.pluralName}</h1>
            <button className={primary} onClick={() => go(`edit:${pt.slug}:new`)}>+ 新建{pt.singularName}</button>
        </div>
        <div className="flex flex-wrap items-center gap-2">
            {[['all', '全部'], ['draft', '草稿'], ['scheduled', '定时'], ['published', '已发布'], ['archived', '已归档'], ['trashed', '回收站']]
                .map(([v, t]) => <button key={v} onClick={() => setStatus(v)}
                    className={status === v ? primary : btn}>{t}</button>)}
            <input className={`${input} max-w-56`} placeholder="搜索…" value={q} onChange={(e) => setQ(e.target.value)} />
            {selected.size > 0 && <>
                <span className="text-sm text-slate-500">已选 {selected.size}</span>
                {['publish', 'unpublish', 'archive', 'restore'].map((a) =>
                    <button key={a} className={btn} onClick={() => batch(a)}>{a}</button>)}
            </>}
        </div>
        <div className={`${card} overflow-auto p-0`}>
            <table className="w-full text-sm">
                <thead><tr className="border-b text-left dark:border-slate-800">
                    <th className="p-3"><input type="checkbox" onChange={(e) =>
                        setSelected(e.target.checked ? new Set(items.map((i) => i.id)) : new Set())} /></th>
                    <th className="p-3">标题</th><th className="p-3">Slug</th><th className="p-3">状态</th>
                    <th className="p-3">语言</th><th className="p-3">更新</th><th className="p-3">操作</th></tr></thead>
                <tbody>
                    {items.map((e) => <tr key={e.id} className="border-b last:border-0 dark:border-slate-800">
                        <td className="p-3"><input type="checkbox" checked={selected.has(e.id)} onChange={(ev) => {
                            const next = new Set(selected);
                            ev.target.checked ? next.add(e.id) : next.delete(e.id);
                            setSelected(next);
                        }} /></td>
                        <td className="p-3 font-medium">{e.title}{e.hasUnpublishedChanges && <span className="ml-2 text-xs text-amber-600">未发布修改</span>}</td>
                        <td className="p-3 text-slate-500">{e.slug}</td>
                        <td className="p-3">{statusBadge(e.status)}</td>
                        <td className="p-3">{e.locale}</td>
                        <td className="p-3 text-slate-500">{fmtTime(e.updatedAt)}</td>
                        <td className="p-3"><div className="flex flex-wrap gap-1">
                            <button className={btn} onClick={() => go(`edit:${pt.slug}:${e.id}`)}>编辑</button>
                            {e.status !== 'published' && e.status !== 'trashed' &&
                                <button className={btn} onClick={() => act(e.id, 'publish')}>发布</button>}
                            {e.status === 'published' && <button className={btn} onClick={() => act(e.id, 'unpublish')}>下线</button>}
                            {e.status === 'trashed'
                                ? <><button className={btn} onClick={() => act(e.id, 'restore')}>恢复</button>
                                    <button className={danger} onClick={() => act(e.id, 'purge')}>永久删除</button></>
                                : <button className={btn} onClick={() => act(e.id, 'trash')}>回收站</button>}
                        </div></td>
                    </tr>)}
                    {!items.length && <tr><td colSpan={7} className="p-6 text-center text-slate-400">暂无内容</td></tr>}
                </tbody>
            </table>
        </div>
    </div>;
}

function EntryEditor({ pt, entryId, components, go, notify }: Json) {
    const isNew = entryId === 'new';
    const isSingleton = pt.kind === 'singleton';
    const [entry, setEntry] = useState<Json>(null);
    const [data, setData] = useState<Json>({});
    const [slug, setSlug] = useState('');
    const [message, setMessage] = useState('');
    const [versions, setVersions] = useState<Json[]>([]);
    const [showVersions, setShowVersions] = useState(false);
    const load = useCallback(async () => {
        if (isSingleton) {
            const e = await api(`${apiBase}/singletons/${pt.slug}`);
            setEntry(e); setData(e.draftData || {}); setSlug(e.slug || pt.slug);
        } else if (!isNew) {
            const e = await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}`);
            setEntry(e); setData(e.draftData || {}); setSlug(e.slug);
        }
    }, [pt.slug, entryId]);
    useEffect(() => { load().catch((e) => notify(e.message)); }, [load]);
    const save = async (then?: string) => {
        try {
            let e: Json;
            if (isSingleton) {
                e = await api(`${apiBase}/singletons/${pt.slug}`, { method: 'PATCH', body: { data, publish: then === 'publish' } });
            } else if (isNew) {
                e = await api(`${apiBase}/collections/${pt.slug}/entries`, { method: 'POST', body: { data, slug: slug || undefined } });
                if (then) e = await api(`${apiBase}/collections/${pt.slug}/entries/${e.id}/${then}`, { method: 'POST', body: {} });
                go(`edit:${pt.slug}:${e.id}`);
            } else {
                e = await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}`,
                    { method: 'PATCH', body: { data, slug, message, expectedVersion: entry?.version } });
                if (then) e = await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}/${then}`,
                    { method: 'POST', body: then === 'schedule' ? { scheduledAt: Math.floor(Date.now() / 1000) + 3600 } : {} });
            }
            setEntry(e); setData(e.draftData || data);
            notify(then === 'publish' ? '已发布' : then === 'schedule' ? '已定时（1 小时后）' : '草稿已保存');
            return e;
        } catch (e: Json) { notify(e.message); }
    };
    const transition = async (action: string) => {
        try {
            const e = await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}/${action}`, { method: 'POST', body: {} });
            setEntry(e); notify('已完成');
        } catch (e: Json) { notify(e.message); }
    };
    const loadVersions = async () => {
        const d = await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}/versions`);
        setVersions(d.items || []); setShowVersions(true);
    };
    const preview = async () => {
        try {
            const r = await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}/preview-token`, { method: 'POST', body: {} });
            prompt('预览链接（1 小时有效）', `${location.origin}${r.previewUrl}`);
        } catch (e: Json) { notify(e.message); }
    };
    return <div className="space-y-4">
        <div className="flex items-center justify-between">
            <h1 className="text-2xl font-bold">{isNew ? `新建${pt.singularName}` : `编辑${pt.singularName}`}</h1>
            {!isSingleton && <button className={btn} onClick={() => go(`content:${pt.slug}`)}>← 返回列表</button>}
        </div>
        <div className="grid gap-4 lg:grid-cols-[1fr_300px]">
            <div className={`${card} space-y-4`}>
                {(pt.fields || []).map((f: Json) => (
                    <FieldEditor key={f.key} field={f} value={data[f.key]} components={components} postType={pt.slug}
                        onChange={(v: Json) => setData({ ...data, [f.key]: v })} />
                ))}
                {!isSingleton && <div><label className={label}>Slug</label>
                    <input className={input} value={slug} onChange={(e) => setSlug(e.target.value)} placeholder="留空自动生成" /></div>}
                <div><label className={label}>修订说明</label>
                    <input className={input} value={message} onChange={(e) => setMessage(e.target.value)} placeholder="本次修改说明（进版本历史）" /></div>
            </div>
            <div className="space-y-4">
                <div className={card}>
                    <h3 className="mb-3 font-semibold">发布</h3>
                    {entry && <div className="mb-3 space-y-1 text-sm text-slate-500">
                        <div>状态：{statusBadge(entry.status || 'draft')}</div>
                        <div>版本：v{entry.version ?? 0} · ETag {entry.etag}</div>
                        <div>发布时间：{fmtTime(entry.publishedAt)}</div>
                        {entry.hasUnpublishedChanges && <div className="text-amber-600">有未发布修改</div>}
                    </div>}
                    <div className="flex flex-col gap-2">
                        <button className={btn} onClick={() => save()}>保存草稿</button>
                        <button className={primary} onClick={() => save('publish')}>发布</button>
                        {!isSingleton && <>
                            <button className={btn} onClick={() => save('schedule')}>定时发布（+1h）</button>
                            {!isNew && <>
                                <button className={btn} onClick={() => transition('unpublish')}>下线</button>
                                <button className={btn} onClick={() => transition('archive')}>归档</button>
                                <button className={btn} onClick={preview}>生成预览链接</button>
                                <button className={btn} onClick={loadVersions}>版本历史</button>
                                <button className={danger} onClick={async () => {
                                    await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}`, { method: 'DELETE' });
                                    notify('已移入回收站'); go(`content:${pt.slug}`);
                                }}>移入回收站</button>
                            </>}
                        </>}
                    </div>
                </div>
                {entry?.publishedData && <div className={card}>
                    <h3 className="mb-2 font-semibold">草稿 vs 线上</h3>
                    <ul className="space-y-1 text-xs">
                        {Object.keys({ ...entry.publishedData, ...data }).filter((k) =>
                            JSON.stringify(entry.publishedData[k]) !== JSON.stringify(data[k]))
                            .map((k) => <li key={k}><span className="font-medium">{k}</span>：
                                <span className="text-red-500 line-through">{String(entry.publishedData[k] ?? '∅')}</span> →
                                <span className="text-emerald-600">{String(data[k] ?? '∅')}</span></li>)}
                        {JSON.stringify(entry.publishedData) === JSON.stringify(data) &&
                            <li className="text-slate-400">与线上一致</li>}
                    </ul>
                </div>}
            </div>
        </div>
        {showVersions && <div className={card}>
            <div className="mb-3 flex justify-between"><h3 className="font-semibold">版本历史</h3>
                <button className={btn} onClick={() => setShowVersions(false)}>关闭</button></div>
            <ul className="space-y-2 text-sm">
                {versions.map((v: Json) => <li key={v.version} className="flex items-center justify-between border-b pb-2 dark:border-slate-800">
                    <span>v{v.version} · {v.message} · {v.actor} · {fmtTime(v.at)}</span>
                    <button className={btn} onClick={async () => {
                        const e = await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}/versions/${v.version}/restore`,
                            { method: 'POST', body: {} });
                        setEntry(e); setData(e.draftData); notify(`已恢复到 v${v.version}`);
                    }}>恢复</button>
                </li>)}
            </ul>
        </div>}
    </div>;
}

function MediaLibrary({ notify }: Json) {
    const [items, setItems] = useState<Json[]>([]);
    const [kind, setKind] = useState('');
    const [q, setQ] = useState('');
    const [selected, setSelected] = useState<Json>(null);
    const load = useCallback(async () => {
        const d = await api(`${apiBase}/media?kind=${kind}&q=${encodeURIComponent(q)}`);
        setItems(d.items || []);
    }, [kind, q]);
    useEffect(() => { load().catch((e) => notify(e.message)); }, [load]);
    const upload = async (files: FileList) => {
        for (const file of Array.from(files)) {
            const dataUrl: string = await new Promise((res) => {
                const r = new FileReader(); r.onload = () => res(r.result as string); r.readAsDataURL(file);
            });
            try {
                const r = await api(`${apiBase}/media`, { method: 'POST', body: {
                    filename: file.name, mimeType: file.type, byteSize: file.size, dataUrl, alt: file.name } });
                notify(r.deduplicated ? `${file.name} 已存在（去重）` : `${file.name} 上传成功`);
            } catch (e: Json) { notify(e.message); }
        }
        load();
    };
    return <div className="space-y-4">
        <div className="flex items-center justify-between">
            <h1 className="text-2xl font-bold">媒体库</h1>
            <label className={`${primary} cursor-pointer`}>上传文件
                <input type="file" multiple className="hidden" onChange={(e) => e.target.files && upload(e.target.files)} /></label>
        </div>
        <div className="flex gap-2">
            {[['', '全部'], ['image', '图片'], ['audio', '音频'], ['video', '视频'], ['file', '文件']]
                .map(([v, t]) => <button key={v} className={kind === v ? primary : btn} onClick={() => setKind(v)}>{t}</button>)}
            <input className={`${input} max-w-56`} placeholder="搜索文件名/alt" value={q} onChange={(e) => setQ(e.target.value)} />
            <button className={btn} onClick={async () => {
                const url = prompt('远程媒体 URL（登记元数据）');
                if (!url) return;
                await api(`${apiBase}/media`, { method: 'POST', body: {
                    filename: url.split('/').pop(), mimeType: 'image/jpeg', url, alt: '' } });
                load();
            }}>URL 导入</button>
        </div>
        <div className="grid gap-4 lg:grid-cols-[1fr_320px]">
            <div className="grid grid-cols-2 gap-3 md:grid-cols-3">
                {items.map((m) => <button key={m.id} onClick={() => setSelected(m)}
                    className={`${card} text-left ${selected?.id === m.id ? 'ring-2 ring-indigo-500' : ''}`}>
                    {m.dataUrl && m.kind === 'image'
                        ? <img src={m.dataUrl} alt={m.alt} className="mb-2 h-28 w-full rounded object-cover" />
                        : <div className="mb-2 flex h-28 items-center justify-center rounded bg-slate-100 text-3xl dark:bg-slate-800">
                            {m.kind === 'image' ? '🖼' : m.kind === 'video' ? '🎬' : m.kind === 'audio' ? '🎵' : '📄'}</div>}
                    <div className="truncate text-sm font-medium">{m.filename}</div>
                    <div className="text-xs text-slate-500">{m.kind} · {(m.byteSize / 1024).toFixed(1)} KB</div>
                </button>)}
                {!items.length && <div className="text-slate-400">暂无媒体</div>}
            </div>
            {selected && <div className={`${card} h-fit space-y-3`}>
                <h3 className="font-semibold">{selected.filename}</h3>
                {selected.dataUrl && selected.kind === 'image' &&
                    <img src={selected.dataUrl} alt={selected.alt} className="w-full cursor-crosshair rounded"
                        title="点击设置焦点"
                        onClick={async (e) => {
                            const rect = (e.target as HTMLImageElement).getBoundingClientRect();
                            const focalPoint = { x: (e.clientX - rect.left) / rect.width, y: (e.clientY - rect.top) / rect.height };
                            const m = await api(`${apiBase}/media/${selected.id}`, { method: 'PATCH', body: { focalPoint } });
                            setSelected(m); notify('焦点已更新');
                        }} />}
                <div className="text-xs text-slate-500">SHA-256 {String(selected.sha256).slice(0, 16)}… · {fmtTime(selected.createdAt)} · {selected.createdBy}</div>
                {['alt', 'caption', 'title', 'credit'].map((k) => (
                    <div key={k}><label className={label}>{k}</label>
                        <input className={input} value={selected[k] || ''}
                            onChange={(e) => setSelected({ ...selected, [k]: e.target.value })} /></div>
                ))}
                <div className="flex gap-2">
                    <button className={primary} onClick={async () => {
                        const m = await api(`${apiBase}/media/${selected.id}`, { method: 'PATCH', body: selected });
                        setSelected(m); notify('已保存'); load();
                    }}>保存</button>
                    <button className={danger} onClick={async () => {
                        try { await api(`${apiBase}/media/${selected.id}`, { method: 'DELETE' }); }
                        catch (e: Json) {
                            if (!confirm(`${e.message}。强制删除？`)) return;
                            await api(`${apiBase}/media/${selected.id}?force=true`, { method: 'DELETE' });
                        }
                        setSelected(null); load(); notify('已删除');
                    }}>删除</button>
                </div>
            </div>}
        </div>
    </div>;
}

const FIELD_TYPES = ['string', 'text', 'slug', 'rich_html', 'number', 'boolean', 'date', 'datetime',
    'time', 'url', 'select', 'reference', 'image', 'audio', 'video', 'file', 'object', 'list', 'json'];

function FieldsBuilder({ fields, setFields }: Json) {
    const update = (i: number, patch: Json) => {
        const next = [...fields]; next[i] = { ...next[i], ...patch }; setFields(next);
    };
    const move = (i: number, dir: number) => {
        const next = [...fields];
        const j = i + dir;
        if (j < 0 || j >= next.length) return;
        [next[i], next[j]] = [next[j], next[i]];
        setFields(next);
    };
    return <div className="space-y-2">
        {fields.map((f: Json, i: number) => (
            <div key={i} className="rounded-lg border border-slate-200 p-3 dark:border-slate-800">
                <div className="flex flex-wrap items-center gap-2">
                    <input className={`${input} max-w-36`} value={f.key} placeholder="key"
                        onChange={(e) => update(i, { key: e.target.value })} />
                    <input className={`${input} max-w-36`} value={f.label} placeholder="标签"
                        onChange={(e) => update(i, { label: e.target.value })} />
                    <select className={`${input} max-w-36`} value={f.type} onChange={(e) => update(i, { type: e.target.value })}>
                        {FIELD_TYPES.map((t) => <option key={t}>{t}</option>)}
                    </select>
                    <label className="flex items-center gap-1 text-sm"><input type="checkbox" checked={!!f.required}
                        onChange={(e) => update(i, { required: e.target.checked })} />必填</label>
                    <label className="flex items-center gap-1 text-sm"><input type="checkbox" checked={f.aiWritable !== false}
                        onChange={(e) => update(i, { aiWritable: e.target.checked })} />AI 可写</label>
                    <label className="flex items-center gap-1 text-sm"><input type="checkbox" checked={!!f.unique}
                        onChange={(e) => update(i, { unique: e.target.checked })} />唯一</label>
                    <span className="ml-auto flex gap-1">
                        <button className={btn} onClick={() => move(i, -1)}>↑</button>
                        <button className={btn} onClick={() => move(i, 1)}>↓</button>
                        <button className={danger} onClick={() => setFields(fields.filter((_: Json, j: number) => j !== i))}>删</button>
                    </span>
                </div>
                <input className={`${input} mt-2`} value={f.instruction || ''} placeholder="AI instruction（给 agent 的填写指引）"
                    onChange={(e) => update(i, { instruction: e.target.value })} />
                {f.type === 'select' && <input className={`${input} mt-2`}
                    value={(f.constraints?.options || []).map((o: Json) => o.value).join(',')}
                    placeholder="选项（逗号分隔）"
                    onChange={(e) => update(i, { constraints: { ...f.constraints,
                        options: e.target.value.split(',').filter(Boolean).map((v: string) => ({ value: v.trim(), label: v.trim(), instruction: '' })) } })} />}
                {f.type === 'object' && <input className={`${input} mt-2`}
                    value={f.constraints?.componentRef || ''} placeholder="组件 slug（如 seo）"
                    onChange={(e) => update(i, { constraints: { ...f.constraints, componentRef: e.target.value } })} />}
                {f.type === 'reference' && <input className={`${input} mt-2`}
                    value={(f.constraints?.targets || []).join(',')} placeholder="引用目标类型（逗号分隔）"
                    onChange={(e) => update(i, { constraints: { ...f.constraints,
                        targets: e.target.value.split(',').map((s: string) => s.trim()).filter(Boolean) } })} />}
            </div>
        ))}
        <button className={btn} onClick={() => setFields([...fields,
            { key: `field_${fields.length + 1}`, label: '新字段', type: 'string', required: false,
              instruction: '', aiWritable: true, constraints: {} }])}>+ 添加字段</button>
    </div>;
}

function SchemaStudio({ schema, reload, notify }: Json) {
    const [tab, setTab] = useState<'models' | 'components'>('models');
    const [editing, setEditing] = useState<Json>(null);
    const isComponent = tab === 'components';
    const items = isComponent ? (schema?.components || []) : (schema?.postTypes || []);
    const save = async () => {
        try {
            const base = `${apiBase}/${isComponent ? 'components' : 'post-types'}`;
            if (editing._new) await api(base, { method: 'POST', body: editing });
            else await api(`${base}/${editing.slug}`, { method: 'PATCH', body: editing });
            notify('模型已保存'); setEditing(null); reload();
        } catch (e: Json) { notify(e.message); }
    };
    return <div className="space-y-4">
        <div className="flex items-center justify-between">
            <h1 className="text-2xl font-bold">Schema Studio</h1>
            <button className={primary} onClick={() => setEditing(isComponent
                ? { _new: true, slug: '', label: '', instruction: '', fields: [] }
                : { _new: true, slug: '', singularName: '', pluralName: '', kind: 'collection',
                    instruction: '', displayField: 'title', slugSourceField: 'title', urlTemplate: '',
                    capabilities: { draft: true, publish: true, schedule: true, delete: true, localize: true },
                    fields: [{ key: 'title', label: '标题', type: 'string', required: true, instruction: '', aiWritable: true, constraints: {} }] })}>
                + 新建{isComponent ? '组件' : '模型'}</button>
        </div>
        <div className="flex gap-2">
            <button className={tab === 'models' ? primary : btn} onClick={() => { setTab('models'); setEditing(null); }}>内容模型</button>
            <button className={tab === 'components' ? primary : btn} onClick={() => { setTab('components'); setEditing(null); }}>块组件</button>
            {schema?.instructionCoverage && <span className="self-center text-sm text-slate-500">
                instruction 覆盖率 {Math.round(schema.instructionCoverage.ratio * 100)}%</span>}
        </div>
        <div className="grid gap-4 lg:grid-cols-[280px_1fr]">
            <div className={`${card} h-fit space-y-1`}>
                {items.map((it: Json) => <button key={it.slug} onClick={() => setEditing({ ...it })}
                    className={`block w-full rounded-lg px-3 py-2 text-left text-sm hover:bg-slate-100 dark:hover:bg-slate-800 ${editing?.slug === it.slug ? 'bg-slate-100 dark:bg-slate-800' : ''}`}>
                    {it.pluralName || it.label} <span className="text-xs text-slate-400">{it.slug} · {it.kind || 'component'}</span>
                </button>)}
            </div>
            {editing ? <div className={`${card} space-y-4`}>
                <div className="grid gap-3 md:grid-cols-3">
                    <div><label className={label}>Slug</label>
                        <input className={input} value={editing.slug} disabled={!editing._new}
                            onChange={(e) => setEditing({ ...editing, slug: e.target.value })} /></div>
                    {isComponent
                        ? <div><label className={label}>标签</label>
                            <input className={input} value={editing.label}
                                onChange={(e) => setEditing({ ...editing, label: e.target.value })} /></div>
                        : <>
                            <div><label className={label}>单数名</label>
                                <input className={input} value={editing.singularName}
                                    onChange={(e) => setEditing({ ...editing, singularName: e.target.value })} /></div>
                            <div><label className={label}>复数名</label>
                                <input className={input} value={editing.pluralName}
                                    onChange={(e) => setEditing({ ...editing, pluralName: e.target.value })} /></div>
                            <div><label className={label}>类型</label>
                                <select className={input} value={editing.kind}
                                    onChange={(e) => setEditing({ ...editing, kind: e.target.value })}>
                                    <option value="collection">collection 集合</option>
                                    <option value="singleton">singleton 单例</option></select></div>
                            <div><label className={label}>URL 模板</label>
                                <input className={input} value={editing.urlTemplate || ''} placeholder="/blog/{slug}"
                                    onChange={(e) => setEditing({ ...editing, urlTemplate: e.target.value })} /></div>
                            <div><label className={label}>显示字段</label>
                                <input className={input} value={editing.displayField || ''}
                                    onChange={(e) => setEditing({ ...editing, displayField: e.target.value })} /></div>
                        </>}
                </div>
                <div><label className={label}>Instruction（给 AI 的模型说明）</label>
                    <textarea className={input} rows={2} value={editing.instruction || ''}
                        onChange={(e) => setEditing({ ...editing, instruction: e.target.value })} /></div>
                <div><label className={label}>字段</label>
                    <FieldsBuilder fields={editing.fields || []}
                        setFields={(fields: Json) => setEditing({ ...editing, fields })} /></div>
                <div className="flex gap-2">
                    <button className={primary} onClick={save}>保存模型</button>
                    {!editing._new && <button className={danger} onClick={async () => {
                        if (!confirm('删除该模型？条目不会自动删除')) return;
                        await api(`${apiBase}/${isComponent ? 'components' : 'post-types'}/${editing.slug}`, { method: 'DELETE' });
                        setEditing(null); reload(); notify('已删除');
                    }}>删除</button>}
                </div>
            </div> : <div className={`${card} text-slate-400`}>左侧选择模型编辑，或新建。</div>}
        </div>
    </div>;
}

/* ---------- 页面：团队 / Agent / API Keys / 可见性 / 运维 / 设置 / 账号 / 插件 / AI ---------- */
function Team({ notify }: Json) {
    const [users, setUsers] = useState<Json[]>([]);
    const [invites, setInvites] = useState<Json[]>([]);
    const [email, setEmail] = useState('');
    const [role, setRole] = useState('editor');
    const load = useCallback(async () => {
        setUsers((await api('/admin-api/v1/users')).items || []);
        setInvites((await api('/admin-api/v1/invitations')).items || []);
    }, []);
    useEffect(() => { load().catch((e) => notify(e.message)); }, [load]);
    return <div className="space-y-4">
        <h1 className="text-2xl font-bold">团队</h1>
        <div className={`${card} overflow-auto p-0`}>
            <table className="w-full text-sm"><thead><tr className="border-b text-left dark:border-slate-800">
                <th className="p-3">成员</th><th className="p-3">角色</th><th className="p-3">状态</th>
                <th className="p-3">加入</th><th className="p-3">操作</th></tr></thead>
                <tbody>{users.map((u) => <tr key={u.id} className="border-b last:border-0 dark:border-slate-800">
                    <td className="p-3"><div className="font-medium">{u.displayName || u.email}</div>
                        <div className="text-xs text-slate-500">{u.email}</div></td>
                    <td className="p-3"><select className={input} value={u.role} onChange={async (e) => {
                        await api(`/admin-api/v1/users/${u.id}/role`, { method: 'PATCH', body: { role: e.target.value } });
                        notify('角色已更新'); load();
                    }}>{['owner', 'admin', 'editor', 'writer', 'viewer'].map((r) => <option key={r}>{r}</option>)}</select></td>
                    <td className="p-3">{u.status}</td>
                    <td className="p-3 text-slate-500">{fmtTime(u.createdAt)}</td>
                    <td className="p-3"><div className="flex gap-1">
                        <button className={btn} onClick={async () => {
                            await api(`/admin-api/v1/users/${u.id}/revoke-sessions`, { method: 'POST', body: {} });
                            notify('已登出全部设备');
                        }}>登出全部</button>
                        <button className={btn} onClick={async () => {
                            const r = await api(`/admin-api/v1/users/${u.id}/send-password-reset`, { method: 'POST', body: {} });
                            prompt('密码重置 token（本地模式）', r.devResetToken);
                        }}>重置密码</button>
                    </div></td>
                </tr>)}</tbody></table>
        </div>
        <div className={card}>
            <h2 className="mb-3 font-semibold">邀请成员</h2>
            <div className="flex flex-wrap gap-2">
                <input className={`${input} max-w-64`} placeholder="邮箱" value={email} onChange={(e) => setEmail(e.target.value)} />
                <select className={`${input} max-w-36`} value={role} onChange={(e) => setRole(e.target.value)}>
                    {['admin', 'editor', 'writer', 'viewer'].map((r) => <option key={r}>{r}</option>)}
                </select>
                <button className={primary} onClick={async () => {
                    try {
                        const r = await api('/admin-api/v1/invitations', { method: 'POST', body: { email, role } });
                        prompt('邀请链接（发给对方）', `${location.origin}${r.acceptUrl}`);
                        setEmail(''); load();
                    } catch (e: Json) { notify(e.message); }
                }}>生成邀请</button>
            </div>
            <ul className="mt-3 space-y-1 text-sm">
                {invites.map((i: Json) => <li key={i.id} className="flex justify-between">
                    <span>{i.email} · {i.role} · {i.acceptedAt ? '已接受' : `过期 ${fmtTime(i.expiresAt)}`}</span>
                    {!i.acceptedAt && <button className={btn} onClick={async () => {
                        await api(`/admin-api/v1/invitations/${i.id}`, { method: 'DELETE' }); load();
                    }}>撤销</button>}
                </li>)}
            </ul>
        </div>
    </div>;
}

function ApiKeys({ notify, agentMode }: Json) {
    const [keys, setKeys] = useState<Json[]>([]);
    const [name, setName] = useState('');
    const [preset, setPreset] = useState(agentMode ? 'agent_drafter' : 'public_read');
    const [site, setSite] = useState<Json>(null);
    const [mcpResult, setMcpResult] = useState('');
    const load = useCallback(async () => {
        setKeys((await api(`${apiBase}/api-keys`)).items || []);
        setSite(await api(apiBase));
    }, []);
    useEffect(() => { load().catch((e) => notify(e.message)); }, [load]);
    return <div className="space-y-4">
        <h1 className="text-2xl font-bold">{agentMode ? 'AI Agents' : 'API Keys'}</h1>
        {agentMode && site && <div className={card}>
            <div className="flex items-center justify-between">
                <div><div className="font-semibold">Agent 写入熔断</div>
                    <div className="text-sm text-slate-500">暂停后所有 agent/API key 写操作被拒绝（423）</div></div>
                <button className={site.agentWritesPaused ? primary : danger} onClick={async () => {
                    await api(`${apiBase}/agent-writes/${site.agentWritesPaused ? 'resume' : 'pause'}`,
                        { method: 'POST', body: {} });
                    notify(site.agentWritesPaused ? '已恢复 agent 写入' : '已暂停 agent 写入'); load();
                }}>{site.agentWritesPaused ? '恢复写入' : '暂停写入'}</button>
            </div>
            <div className="mt-3 space-y-1 text-sm text-slate-500">
                <div>发现清单：<a className="text-indigo-600" href="/.well-known/agent-cms.json" target="_blank">/.well-known/agent-cms.json</a></div>
                <div>Agent 提示词：<a className="text-indigo-600" href="/agent/v1/prompt" target="_blank">/agent/v1/prompt</a>（需 API key）</div>
                <div>MCP 端点：POST /mcp（Bearer API key）</div>
            </div>
            <button className={`${btn} mt-3`} onClick={async () => {
                const r = await fetch('/mcp', { method: 'POST',
                    headers: { 'content-type': 'application/json', authorization: 'Bearer demo-read' },
                    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/list' }) });
                const j = await r.json();
                setMcpResult((j.result?.tools || []).map((t: Json) => t.name).join(', '));
            }}>在线测试 MCP tools/list</button>
            {mcpResult && <div className="mt-2 break-all rounded bg-slate-50 p-2 text-xs dark:bg-slate-800">{mcpResult}</div>}
        </div>}
        <div className={card}>
            <h2 className="mb-3 font-semibold">新建 Key</h2>
            <div className="flex flex-wrap gap-2">
                <input className={`${input} max-w-56`} placeholder="名称" value={name} onChange={(e) => setName(e.target.value)} />
                <select className={`${input} max-w-52`} value={preset} onChange={(e) => setPreset(e.target.value)}>
                    <option value="public_read">public_read（只读投递）</option>
                    <option value="agent_drafter">agent_drafter（写草稿）</option>
                    <option value="agent_publisher">agent_publisher（可发布）</option>
                    <option value="schema_admin">schema_admin（全权限）</option>
                </select>
                <button className={primary} onClick={async () => {
                    try {
                        const r = await api(`${apiBase}/api-keys`, { method: 'POST', body: { name: name || preset, preset } });
                        prompt('API Key（仅显示一次，请保存）', r.secret);
                        setName(''); load();
                    } catch (e: Json) { notify(e.message); }
                }}>创建</button>
            </div>
        </div>
        <div className={`${card} overflow-auto p-0`}>
            <table className="w-full text-sm"><thead><tr className="border-b text-left dark:border-slate-800">
                <th className="p-3">名称</th><th className="p-3">前缀</th><th className="p-3">预设</th>
                <th className="p-3">Scopes</th><th className="p-3">最后使用</th><th className="p-3">状态</th><th className="p-3" /></tr></thead>
                <tbody>{keys.map((k) => <tr key={k.id} className="border-b last:border-0 dark:border-slate-800">
                    <td className="p-3 font-medium">{k.name}</td><td className="p-3 font-mono text-xs">{k.prefix}…</td>
                    <td className="p-3"><span className={badge}>{k.preset}</span></td>
                    <td className="p-3 text-xs text-slate-500">{(k.scopes || []).join(', ')}</td>
                    <td className="p-3 text-slate-500">{fmtTime(k.lastUsedAt)}</td>
                    <td className="p-3">{k.revokedAt ? '已撤销' : '有效'}</td>
                    <td className="p-3">{!k.revokedAt && <button className={danger} onClick={async () => {
                        await api(`${apiBase}/api-keys/${k.id}`, { method: 'DELETE' }); load(); notify('已撤销');
                    }}>撤销</button>}</td>
                </tr>)}
                {!keys.length && <tr><td colSpan={7} className="p-6 text-center text-slate-400">暂无 Key</td></tr>}
                </tbody></table>
        </div>
    </div>;
}

function Visibility({ notify }: Json) {
    const [vis, setVis] = useState<Json>(null);
    const [preview, setPreview] = useState('');
    const [artifact, setArtifact] = useState('robots.txt');
    useEffect(() => { api(`${apiBase}/visibility`).then(setVis).catch((e) => notify(e.message)); }, []);
    if (!vis) return <div className="text-slate-400">加载中…</div>;
    const set = (path: string, value: Json) => {
        const next = JSON.parse(JSON.stringify(vis));
        const parts = path.split('.');
        let o = next;
        for (const p of parts.slice(0, -1)) o = o[p] = o[p] || {};
        o[parts[parts.length - 1]] = value;
        setVis(next);
    };
    const field = (labelText: string, path: string, type = 'text') => {
        const value = path.split('.').reduce((o: Json, k: string) => o?.[k], vis);
        return <div><label className={label}>{labelText}</label>
            {type === 'checkbox'
                ? <input type="checkbox" checked={!!value} onChange={(e) => set(path, e.target.checked)} />
                : <input className={input} value={value ?? ''} onChange={(e) => set(path, e.target.value)} />}</div>;
    };
    return <div className="space-y-4">
        <h1 className="text-2xl font-bold">Visibility（SEO / AEO）</h1>
        <div className={`${card} grid gap-4 md:grid-cols-2`}>
            {field('允许搜索引擎索引', 'allowIndexing', 'checkbox')}
            {field('标题模板（%s 占位）', 'titleTemplate')}
            {field('默认描述', 'defaultDescription')}
            {field('默认 OG 图', 'defaultOgImage')}
            {field('Twitter 账号', 'twitterHandle')}
            <div><label className={label}>AI 爬虫策略</label>
                <select className={input} value={vis.robots?.crawlerPolicy}
                    onChange={(e) => set('robots.crawlerPolicy', e.target.value)}>
                    <option value="allow_all">allow_all 全部允许</option>
                    <option value="search_only">search_only 仅搜索类</option>
                    <option value="block_all">block_all 全部屏蔽</option>
                </select></div>
            {field('Sitemap 启用', 'sitemap.enabled', 'checkbox')}
            {field('Sitemap 更新频率', 'sitemap.defaultChangeFreq')}
            {field('RSS 启用', 'rss.enabled', 'checkbox')}
            {field('RSS 标题', 'rss.title')}
            {field('llms.txt 启用', 'llms.enabled', 'checkbox')}
            {field('llms 摘要', 'llms.summary')}
            {field('实体类型', 'entity.type')}
            {field('实体名称', 'entity.name')}
        </div>
        <button className={primary} onClick={async () => {
            try { setVis(await api(`${apiBase}/visibility`, { method: 'PATCH', body: vis })); notify('已保存'); }
            catch (e: Json) { notify(e.message); }
        }}>保存</button>
        <div className={card}>
            <div className="mb-3 flex gap-2">
                {['robots.txt', 'sitemap.xml', 'rss.xml', 'llms.txt', 'llms-full.txt'].map((a) =>
                    <button key={a} className={artifact === a ? primary : btn} onClick={async () => {
                        setArtifact(a);
                        setPreview(await api(`${apiBase}/visibility/preview/${a}`));
                    }}>{a}</button>)}
            </div>
            <pre className="max-h-96 overflow-auto rounded bg-slate-50 p-3 text-xs dark:bg-slate-800">{preview || '点击上方产物预览'}</pre>
        </div>
    </div>;
}

function Operations({ notify }: Json) {
    const [tab, setTab] = useState('webhooks');
    const [hooks, setHooks] = useState<Json[]>([]);
    const [redirects, setRedirects] = useState<Json[]>([]);
    const [audit, setAudit] = useState<Json[]>([]);
    const [deliveries, setDeliveries] = useState<Json[]>([]);
    const [form, setForm] = useState<Json>({ name: '', url: '', events: 'entry.published' });
    const [redir, setRedir] = useState<Json>({ fromPath: '', toPath: '', statusCode: 301 });
    const load = useCallback(async () => {
        setHooks((await api(`${apiBase}/webhooks`)).items || []);
        setRedirects((await api(`${apiBase}/redirects`)).items || []);
        setAudit((await api('/admin-api/v1/audit-logs')).items || []);
    }, []);
    useEffect(() => { load().catch((e) => notify(e.message)); }, [load]);
    return <div className="space-y-4">
        <h1 className="text-2xl font-bold">运维</h1>
        <div className="flex gap-2">
            {[['webhooks', 'Webhooks'], ['redirects', '重定向'], ['audit', '审计日志']].map(([v, t]) =>
                <button key={v} className={tab === v ? primary : btn} onClick={() => setTab(v)}>{t}</button>)}
        </div>
        {tab === 'webhooks' && <>
            <div className={card}>
                <h2 className="mb-3 font-semibold">新建 Webhook</h2>
                <div className="flex flex-wrap gap-2">
                    <input className={`${input} max-w-44`} placeholder="名称" value={form.name}
                        onChange={(e) => setForm({ ...form, name: e.target.value })} />
                    <input className={`${input} max-w-80`} placeholder="https://… 回调 URL" value={form.url}
                        onChange={(e) => setForm({ ...form, url: e.target.value })} />
                    <input className={`${input} max-w-72`} placeholder="事件（逗号分隔，* 为全部）" value={form.events}
                        onChange={(e) => setForm({ ...form, events: e.target.value })} />
                    <button className={primary} onClick={async () => {
                        const r = await api(`${apiBase}/webhooks`, { method: 'POST', body: {
                            name: form.name, url: form.url,
                            events: form.events.split(',').map((s: string) => s.trim()).filter(Boolean) } });
                        prompt('Signing secret（仅显示一次）', r.secret);
                        load();
                    }}>创建</button>
                </div>
            </div>
            {hooks.map((h) => <div key={h.id} className={card}>
                <div className="flex items-center justify-between">
                    <div><span className="font-medium">{h.name}</span>
                        <span className="ml-2 text-sm text-slate-500">{h.url}</span>
                        <div className="text-xs text-slate-400">{(h.events || []).join(', ')}</div></div>
                    <div className="flex gap-1">
                        <button className={btn} onClick={async () => {
                            const r = await api(`${apiBase}/webhooks/${h.id}/test`, { method: 'POST', body: {} });
                            notify(`测试投递：${r.status} ${r.detail}`); load();
                        }}>测试</button>
                        <button className={btn} onClick={async () =>
                            setDeliveries((await api(`${apiBase}/webhooks/${h.id}/deliveries`)).items || [])}>投递记录</button>
                        <button className={danger} onClick={async () => {
                            await api(`${apiBase}/webhooks/${h.id}`, { method: 'DELETE' }); load();
                        }}>删除</button>
                    </div>
                </div>
            </div>)}
            {deliveries.length > 0 && <div className={card}>
                <h3 className="mb-2 font-semibold">投递记录</h3>
                <ul className="space-y-1 text-sm">{deliveries.slice().reverse().map((d: Json) =>
                    <li key={d.id}>{d.event} · {d.status} · {d.detail} · {fmtTime(d.at)}</li>)}</ul>
            </div>}
        </>}
        {tab === 'redirects' && <>
            <div className={card}>
                <div className="flex flex-wrap gap-2">
                    <input className={`${input} max-w-56`} placeholder="from /old" value={redir.fromPath}
                        onChange={(e) => setRedir({ ...redir, fromPath: e.target.value })} />
                    <input className={`${input} max-w-56`} placeholder="to /new" value={redir.toPath}
                        onChange={(e) => setRedir({ ...redir, toPath: e.target.value })} />
                    <select className={`${input} max-w-28`} value={redir.statusCode}
                        onChange={(e) => setRedir({ ...redir, statusCode: Number(e.target.value) })}>
                        <option>301</option><option>302</option><option>308</option></select>
                    <button className={primary} onClick={async () => {
                        await api(`${apiBase}/redirects`, { method: 'POST', body: redir }); load(); notify('已添加');
                    }}>添加</button>
                </div>
            </div>
            <div className={`${card} overflow-auto p-0`}><table className="w-full text-sm">
                <thead><tr className="border-b text-left dark:border-slate-800">
                    <th className="p-3">From</th><th className="p-3">To</th><th className="p-3">状态码</th><th className="p-3" /></tr></thead>
                <tbody>{redirects.map((r) => <tr key={r.id} className="border-b last:border-0 dark:border-slate-800">
                    <td className="p-3 font-mono text-xs">{r.fromPath}</td>
                    <td className="p-3 font-mono text-xs">{r.toPath}</td>
                    <td className="p-3">{r.statusCode}</td>
                    <td className="p-3"><button className={danger} onClick={async () => {
                        await api(`${apiBase}/redirects/${r.id}`, { method: 'DELETE' }); load();
                    }}>删除</button></td></tr>)}</tbody></table></div>
        </>}
        {tab === 'audit' && <div className={`${card} overflow-auto p-0`}>
            <div className="flex justify-between p-3"><span className="font-semibold">审计日志</span>
                <a className={btn} href="/admin-api/v1/audit-logs/export" target="_blank">导出 NDJSON</a></div>
            <table className="w-full text-sm"><thead><tr className="border-b text-left dark:border-slate-800">
                <th className="p-3">时间</th><th className="p-3">Actor</th><th className="p-3">动作</th><th className="p-3">资源</th></tr></thead>
                <tbody>{audit.map((a) => <tr key={a.id} className="border-b last:border-0 dark:border-slate-800">
                    <td className="p-3 text-slate-500">{fmtTime(a.at)}</td><td className="p-3">{a.actor}</td>
                    <td className="p-3">{a.action}</td><td className="p-3">{a.resource}</td></tr>)}</tbody></table>
        </div>}
    </div>;
}

function Settings({ notify, reloadSchema }: Json) {
    const [site, setSite] = useState<Json>(null);
    const [org, setOrg] = useState<Json>(null);
    const [runtime, setRuntime] = useState<Json>(null);
    const [importText, setImportText] = useState('');
    const [codegen, setCodegen] = useState('');
    useEffect(() => {
        api(apiBase).then(setSite).catch((e) => notify(e.message));
        api('/admin-api/v1/organization').then(setOrg).catch(() => {});
        api('/admin-api/v1/system/runtime').then(setRuntime).catch(() => {});
    }, []);
    if (!site) return <div className="text-slate-400">加载中…</div>;
    return <div className="space-y-4">
        <h1 className="text-2xl font-bold">站点设置</h1>
        <div className={`${card} grid gap-4 md:grid-cols-2`}>
            {[['name', '站点名'], ['baseUrl', 'Base URL'], ['timezone', '时区'], ['defaultLocale', '默认语言']]
                .map(([k, t]) => <div key={k}><label className={label}>{t}</label>
                    <input className={input} value={site[k] || ''} onChange={(e) => setSite({ ...site, [k]: e.target.value })} /></div>)}
            <div className="md:col-span-2"><label className={label}>站点 Instruction（给 AI）</label>
                <textarea className={input} rows={2} value={site.instruction || ''}
                    onChange={(e) => setSite({ ...site, instruction: e.target.value })} /></div>
        </div>
        <button className={primary} onClick={async () => {
            setSite(await api(apiBase, { method: 'PATCH', body: site })); notify('已保存');
        }}>保存站点</button>
        {org && <div className={card}>
            <h2 className="mb-3 font-semibold">组织</h2>
            <div className="grid gap-4 md:grid-cols-2">
                <div><label className={label}>组织名</label>
                    <input className={input} value={org.name || ''} onChange={(e) => setOrg({ ...org, name: e.target.value })} /></div>
                <div><label className={label}>MFA 策略</label>
                    <select className={input} value={org.mfaPolicy} onChange={(e) => setOrg({ ...org, mfaPolicy: e.target.value })}>
                        <option value="optional">optional</option>
                        <option value="required_for_publishers_and_admins">发布者与管理员必填</option>
                        <option value="required_for_all">全员必填</option></select></div>
            </div>
            <button className={`${primary} mt-3`} onClick={async () => {
                setOrg(await api('/admin-api/v1/organization', { method: 'PATCH', body: org })); notify('已保存');
            }}>保存组织</button>
        </div>}
        <div className={card}>
            <h2 className="mb-3 font-semibold">可移植性（导入 / 导出 / Codegen）</h2>
            <div className="flex flex-wrap gap-2">
                <a className={btn} href={`${apiBase}/export`} target="_blank">导出站点 NDJSON</a>
                <button className={btn} onClick={async () => setCodegen(await api(`${apiBase}/codegen`))}>生成 TS 类型</button>
                <button className={btn} onClick={async () => {
                    const schema = await api(`${apiBase}/schema`);
                    prompt('Schema JSON（schema pull）', JSON.stringify(
                        { components: schema.components, postTypes: schema.postTypes }).slice(0, 500) + '…');
                }}>Schema Pull</button>
            </div>
            {codegen && <pre className="mt-3 max-h-64 overflow-auto rounded bg-slate-50 p-3 text-xs dark:bg-slate-800">{codegen}</pre>}
            <textarea className={`${input} mt-3 font-mono`} rows={5} placeholder="粘贴 NDJSON 导入…"
                value={importText} onChange={(e) => setImportText(e.target.value)} />
            <div className="mt-2 flex gap-2">
                <button className={btn} onClick={async () => {
                    const r = await api(`${apiBase}/import`, { method: 'POST', body: { ndjson: importText, dryRun: true } });
                    notify(`预检：${JSON.stringify(r.counts)}`);
                }}>Dry-run 预检</button>
                <button className={primary} onClick={async () => {
                    const r = await api(`${apiBase}/import`, { method: 'POST', body: { ndjson: importText } });
                    notify(`导入完成：${JSON.stringify(r.counts)}`); reloadSchema();
                }}>导入</button>
            </div>
        </div>
        {runtime && <div className={card}>
            <h2 className="mb-2 font-semibold">运行时（只读）</h2>
            <pre className="overflow-auto rounded bg-slate-50 p-3 text-xs dark:bg-slate-800">
                {JSON.stringify(runtime, null, 2)}</pre>
        </div>}
    </div>;
}

function Account({ user, notify }: Json) {
    const [profile, setProfile] = useState<Json>(user || {});
    const [pw, setPw] = useState({ current: '', next: '' });
    return <div className="space-y-4">
        <h1 className="text-2xl font-bold">账号与安全</h1>
        <div className={`${card} grid gap-4 md:grid-cols-2`}>
            {[['displayName', '显示名'], ['title', '头衔'], ['timezone', '时区'], ['locale', '语言']]
                .map(([k, t]) => <div key={k}><label className={label}>{t}</label>
                    <input className={input} value={profile[k] || ''}
                        onChange={(e) => setProfile({ ...profile, [k]: e.target.value })} /></div>)}
            <div className="md:col-span-2"><label className={label}>简介</label>
                <textarea className={input} rows={2} value={profile.bio || ''}
                    onChange={(e) => setProfile({ ...profile, bio: e.target.value })} /></div>
        </div>
        <button className={primary} onClick={async () => {
            await api(`/admin-api/v1/users/${user.id}/profile`, { method: 'PATCH', body: profile });
            notify('资料已保存');
        }}>保存资料</button>
        <div className={card}>
            <h2 className="mb-3 font-semibold">修改密码</h2>
            <div className="flex flex-wrap gap-2">
                <input type="password" className={`${input} max-w-56`} placeholder="当前密码" value={pw.current}
                    onChange={(e) => setPw({ ...pw, current: e.target.value })} />
                <input type="password" className={`${input} max-w-56`} placeholder="新密码（≥8 位）" value={pw.next}
                    onChange={(e) => setPw({ ...pw, next: e.target.value })} />
                <button className={primary} onClick={async () => {
                    try {
                        await api('/admin-api/v1/auth/change-password', { method: 'POST',
                            body: { currentPassword: pw.current, newPassword: pw.next } });
                        notify('密码已修改'); setPw({ current: '', next: '' });
                    } catch (e: Json) { notify(e.message); }
                }}>修改</button>
            </div>
            <p className="mt-3 text-sm text-slate-500">两步验证 / Passkey / OIDC：后置（见 docs/OVERT-MAPPING.md）。</p>
        </div>
    </div>;
}

function Plugins({ composition, role, notify, refreshComposition }: Json) {
    const [pageKey, setPageKey] = useState('');
    const [pageSchema, setPageSchema] = useState<Json>(null);
    const toggle = async (id: string, action: string) => {
        try {
            const r = await fetch(`/api/plugins/${encodeURIComponent(id)}/${action}`, {
                method: 'POST', headers: { 'x-role': role, authorization: `Bearer ${token()}` } });
            const j = await r.json();
            if (!j.ok) throw new Error(j.error);
            notify(`${id} ${action} 完成`); refreshComposition();
        } catch (e: Json) { notify(e.message); }
    };
    const openPage = async (key: string) => {
        const r = await fetch(`/api/page-schema?key=${encodeURIComponent(key)}`);
        setPageSchema(await r.json()); setPageKey(key);
    };
    return <div className="space-y-4">
        <h1 className="text-2xl font-bold">插件（Lumen 沙箱）</h1>
        <div className={`${card} overflow-auto p-0`}>
            <table className="w-full text-sm"><thead><tr className="border-b text-left dark:border-slate-800">
                <th className="p-3">插件</th><th className="p-3">类型</th><th className="p-3">状态</th>
                <th className="p-3">提供</th><th className="p-3">权限</th><th className="p-3" /></tr></thead>
                <tbody>{(composition?.plugins || []).map((p: Json) => (
                    <tr key={p.id} className="border-b last:border-0 dark:border-slate-800">
                        <td className="p-3 font-medium">{p.id}</td><td className="p-3">{p.kind}</td>
                        <td className="p-3"><span className={badge}>{p.state}</span></td>
                        <td className="p-3 text-xs">{(p.provides || []).join(', ')}</td>
                        <td className="p-3 text-xs text-slate-500">{(p.permissions || []).join(', ')}</td>
                        <td className="p-3">{p.kind === 'sandbox' && (
                            p.state === 'Active'
                                ? <button className={btn} onClick={() => toggle(p.id, 'disable')}>禁用</button>
                                : <button className={primary} onClick={() => toggle(p.id, 'enable')}>启用</button>)}</td>
                    </tr>))}</tbody></table>
        </div>
        <div className={card}>
            <h2 className="mb-3 font-semibold">插件页面（Schema UI）</h2>
            <div className="flex flex-wrap gap-2">
                {(composition?.pages || []).map((key: string) =>
                    <button key={key} className={pageKey === key ? primary : btn} onClick={() => openPage(key)}>{key}</button>)}
            </div>
            {pageSchema && <div className="mt-4"><SchemaPage schema={pageSchema} role={role} notify={notify} /></div>}
        </div>
        <div className={card}>
            <h2 className="mb-2 font-semibold">Tool Registry（{composition?.tools?.length || 0}）</h2>
            <div className="flex flex-wrap gap-1">
                {(composition?.tools || []).map((t: Json) =>
                    <span key={t.name} className={badge} title={`${t.owner} · ${t.cap}`}>{t.name}</span>)}
            </div>
        </div>
    </div>;
}

function AiGenerate({ role, notify }: Json) {
    const [promptText, setPromptText] = useState('做一个产品库存看板');
    const [schema, setSchema] = useState<Json>(null);
    const [providers, setProviders] = useState<Json[]>([]);
    const [presets, setPresets] = useState<Json[]>([]);
    const [defaultId, setDefaultId] = useState('');
    const [usage, setUsage] = useState<Json>(null);
    const [form, setForm] = useState<Json>({ id: '', name: '', type: 'openai-compatible',
        baseUrl: '', model: '', apiKey: '', apiKeyEnv: '', temperature: 0.7, maxTokens: 4096 });
    const [chatPrompt, setChatPrompt] = useState('为人体工学椅写一句外贸英文卖点');
    const [chatReply, setChatReply] = useState('');
    const load = useCallback(async () => {
        try {
            const d = await api('/admin-api/v1/ai/providers');
            setProviders(d.items || []); setPresets(d.presets || []);
            setDefaultId(d.defaultProviderId || '');
            setUsage(await api('/admin-api/v1/ai/usage'));
        } catch (e: Json) { notify(e.message); }
    }, []);
    useEffect(() => { load(); }, [load]);
    const applyPreset = (preset: Json) => setForm({ ...form, id: preset.id, name: preset.name,
        type: preset.type, baseUrl: preset.baseUrl, model: preset.model, apiKeyEnv: preset.apiKeyEnv });
    return <div className="space-y-4">
        <h1 className="text-2xl font-bold">AI 服务商与生成</h1>
        <div className={card}>
            <h2 className="mb-3 font-semibold">服务商配置</h2>
            <div className="mb-3 flex flex-wrap gap-2">
                {presets.map((p: Json) => <button key={p.id} className={btn} onClick={() => applyPreset(p)}>{p.name}</button>)}
            </div>
            <div className="grid gap-3 md:grid-cols-3">
                {[['id', 'ID'], ['name', '名称'], ['baseUrl', 'Base URL'], ['model', '模型'],
                  ['apiKey', 'API Key（留空用环境变量）'], ['apiKeyEnv', 'Key 环境变量名']]
                    .map(([k, t]) => <div key={k}><label className={label}>{t}</label>
                        <input className={input} type={k === 'apiKey' ? 'password' : 'text'} value={form[k] || ''}
                            onChange={(e) => setForm({ ...form, [k]: e.target.value })} /></div>)}
                <div><label className={label}>协议</label>
                    <select className={input} value={form.type} onChange={(e) => setForm({ ...form, type: e.target.value })}>
                        <option value="openai-compatible">OpenAI 兼容</option>
                        <option value="anthropic">Anthropic</option></select></div>
                <div><label className={label}>Temperature</label>
                    <input type="number" step="0.1" className={input} value={form.temperature}
                        onChange={(e) => setForm({ ...form, temperature: Number(e.target.value) })} /></div>
                <div><label className={label}>Max Tokens</label>
                    <input type="number" className={input} value={form.maxTokens}
                        onChange={(e) => setForm({ ...form, maxTokens: Number(e.target.value) })} /></div>
            </div>
            <button className={`${primary} mt-3`} onClick={async () => {
                try {
                    const exists = providers.some((p) => p.id === form.id);
                    if (exists) await api(`/admin-api/v1/ai/providers/${form.id}`, { method: 'PATCH', body: form });
                    else await api('/admin-api/v1/ai/providers', { method: 'POST', body: form });
                    notify('服务商已保存'); load();
                } catch (e: Json) { notify(e.message); }
            }}>保存服务商</button>
            <div className="mt-4 space-y-2">
                {providers.map((p: Json) => <div key={p.id}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-slate-200 p-3 dark:border-slate-800">
                    <div>
                        <span className="font-medium">{p.name}</span>
                        {defaultId === p.id && <span className="ml-2 rounded-full bg-emerald-100 px-2 py-0.5 text-xs text-emerald-700">默认</span>}
                        <div className="text-xs text-slate-500">{p.baseUrl} · {p.model} · Key {p.hasKey ? p.apiKeyMasked : '未配置'}</div>
                    </div>
                    <div className="flex gap-1">
                        <button className={btn} onClick={() => setForm({ ...form, ...p, apiKey: '' })}>编辑</button>
                        <button className={btn} onClick={async () => {
                            try {
                                const r = await api(`/admin-api/v1/ai/providers/${p.id}/test`, { method: 'POST', body: {} });
                                notify(`连接成功：${r.model} 回复「${r.reply}」`);
                            } catch (e: Json) { notify(e.message); }
                        }}>测试连接</button>
                        {defaultId !== p.id && <button className={btn} onClick={async () => {
                            await api(`/admin-api/v1/ai/providers/${p.id}`, { method: 'PATCH', body: { isDefault: true } });
                            load(); notify('已设为默认');
                        }}>设为默认</button>}
                        <button className={danger} onClick={async () => {
                            await api(`/admin-api/v1/ai/providers/${p.id}`, { method: 'DELETE' }); load();
                        }}>删除</button>
                    </div>
                </div>)}
                {!providers.length && <div className="text-sm text-slate-400">
                    未配置服务商时 AI 走模拟；也可设环境变量 AI_BASE_URL / AI_API_KEY / AI_MODEL。</div>}
            </div>
            {usage && <div className="mt-3 text-sm text-slate-500">
                用量：{usage.calls} 次调用 · prompt {usage.totalPromptTokens} tokens · completion {usage.totalCompletionTokens} tokens</div>}
        </div>
        <div className={card}>
            <h2 className="mb-3 font-semibold">AI 对话测试</h2>
            <div className="flex gap-2">
                <input className={input} value={chatPrompt} onChange={(e) => setChatPrompt(e.target.value)} />
                <button className={primary} onClick={async () => {
                    try {
                        const r = await api('/admin-api/v1/ai/chat', { method: 'POST', body: { prompt: chatPrompt } });
                        setChatReply(`${r.text}\n\n— ${r.provider} / ${r.model}（${r.usage.promptTokens}+${r.usage.completionTokens} tokens）`);
                        load();
                    } catch (e: Json) { notify(e.message); }
                }}>发送</button>
            </div>
            {chatReply && <pre className="mt-3 whitespace-pre-wrap rounded bg-slate-50 p-3 text-sm dark:bg-slate-800">{chatReply}</pre>}
        </div>
        <div className={card}>
            <h2 className="mb-2 font-semibold">AI 生成页面</h2>
            <p className="mb-3 text-sm text-slate-500">聊天生成 Schema UI 页面：配置服务商后由 LLM 生成，生成物过同一校验器与权限复检；未配置时走模拟生成。</p>
            <div className="flex gap-2">
                <input className={input} value={promptText} onChange={(e) => setPromptText(e.target.value)} />
                <button className={primary} onClick={async () => {
                    try {
                        const r = await callTool('ai.generate_page', { prompt: promptText }, role);
                        setSchema(r.schema);
                        notify(`已生成（${r.source === 'llm' ? 'LLM' : '模拟'}，${r.validation.nodes} 节点，校验通过）`);
                        load();
                    } catch (e: Json) { notify(e.message); }
                }}>生成</button>
            </div>
            {schema && <div className="mt-4"><SchemaPage schema={schema} role={role} notify={notify} /></div>}
        </div>
    </div>;
}

/* ---------- 认证与主壳 ---------- */
function AuthGate({ onDone, notify }: Json) {
    const [setupRequired, setSetupRequired] = useState<boolean | null>(null);
    const [form, setForm] = useState({ email: '', password: '', displayName: '', setupToken: '' });
    const [mode, setMode] = useState('login');
    useEffect(() => {
        api('/admin-api/v1/auth/status').then((d) => setSetupRequired(d.setupRequired)).catch(() => setSetupRequired(false));
    }, []);
    const submit = async () => {
        try {
            if (mode === 'forgot') {
                const r = await api('/admin-api/v1/auth/forgot-password', { method: 'POST', body: { email: form.email } });
                prompt('重置 token（本地模式，生产走邮件）', r.devResetToken);
                setMode('reset'); return;
            }
            if (mode === 'reset') {
                await api('/admin-api/v1/auth/reset-password', { method: 'POST',
                    body: { token: form.setupToken, password: form.password } });
                notify('密码已重置，请登录'); setMode('login'); return;
            }
            const path = setupRequired ? '/admin-api/v1/auth/setup' : '/admin-api/v1/auth/login';
            const r = await api(path, { method: 'POST', body: form });
            localStorage.setItem('cms-token', r.token);
            onDone(r.user);
        } catch (e: Json) { notify(e.message); }
    };
    return <div className="flex min-h-screen items-center justify-center bg-slate-50 p-4 dark:bg-slate-950">
        <div className={`${card} w-full max-w-sm space-y-3`}>
            <h1 className="text-xl font-bold">Lumen CMS</h1>
            <p className="text-sm text-slate-500">{setupRequired ? '首次运行：创建 Owner 账号' : '登录后台'}</p>
            <input className={input} placeholder="邮箱" value={form.email}
                onChange={(e) => setForm({ ...form, email: e.target.value })} />
            {mode !== 'forgot' && <input type="password" className={input} placeholder="密码（≥8 位）" value={form.password}
                onChange={(e) => setForm({ ...form, password: e.target.value })} />}
            {setupRequired && <>
                <input className={input} placeholder="显示名" value={form.displayName}
                    onChange={(e) => setForm({ ...form, displayName: e.target.value })} />
                <input className={input} placeholder="Setup Token（若服务端设置了 CMS_SETUP_TOKEN）" value={form.setupToken}
                    onChange={(e) => setForm({ ...form, setupToken: e.target.value })} />
            </>}
            {mode === 'reset' && <input className={input} placeholder="重置 token" value={form.setupToken}
                onChange={(e) => setForm({ ...form, setupToken: e.target.value })} />}
            <button className={`${primary} w-full`} onClick={submit}>
                {setupRequired ? '创建 Owner 并进入' : mode === 'forgot' ? '发送重置' : mode === 'reset' ? '重置密码' : '登录'}</button>
            {!setupRequired && <div className="flex justify-between text-sm">
                <button className="text-indigo-600" onClick={() => setMode(mode === 'forgot' ? 'login' : 'forgot')}>
                    {mode === 'forgot' ? '返回登录' : '忘记密码'}</button>
                <span className="text-slate-400">邀请链接可直接打开接受</span>
            </div>}
        </div>
    </div>;
}

export default function Admin(props: Json) {
    const [user, setUser] = useState<Json>(null);
    const [checked, setChecked] = useState(false);
    const [view, setView] = useState('dashboard');
    const [schema, setSchema] = useState<Json>(null);
    const [composition, setComposition] = useState<Json>(props.composition);
    const [toast, setToast] = useState('');
    const [palette, setPalette] = useState(false);
    const [paletteQ, setPaletteQ] = useState('');
    const [dark, setDark] = useState(false);
    const notify = useCallback((msg: string) => {
        setToast(msg);
        setTimeout(() => setToast(''), 4000);
    }, []);
    const reloadSchema = useCallback(async () => {
        try { setSchema(await api(`${apiBase}/schema`)); } catch { /* 未登录 */ }
    }, []);
    const refreshComposition = useCallback(async () => {
        const r = await fetch('/api/composition');
        setComposition(await r.json());
    }, []);
    useEffect(() => {
        const invite = new URLSearchParams(location.search).get('token');
        if (invite && location.pathname.includes('accept')) { /* 邀请接受走 API，见 Team */ }
        if (token()) {
            api('/admin-api/v1/auth/me').then((d) => { setUser(d.user); setChecked(true); })
                .catch(() => setChecked(true));
        } else setChecked(true);
    }, []);
    useEffect(() => { if (user) reloadSchema(); }, [user, reloadSchema]);
    useEffect(() => {
        const onKey = (e: KeyboardEvent) => {
            if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
                e.preventDefault(); setPalette(!palette);
            }
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, [palette]);
    useEffect(() => {
        document.documentElement.classList.toggle('dark', dark);
    }, [dark]);

    const role = user?.role === 'owner' ? 'admin' : (user?.role || 'viewer');
    const nav: [string, string][] = useMemo(() => {
        const items: [string, string][] = [['dashboard', '🏠 Dashboard']];
        for (const pt of schema?.postTypes || []) {
            items.push([pt.kind === 'singleton' ? `singleton:${pt.slug}` : `content:${pt.slug}`,
                `📄 ${pt.pluralName}`]);
        }
        items.push(['media', '🖼 媒体库'], ['schema', '🧩 内容模型'], ['team', '👥 团队'],
            ['agents', '🤖 AI Agents'], ['api-keys', '🔑 API Keys'], ['visibility', '🔎 Visibility'],
            ['operations', '🛠 运维'], ['settings', '⚙️ 站点设置'], ['plugins', '🔌 插件'],
            ['ai', '✨ AI 服务商'], ['account', '👤 账号']);
        return items;
    }, [schema]);

    if (!checked) return <div className="p-8 text-slate-400">加载中…</div>;
    if (!user) return <>
        <AuthGate onDone={(u: Json) => setUser(u)} notify={notify} />
        {toast && <div className="fixed bottom-4 right-4 rounded-lg bg-slate-900 px-4 py-2 text-sm text-white">{toast}</div>}
    </>;

    const renderView = () => {
        if (view === 'dashboard') return <Dashboard schema={schema} go={setView} notify={notify} />;
        if (view.startsWith('content:')) {
            const pt = schema?.postTypes?.find((p: Json) => p.slug === view.slice(8));
            return pt ? <ContentList pt={pt} go={setView} notify={notify} /> : <div>模型不存在</div>;
        }
        if (view.startsWith('singleton:') || view.startsWith('edit:')) {
            const parts = view.split(':');
            const pt = schema?.postTypes?.find((p: Json) => p.slug === parts[1]);
            if (!pt) return <div>模型不存在</div>;
            return <EntryEditor pt={pt} entryId={parts[2] || 'new'} components={schema.components}
                go={setView} notify={notify} />;
        }
        switch (view) {
            case 'media': return <MediaLibrary notify={notify} />;
            case 'schema': return <SchemaStudio schema={schema} reload={reloadSchema} notify={notify} />;
            case 'team': return <Team notify={notify} />;
            case 'agents': return <ApiKeys notify={notify} agentMode />;
            case 'api-keys': return <ApiKeys notify={notify} />;
            case 'visibility': return <Visibility notify={notify} />;
            case 'operations': return <Operations notify={notify} />;
            case 'settings': return <Settings notify={notify} reloadSchema={reloadSchema} />;
            case 'account': return <Account user={user} notify={notify} />;
            case 'plugins': return <Plugins composition={composition} role={role} notify={notify}
                refreshComposition={refreshComposition} />;
            case 'ai': return <AiGenerate role={role} notify={notify} />;
            default: return <Dashboard schema={schema} go={setView} notify={notify} />;
        }
    };

    return <div className="min-h-screen bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100">
        <div className="flex">
            <aside className="sticky top-0 flex h-screen w-60 shrink-0 flex-col border-r border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-slate-900">
                <div className="mb-1 text-lg font-bold">Lumen CMS</div>
                <div className="mb-4 text-xs text-slate-500">AI 原生 · Laravel Rust + Lumen 插件</div>
                <button className={`${btn} mb-3 text-left`} onClick={() => setPalette(true)}>⌘K 命令面板</button>
                <nav className="flex-1 space-y-0.5 overflow-auto">
                    {nav.map(([v, t]) => <button key={v} onClick={() => setView(v)}
                        className={`block w-full rounded-lg px-3 py-2 text-left text-sm ${view === v
                            ? 'bg-indigo-50 font-medium text-indigo-700 dark:bg-indigo-950'
                            : 'hover:bg-slate-100 dark:hover:bg-slate-800'}`}>{t}</button>)}
                </nav>
                <div className="border-t border-slate-200 pt-3 text-sm dark:border-slate-800">
                    <div className="font-medium">{user.displayName || user.email}</div>
                    <div className="text-xs text-slate-500">{user.email} · {user.role}</div>
                    <div className="mt-2 flex gap-2">
                        <button className={btn} onClick={() => setDark(!dark)}>{dark ? '☀️' : '🌙'}</button>
                        <button className={btn} onClick={async () => {
                            await api('/admin-api/v1/auth/logout', { method: 'POST', body: {} }).catch(() => {});
                            localStorage.removeItem('cms-token'); setUser(null);
                        }}>登出</button>
                    </div>
                </div>
            </aside>
            <main className="min-w-0 flex-1 p-6">{renderView()}</main>
        </div>
        {palette && <div className="fixed inset-0 z-50 flex items-start justify-center bg-black/40 pt-24"
            onClick={() => setPalette(false)}>
            <div className={`${card} w-full max-w-lg`} onClick={(e) => e.stopPropagation()}>
                <input autoFocus className={input} placeholder="跳转到页面…" value={paletteQ}
                    onChange={(e) => setPaletteQ(e.target.value)} />
                <div className="mt-2 max-h-80 overflow-auto">
                    {nav.filter(([, t]) => t.toLowerCase().includes(paletteQ.toLowerCase()))
                        .map(([v, t]) => <button key={v} className="block w-full rounded px-3 py-2 text-left text-sm hover:bg-slate-100 dark:hover:bg-slate-800"
                            onClick={() => { setView(v); setPalette(false); setPaletteQ(''); }}>{t}</button>)}
                </div>
            </div>
        </div>}
        {toast && <div className="fixed bottom-4 right-4 z-50 max-w-md rounded-lg bg-slate-900 px-4 py-2 text-sm text-white shadow-lg">{toast}</div>}
    </div>;
}
