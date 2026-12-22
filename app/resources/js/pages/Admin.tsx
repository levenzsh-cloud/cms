import { Component, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
    Btn, Check, CommandPalette, SelectBox, SwitchToggle, TabsBar, TextArea,
    TextInput, Toasts, btnCls, cardCls, dangerCls, inputCls, labelCls,
    notifyToast, primaryCls,
} from '../components/kit';
import {
    Activity, BarChart3, Bell, Blocks, Bot, Calendar, FileText, Gauge, Globe, Image as ImageIcon,
    Inbox, KeyRound, Layers, LogOut, Mail, MessageSquare, Moon, Palette, Puzzle, Rss, Search,
    Settings as SettingsIcon, BookOpen, ClipboardCheck, Plug, ShoppingCart, Sparkles, Store, Sun, UserRound, Users,
} from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { Avatar, AvatarFallback } from '@/components/ui/avatar';
import { Separator } from '@/components/ui/separator';

/* Lumen CMS 完整后台：schema 驱动（导航/列表/表单由内容模型生成），
   功能面参考 OvertCMS Default Admin；插件页面走 Schema UI 声明式渲染。 */

type Json = any;
const SITE = 'default';
const apiBase = `/admin-api/v1/sites/${SITE}`;

function token() { return localStorage.getItem('cms-token') || ''; }
// 后台界面语言：zh / en，localStorage 持久化，侧边栏底部切换
const UI_LANG = () => localStorage.getItem('cms-ui-lang') || 'zh';
const EN: Record<string, string> = {
    '概览': 'Overview', '内容': 'Content', 'AI 与接入': 'AI & Access', '站点': 'Site',
    '数据与归因': 'Analytics', '多语言': 'Languages', '媒体库': 'Media',
    '内容模型': 'Content Models', 'AI 服务商': 'AI Providers', '插件': 'Plugins',
    '插件市场': 'Marketplace', '变更审核': 'Change Review', '知识检索': 'Knowledge',
    '外部 MCP': 'External MCP', '表单': 'Forms', '外观': 'Appearance',
    '运维': 'Operations', '站点设置': 'Site Settings', '团队': 'Team', '账号': 'Account',
    '文章': 'Articles', '产品': 'Products', '作者': 'Authors', '询盘': 'Inquiries',
    '询盘管理': 'Inquiry Manager', '询盘统计': 'Inquiry Stats', '设置': 'Settings',
    'RSS 订阅': 'RSS Feed', 'SEO 审计': 'SEO Audit', '搜索…': 'Search…',
    'AI 原生 · 插件沙箱': 'AI-native · Sandboxed plugins',
    '欢迎回来': 'Welcome back', '你的内容': 'Your content', '最近活动': 'Recent activity',
    '内容模型数': 'Content models', '媒体资产': 'Media assets', '新建': 'New',
    '保存草稿': 'Save draft', '发布': 'Publish', '重新发布': 'Republish',
    '已发布': 'Published', '草稿': 'Draft', '全部': 'All', '回收站': 'Trash',
    '编辑': 'Edit', '删除': 'Delete', '保存': 'Save', '取消': 'Cancel',
    '语言版本': 'Languages', 'AI 翻译': 'AI Translate',
    '内容、媒体与 AI Agent 的运行概览。': 'Content, media and AI agents at a glance.',
    '系统运行正常': 'All systems operational',
    'AI instruction 覆盖率': 'AI instruction coverage', 'Agent 接入': 'Agent access',
    '管理 Agent 访问': 'Manage agent access', '进入集合浏览条目，或编辑单例页面。':
    'Browse a collection or edit a singleton page.', '管理模型 →': 'Manage models →',
    '集合': 'Collection', '单例': 'Singleton', '团队与 AI Agent 的最新操作。':
    'Latest updates from your team and AI agents.', '图片 / 文件 / 视频': 'Images / files / video',
    '全部字段已标注': 'All fields annotated',
};
const t = (zh: string) => (UI_LANG() === 'en' ? (EN[zh] || zh) : zh);


function csrfToken() {
    return document.cookie.split(';').map((p) => p.trim())
        .find((p) => p.startsWith('cms-csrf='))?.slice(9) || '';
}
async function api(path: string, opts: Json = {}): Promise<Json> {
    // 会话走 HttpOnly Cookie；写请求带 CSRF 双提交头。旧 localStorage token 仅作兼容回退。
    const legacy = token();
    const r = await fetch(path, {
        method: opts.method || 'GET',
        credentials: 'same-origin',
        headers: { 'content-type': 'application/json',
            ...(legacy ? { authorization: `Bearer ${legacy}` } : {}),
            'x-csrf-token': csrfToken(), ...(opts.headers || {}) },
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

const btn = btnCls;
const primary = primaryCls;
const danger = dangerCls;
const input = inputCls;
const label = labelCls;
const card = cardCls;
const badge = 'inline-flex items-center rounded-md border px-2 py-0.5 text-xs font-medium text-muted-foreground';

function statusBadge(s: string) {
    const colors: Json = {
        published: 'bg-emerald-100 text-emerald-700', draft: 'bg-amber-100 text-amber-700',
        scheduled: 'bg-sky-100 text-sky-700', archived: 'bg-slate-200 text-foreground/70',
        trashed: 'bg-red-100 text-red-700',
    };
    const names: Json = { published: '已发布', draft: '草稿', scheduled: '定时', archived: '已归档', trashed: '回收站' };
    return <span className={`inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium ${colors[s] || 'bg-muted text-muted-foreground'}`}>
        <span className="size-1.5 rounded-full bg-current opacity-70" />{names[s] || s}</span>;
}

/// 单页崩溃不拖垮整个后台：显示错误 + 重试，切页自动重置（key=view）
class PageErrorBoundary extends Component<Json, Json> {
    state = { error: null as Json };
    static getDerivedStateFromError(error: Json) { return { error }; }
    render() {
        if (this.state.error) return <div className="rounded-xl border border-destructive/40 bg-destructive/5 p-6">
            <h2 className="font-semibold text-destructive">这个页面出错了</h2>
            <p className="mt-1 break-all text-sm text-muted-foreground">
                {String(this.state.error?.message || this.state.error)}</p>
            <button type="button" className="mt-4 rounded-md border px-3 py-1.5 text-sm hover:bg-muted"
                onClick={() => this.setState({ error: null })}>重试</button>
        </div>;
        return this.props.children;
    }
}

function fmtTime(ts: number) {
    if (!ts) return '—';
    return new Date(ts * 1000).toLocaleString('zh-CN', { hour12: false });
}

function relTime(ts: number) {
    if (!ts) return '—';
    const diff = Math.floor(Date.now() / 1000) - ts;
    if (diff < 60) return '刚刚';
    if (diff < 3600) return `${Math.floor(diff / 60)} 分钟前`;
    if (diff < 86400) return `${Math.floor(diff / 3600)} 小时前`;
    if (diff < 86400 * 30) return `${Math.floor(diff / 86400)} 天前`;
    return new Date(ts * 1000).toLocaleDateString('zh-CN');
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
        case 'text': return <p className={node.variant === 'muted' ? 'text-sm text-muted-foreground' : ''}>{String(resolve(node.text ?? node.value, scope) ?? '')}</p>;
        case 'divider': return <hr className="border-border " />;
        case 'alert': return <div className="rounded-xl border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900 dark:border-amber-900 dark:bg-amber-950 dark:text-amber-200">{String(resolve(node.text ?? node.value, scope) ?? '')}</div>;
        case 'stat-row': return <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">{(node.items || []).map((it: Json, i: number) => (
            <div key={i} className="rounded-xl border bg-card p-4 shadow-sm">
                <div className="text-sm font-medium text-muted-foreground">{it.label}</div>
                <div className="mt-1 truncate text-2xl font-semibold tracking-tight">{String(resolve(it.value, scope) ?? '—')}</div>
            </div>))}</div>;
        case 'progress': {
            const v = Number(resolve(node.value, scope) ?? 0);
            return <div><div className="mb-1 flex justify-between text-xs"><span>{node.label}</span><span>{v}%</span></div>
                <div className="h-2 rounded bg-slate-200"><div className="h-2 rounded bg-primary/100" style={{ width: `${Math.min(100, v)}%` }} /></div></div>;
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
                        <Btn variant="ghost" key={k} className={btn} disabled={busy} onClick={async () => {
                            if (a.confirm && !confirm(a.confirm)) return;
                            setBusy(true);
                            try {
                                const params: Json = {};
                                for (const [pk, pv] of Object.entries(a.params || {})) params[pk] = resolve(pv, { ...scope, row });
                                await callTool(a.tool, params, role); notify('已执行'); refresh();
                            } catch (e: Json) { notify(e.message); } finally { setBusy(false); }
                        }}>{a.label}</Btn>))}</td>}
                </tr>)}</tbody></table></div>;
        }
        case 'chart': {
            const data = resolve(node.data, scope) || [];
            const max = Math.max(1, ...data.map((d: Json) => Number(d.value ?? d) || 0));
            return <div className="flex items-end gap-2" style={{ height: 120 }}>{data.map((d: Json, i: number) => (
                <div key={i} className="flex flex-1 flex-col items-center gap-1">
                    <div className="w-full rounded-t bg-primary/100" style={{ height: `${(Number(d.value ?? d) / max) * 100}%` }} />
                    <span className="text-xs text-muted-foreground">{d.label ?? i}</span></div>))}</div>;
        }
        case 'button': return <Btn variant="primary" disabled={busy} onClick={async () => {
            if (node.action?.confirm && !confirm(node.action.confirm)) return;
            setBusy(true);
            try { await callTool(node.action.tool, node.action.params || {}, role); notify('已执行'); refresh(); }
            catch (e: Json) { notify(e.message); } finally { setBusy(false); }
        }}>{node.label}</Btn>;
        default: return <div className="text-sm text-muted-foreground">[{node.type}]</div>;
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

/* 插件菜单图标：manifest 里写名字，宿主映射到 lucide（未知名字回退 Puzzle） */
const pluginIcons: Json = {
    rss: Rss, gauge: Gauge, inbox: Inbox, puzzle: Puzzle, chart: BarChart3,
    bell: Bell, calendar: Calendar, mail: Mail, message: MessageSquare,
    cart: ShoppingCart, globe: Globe, sparkles: Sparkles, settings: SettingsIcon,
};

/* 插件独立页面：按 page key 拉 Schema 渲染（与插件页内预览同一渲染器） */
function PluginPage({ pageKey, title, role, notify }: Json) {
    const [schema, setSchema] = useState<Json>(null);
    const [error, setError] = useState('');
    useEffect(() => {
        setSchema(null); setError('');
        fetch(`/api/page-schema?key=${encodeURIComponent(pageKey)}`)
            .then((r) => r.json())
            .then((d) => { if (d && d.ok === false) setError(d.error); else setSchema(d); })
            .catch((e) => setError(e.message));
    }, [pageKey]);
    return <div className="space-y-6">
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">{schema?.title || title}</h1>
            <p className="mt-1 text-sm text-muted-foreground">插件页面 · {pageKey}</p>
        </div>
        {error && <div className="rounded-xl border border-destructive/40 bg-destructive/5 p-4 text-sm text-destructive">{error}</div>}
        {schema ? <SchemaPage schema={schema} role={role} notify={notify} />
            : !error && <div className="text-sm text-muted-foreground">加载插件页面…</div>}
    </div>;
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
    return <div className="rounded-lg border border-input ">
        <div className="flex flex-wrap gap-1 border-b border-border p-1 ">
            {[['B', 'bold'], ['I', 'italic'], ['U', 'underline'], ['H2', 'formatBlock:h2'], ['H3', 'formatBlock:h3'],
              ['• 列表', 'insertUnorderedList'], ['1. 列表', 'insertOrderedList'], ['引用', 'formatBlock:blockquote']]
                .map(([t, c]) => <Btn variant="ghost" key={c} type="button" className="rounded px-2 py-0.5 text-sm hover:bg-muted "
                    onClick={() => c.includes(':') ? cmd(c.split(':')[0], c.split(':')[1]) : cmd(c)}>{t}</Btn>)}
            <Btn variant="ghost" type="button" className="rounded px-2 py-0.5 text-sm hover:bg-muted "
                onClick={() => { const u = prompt('链接 URL'); if (u) cmd('createLink', u); }}>链接</Btn>
            <Btn variant="ghost" type="button" className="rounded px-2 py-0.5 text-sm hover:bg-muted "
                onClick={() => {
                    const block = prompt('插入 CMS 块类型（如 block_hero）');
                    if (block) cmd('insertHTML', `<cms-block type="${block}" data-props='{}'></cms-block><p></p>`);
                }}>+ CMS 块</Btn>
            <Btn variant="ghost" type="button" className="ml-auto rounded px-2 py-0.5 text-sm hover:bg-muted "
                onClick={() => setHtml(!html)}>{html ? '可视化' : 'HTML'}</Btn>
        </div>
        {html
            ? <TextArea className="w-full p-3 font-mono text-sm " rows={8} value={value || ''}
                onChange={(e) => onChange(e.target.value)} />
            : <div ref={ref} contentEditable suppressContentEditableWarning
                className="min-h-32 p-3 text-sm outline-none [&_h2]:text-xl [&_h2]:font-bold [&_h3]:text-lg [&_h3]:font-semibold"
                onInput={sync} />}
    </div>;
}

/* Yjs 实时协作编辑：CRDT 文档经 HTTP 中继同步（800ms 轮询），含在线 presence */
function CollabText({ entryId, fieldKey, value, onChange }: Json) {
    const [presence, setPresence] = useState<Json[]>([]);
    const [blocks, setBlocks] = useState<Json[]>([]);
    useEffect(() => { loadComposition().then((c) => setBlocks(c.blocks || [])); }, []);
    const [text, setText] = useState(value || '');
    const stateRef = useRef<Json>(null);
    useEffect(() => {
        let stopped = false;
        const client = Math.random().toString(36).slice(2, 10);
        const colors = ['#6366f1', '#ec4899', '#f59e0b', '#10b981', '#3b82f6'];
        const color = colors[client.charCodeAt(0) % colors.length];
        const docId = `entry-${entryId}-${fieldKey}`;
        (async () => {
            const Y = await import('yjs');
            if (stopped) return;
            const doc = new Y.Doc();
            const ytext = doc.getText('body');
            const b64 = (u: Uint8Array) => btoa(String.fromCharCode(...u));
            const unb64 = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
            let seq = 0;
            let seeded = false;
            const pull = async () => {
                try {
                    const r = await api(`/admin-api/v1/collab/${docId}?since=${seq}`);
                    for (const u of r.updates || []) {
                        if (u.client !== client) Y.applyUpdate(doc, unb64(u.update), 'remote');
                        seq = Math.max(seq, u.seq);
                    }
                    setPresence((r.presence || []).filter((p: Json) => p.client !== client));
                    if (!seeded) {
                        seeded = true;
                        if (ytext.length === 0 && value) {
                            ytext.insert(0, value);
                        }
                        setText(ytext.toString());
                    }
                } catch { /* 轮询失败下轮重试 */ }
            };
            await pull();
            doc.on('update', async (update: Uint8Array, origin: Json) => {
                setText(ytext.toString());
                onChange(ytext.toString());
                if (origin === 'remote') return;
                try {
                    // 不用 POST 返回的 seq 推进游标：并发时可能跳过对方的更新，
                    // 游标只由 pull 推进（自己的更新会被 client 过滤）
                    await api(`/admin-api/v1/collab/${docId}/update`, {
                        method: 'POST',
                        body: { client, update: b64(update) },
                    });
                } catch { /* ignore */ }
            });
            const beat = () => api(`/admin-api/v1/collab/${docId}/presence`, {
                method: 'POST',
                body: { client, name: '编辑者', color },
            }).catch(() => {});
            beat();
            const timer = setInterval(() => { pull(); beat(); }, 800);
            stateRef.current = { doc, ytext, timer };
        })();
        return () => {
            stopped = true;
            if (stateRef.current?.timer) clearInterval(stateRef.current.timer);
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [entryId, fieldKey]);
    const edit = (next: string) => {
        setText(next);
        const st = stateRef.current;
        if (!st) { onChange(next); return; }
        const cur = st.ytext.toString();
        if (cur === next) return;
        // 前后缀 diff，只改变化段，保留并发合并语义
        let start = 0;
        while (start < cur.length && start < next.length && cur[start] === next[start]) start++;
        let endCur = cur.length;
        let endNext = next.length;
        while (endCur > start && endNext > start && cur[endCur - 1] === next[endNext - 1]) {
            endCur--; endNext--;
        }
        st.doc.transact(() => {
            if (endCur > start) st.ytext.delete(start, endCur - start);
            if (endNext > start) st.ytext.insert(start, next.slice(start, endNext));
        });
    };
    return <div>
        <div className="mb-1.5 flex items-center gap-2 text-xs text-muted-foreground">
            <span className="inline-block h-2 w-2 rounded-full bg-emerald-500" />
            实时协作中（Yjs）
            {presence.map((p: Json) => (
                <span key={p.client} className="rounded-full px-2 py-0.5 text-white"
                    style={{ background: p.color }}>{p.name}</span>
            ))}
            {!presence.length && <span>暂无其他编辑者</span>}
            {blocks.length > 0 && <span className="ml-auto flex items-center gap-1">
                {blocks.map((b: Json) => (
                    <Btn key={b.key} onClick={() => {
                        const attrs: Json = {};
                        for (const f of b.fields || []) {
                            const v = prompt(`${b.label} · ${f.label}`, f.default || '');
                            if (v === null) return;
                            attrs[f.key] = f.type === 'number' ? Number(v) : v;
                        }
                        edit(`${text}\n<!--cms-block:${b.key} ${JSON.stringify(attrs)}-->\n`);
                    }}>+ {b.label}</Btn>
                ))}
            </span>}
        </div>
        <TextArea rows={10} value={text} onChange={(e: Json) => edit(e.target.value)}
            placeholder="多人同时编辑这里，修改实时合并…" />
    </div>;
}

function FieldEditor({ field, value, onChange, components, postType, entryId }: Json) {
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
    const textLen = typeof value === 'string'
        ? (ty === 'rich_html' ? value.replace(/<[^>]+>/g, '') : value).length : null;
    const maxLen = field.maxLength || field.validation?.maxLength || null;
    const wrap = (el: Json) => (
        <div>
            <div className="flex items-baseline justify-between gap-2">
                <label className={label}>{field.label}{field.required && <span className="text-red-500"> *</span>}
                    <span className="ml-2 text-xs font-normal text-muted-foreground">{field.key} · {ty}</span></label>
                {textLen !== null && ['string', 'text', 'rich_html', 'markdown', 'slug'].includes(ty) &&
                    <span className={`shrink-0 text-xs tabular-nums ${maxLen && textLen > maxLen
                        ? 'font-medium text-destructive' : 'text-muted-foreground'}`}>
                        {textLen}{maxLen ? ` / ${maxLen}` : ''} 字</span>}
            </div>
            {el}
            {field.instruction && <p className="mt-1 text-xs text-muted-foreground">AI 指引：{field.instruction}</p>}
        </div>
    );
    const [pluginType, setPluginType] = useState<Json>(null);
    useEffect(() => {
        if (ty && ty.includes('/')) {
            loadComposition().then((c) => setPluginType(
                (c.fieldTypes || []).find((t: Json) => t.key === ty) || null));
        }
    }, [ty]);
    if (ty && ty.includes('/')) {
        const base = pluginType?.base || 'string';
        if (base === 'color') return wrap(
            <div className="flex items-center gap-2">
                <input type="color" aria-label={field.label} className="h-9 w-14 cursor-pointer rounded border"
                    value={value || '#4f46e5'} onChange={(e) => onChange(e.target.value)} />
                <TextInput className="max-w-36" value={value || ''}
                    onChange={(e) => onChange(e.target.value)} />
            </div>);
        if (base === 'number') return wrap(<TextInput type="number" value={value ?? ''}
            onChange={(e) => onChange(e.target.value === '' ? null : Number(e.target.value))} />);
        if (base === 'text') return wrap(<TextArea rows={3} value={value || ''}
            onChange={(e) => onChange(e.target.value)} />);
        if (base === 'boolean') return wrap(<label className="flex items-center gap-2 text-sm">
            <SwitchToggle checked={!!value} onChange={(checked: boolean) => onChange(checked)} ariaLabel="是" /> 是</label>);
        if (base === 'select') return wrap(<SelectBox ariaLabel={field.label || field.key}
            placeholder="（未选）" value={value || ''} onChange={(v: string) => onChange(v)}
            options={(pluginType?.options || []).map((o: Json) =>
                typeof o === 'string' ? { value: o, label: o } : o)} />);
        return wrap(<TextInput value={value || ''} onChange={(e) => onChange(e.target.value)} />);
    }
    switch (ty) {
        case 'text': return wrap(<TextArea rows={3} value={value || ''} onChange={(e) => onChange(e.target.value)} />);
        case 'rich_html': return wrap(entryId
            ? <CollabText entryId={entryId} fieldKey={field.key} value={value} onChange={onChange} />
            : <RichText value={value} onChange={onChange} />);
        case 'number': return wrap(<TextInput type="number"  value={value ?? ''}
            onChange={(e) => onChange(e.target.value === '' ? null : Number(e.target.value))} />);
        case 'boolean': return wrap(<label className="flex items-center gap-2 text-sm">
            <SwitchToggle checked={!!value} onChange={(checked: boolean) => onChange(checked)} ariaLabel="是" /> 是</label>);
        case 'date': return wrap(<TextInput type="date"  value={value || ''} onChange={(e) => onChange(e.target.value)} />);
        case 'datetime': return wrap(<TextInput type="datetime-local"  value={value || ''} onChange={(e) => onChange(e.target.value)} />);
        case 'time': return wrap(<TextInput type="time"  value={value || ''} onChange={(e) => onChange(e.target.value)} />);
        case 'select': {
            const opts = field.constraints?.options || [];
            return wrap(<SelectBox ariaLabel={field.label || field.key} placeholder="（未选）" value={value || ''}
                onChange={(v: string) => onChange(v)}
                options={opts.map((o: Json) => ({ value: o.value, label: o.label || o.value }))} />);
        }
        case 'reference': return wrap(<SelectBox ariaLabel={field.label || field.key} placeholder="（未选）" value={value ?? ''}
            onChange={(v: string) => onChange(v ? Number(v) : null)}
            options={options.map((o: Json) => ({ value: o.id, label: `${o.label}（${o.postType}）` }))} />);
        case 'image': case 'audio': case 'video': case 'file': {
            const current = media.find((m) => String(m.id) === String(value));
            return wrap(<div className="space-y-2">
                {current?.dataUrl && ty === 'image' && <img src={current.dataUrl} alt={current.alt} className="h-24 rounded-lg object-cover" />}
                <SelectBox ariaLabel="从媒体库选择" placeholder="（从媒体库选择）" value={value ?? ''}
                    onChange={(v: string) => onChange(v ? Number(v) : null)}
                    options={media.map((m: Json) => ({ value: m.id, label: m.filename }))} />
                <TextInput  placeholder="或直接填 URL" value={typeof value === 'string' ? value : ''}
                    onChange={(e) => onChange(e.target.value)} />
            </div>);
        }
        case 'object': {
            const comp = components?.find((c: Json) => c.slug === field.constraints?.componentRef);
            const subFields = comp?.fields || field.constraints?.fields || [];
            if (!subFields.length) return wrap(<TextArea className="font-mono" rows={4}
                value={JSON.stringify(value || {}, null, 2)}
                onChange={(e) => { try { onChange(JSON.parse(e.target.value)); } catch { /* typing */ } }} />);
            return wrap(<div className="space-y-3 rounded-lg border border-border p-3 ">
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
                    <TextInput  value={typeof it === 'object' ? JSON.stringify(it) : it ?? ''}
                        onChange={(e) => {
                            const next = [...items];
                            next[i] = itemType === 'number' ? Number(e.target.value) : e.target.value;
                            onChange(next);
                        }} />
                    <Btn onClick={() => onChange(items.filter((_, j) => j !== i))}>删</Btn>
                </div>)}
                <Btn onClick={() => onChange([...items, itemType === 'number' ? 0 : ''])}>+ 添加</Btn>
            </div>);
        }
        case 'json': return wrap(<TextArea className="font-mono" rows={5}
            value={typeof value === 'string' ? value : JSON.stringify(value ?? {}, null, 2)}
            onChange={(e) => { try { onChange(JSON.parse(e.target.value)); } catch { onChange(e.target.value); } }} />);
        default: return wrap(<TextInput  value={value ?? ''}
            placeholder={field.constraints?.placeholder || ''} onChange={(e) => onChange(e.target.value)} />);
    }
}

/* ---------- 页面：Dashboard / 内容列表 / 编辑器 / 媒体 / Schema ---------- */
function PluginWidget({ pageKey, role, notify }: Json) {
    const [schema, setSchema] = useState<Json>(null);
    useEffect(() => {
        fetch(`/api/page-schema?key=${encodeURIComponent(pageKey)}`)
            .then((r) => r.json()).then(setSchema).catch(() => {});
    }, [pageKey]);
    if (!schema) return <div className="text-sm text-muted-foreground">加载小部件…</div>;
    return <SchemaPage schema={schema} role={role} notify={notify} />;
}

function PluginSettings({ pluginId, notify }: Json) {
    const [data, setData] = useState<Json>(null);
    const [values, setValues] = useState<Json>({});
    useEffect(() => {
        api(`/admin-api/v1/plugins/${pluginId}/settings`).then((d) => {
            setData(d); setValues(d.values || {});
        }).catch((e) => notify(e.message));
    }, [pluginId]);
    if (!data) return <div className="text-muted-foreground">加载中…</div>;
    const fields: Json[] = data.schema?.fields || [];
    const save = async () => {
        try {
            const r = await api(`/admin-api/v1/plugins/${pluginId}/settings`, {
                method: 'PUT', body: { values },
            });
            setValues({ ...values, ...r.values });
            notify('插件设置已保存');
        } catch (e: Json) { notify(e.message); }
    };
    return <div className="space-y-4">
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">插件设置</h1>
            <p className="mt-1 text-sm text-muted-foreground">{pluginId} · 表单由插件 settings schema 自动生成，插件通过 ctx.kv.get('settings') 读取</p>
        </div>
        <div className={`${card} max-w-2xl space-y-4`}>
            {fields.map((f) => (
                <div key={f.key}>
                    <label className={label}>{f.label}</label>
                    {f.type === 'boolean'
                        ? <SwitchToggle checked={!!values[f.key]}
                            onChange={(v: boolean) => setValues({ ...values, [f.key]: v })} />
                        : f.type === 'select'
                            ? <SelectBox value={values[f.key] || f.default || ''}
                                onChange={(v: string) => setValues({ ...values, [f.key]: v })}
                                options={(f.options || []).map((o: string) => ({ value: o, label: o }))} />
                            : f.type === 'text'
                                ? <TextArea rows={3} value={values[f.key] || ''}
                                    onChange={(e: Json) => setValues({ ...values, [f.key]: e.target.value })} />
                                : <TextInput type={f.type === 'number' ? 'number' : 'text'}
                                    value={values[f.key] ?? ''}
                                    onChange={(e: Json) => setValues({ ...values,
                                        [f.key]: f.type === 'number' ? Number(e.target.value) : e.target.value })} />}
                </div>
            ))}
            <Btn variant="primary" onClick={save}>保存设置</Btn>
        </div>
    </div>;
}

function Dashboard({ schema, composition, role, go, notify }: Json) {
    const [audit, setAudit] = useState<Json[]>([]);
    const [mediaCount, setMediaCount] = useState(0);
    const [templates, setTemplates] = useState<Json[]>([]);
    useEffect(() => {
        api('/admin-api/v1/audit-logs').then((d) => setAudit(d.items || [])).catch(() => {});
        api(`${apiBase}/media`).then((d) => setMediaCount(d.total || 0)).catch(() => {});
        api('/admin-api/v1/templates').then((d) => setTemplates(d.items || [])).catch(() => {});
    }, []);
    const cov = schema?.instructionCoverage;
    const stats = [
        { label: '内容模型', value: schema?.postTypes?.length ?? 0, icon: Layers, hint: 'PostType / Component' },
        { label: '媒体资产', value: mediaCount, icon: ImageIcon, hint: '图片 / 文件 / 视频' },
        { label: 'AI instruction 覆盖率', value: cov ? `${Math.round(cov.ratio * 100)}%` : '—', icon: Sparkles,
          hint: cov?.missing?.length ? `缺失：${cov.missing.slice(0, 3).join('、')}` : '全部字段已标注' },
        { label: 'Agent 接入', value: 'MCP', icon: Bot, hint: '/mcp · /agent/v1' },
    ];
    return <div className="space-y-6">
        <div className="flex flex-wrap items-end justify-between gap-3">
            <div>
                <h1 className="text-[26px] font-semibold tracking-tight">{t('欢迎回来')}</h1>
                <p className="mt-1 text-sm text-muted-foreground">
                    内容、媒体与 AI Agent 的运行概览。
                    <span className="ml-2 inline-flex items-center gap-1.5">
                        <span className="h-1.5 w-1.5 rounded-full bg-emerald-500" />{t('系统运行正常')}</span>
                </p>
            </div>
            {(schema?.postTypes || []).filter((pt: Json) => pt.kind === 'collection').slice(0, 1)
                .map((pt: Json) => <Btn key={pt.slug} variant="primary"
                    onClick={() => go(`edit:${pt.slug}:new`)}>+ 新建{pt.singularName}</Btn>)}
        </div>
        <div className="grid overflow-hidden rounded-xl border bg-card shadow-sm md:grid-cols-2 xl:grid-cols-4">
            {stats.map((st, i) => (
                <div key={st.label} className={`p-5 ${i > 0 ? 'border-t md:border-l md:border-t-0' : ''}`}>
                    <div className="flex items-center justify-between">
                        <span className="text-sm text-muted-foreground">{st.label}</span>
                        <st.icon className="size-4 text-muted-foreground" />
                    </div>
                    <div className="mt-2 text-3xl font-semibold tracking-tight tabular-nums">{st.value}</div>
                    <div className="mt-1 truncate text-xs text-muted-foreground">{st.hint}</div>
                    {st.label === 'AI instruction 覆盖率' && cov && (
                        <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-muted">
                            <div className="h-full rounded-full bg-primary transition-all" style={{ width: `${Math.round(cov.ratio * 100)}%` }} />
                        </div>)}
                    {st.label === 'Agent 接入' && (
                        <Btn className="mt-3" onClick={() => go('agents')}>{t('管理 Agent 访问')}</Btn>)}
                </div>
            ))}
        </div>
        {(composition?.widgets || []).length > 0 && (
            <div className="grid gap-4 md:grid-cols-2">
                {composition.widgets.map((w: Json) => (
                    <div key={w.key} className={card}>
                        <h2 className="mb-3 text-base font-semibold tracking-tight">{w.title}</h2>
                        <PluginWidget pageKey={w.page} role={role} notify={notify} />
                    </div>
                ))}
            </div>
        )}
        <div>
            <div className="mb-3 flex items-end justify-between">
                <div>
                    <h2 className="text-base font-semibold tracking-tight">{t('你的内容')}</h2>
                    <p className="mt-0.5 text-sm text-muted-foreground">{t('进入集合浏览条目，或编辑单例页面。')}</p>
                </div>
                <button type="button" className="text-sm text-muted-foreground hover:text-foreground"
                    onClick={() => go('schema')}>{t('管理模型 →')}</button>
            </div>
            <div className="divide-y overflow-hidden rounded-xl border bg-card shadow-sm">
                {(schema?.postTypes || []).map((pt: Json) => (
                    <div key={pt.slug} className="flex items-center gap-3 px-4 py-3.5 transition-colors hover:bg-muted/40">
                        <span className="flex size-9 shrink-0 items-center justify-center rounded-lg border bg-muted/40">
                            <Layers className="size-4 text-muted-foreground" /></span>
                        <div className="min-w-0 flex-1">
                            <div className="font-medium">{pt.pluralName}
                                <Badge variant="secondary" className="ml-2">
                                    {pt.kind === 'singleton' ? t('单例') : t('集合')}</Badge></div>
                            <div className="truncate text-xs text-muted-foreground">
                                {pt.instruction || `${pt.slug} · ${pt.fields?.length} 个字段`}</div>
                        </div>
                        {pt.kind === 'collection' &&
                            <Btn onClick={() => go(`edit:${pt.slug}:new`)}>新建</Btn>}
                        <button type="button" aria-label={`打开${pt.pluralName}`}
                            className="text-muted-foreground hover:text-foreground"
                            onClick={() => go(pt.kind === 'singleton' ? `singleton:${pt.slug}` : `content:${pt.slug}`)}>→</button>
                    </div>))}
            </div>
        </div>
        <div className={card}>
            <h2 className="mb-1 text-base font-semibold tracking-tight">Starter 模板</h2><p className="mb-4 text-sm text-muted-foreground">一键安装 schema + seed 数据。</p>
            <div className="flex flex-wrap gap-2">
                {templates.map((t: Json) => <Btn variant="ghost" key={t.slug} className={btn} onClick={async () => {
                    try {
                        const r = await api(`${apiBase}/templates/${t.slug}/install`, { method: 'POST', body: {} });
                        notify(`模板 ${t.name} 已安装（seed ${r.seeded} 条），刷新页面查看新模型`);
                    } catch (e: Json) { notify(e.message); }
                }}>{t.name} · {t.summary}</Btn>)}
            </div>
        </div>
        <div className={card}>
            <h2 className="mb-1 text-base font-semibold tracking-tight">{t('最近活动')}</h2>
            <p className="mb-3 text-sm text-muted-foreground">{t('团队与 AI Agent 的最新操作。')}</p>
            <ul className="text-sm">
                {audit.slice(0, 8).map((a: Json) => <li key={a.id} className="flex items-center justify-between gap-4 border-b py-2.5 last:border-0">
                    <span className="flex min-w-0 items-center gap-2.5">
                        <span className="flex size-7 shrink-0 items-center justify-center rounded-full bg-muted text-[11px] font-semibold uppercase">
                            {String(a.actor || '?').slice(0, 2)}</span>
                        <span className="truncate"><span className="font-medium">{a.actor}</span>
                            <span className="text-muted-foreground"> · {a.action} · {a.resource}</span></span></span>
                    <span className="shrink-0 text-xs text-muted-foreground" title={fmtTime(a.at)}>{relTime(a.at)}</span></li>)}
                {!audit.length && <li className="text-muted-foreground">暂无记录</li>}
            </ul>
        </div>
    </div>;
}

const COMMON_LOCALES: [string, string][] = [
    ['zh-CN', '简体中文'], ['zh-TW', '繁體中文'], ['en', 'English'], ['ja', '日本語'],
    ['ko', '한국어'], ['de', 'Deutsch'], ['fr', 'Français'], ['es', 'Español'],
    ['pt', 'Português'], ['it', 'Italiano'], ['nl', 'Nederlands'], ['ru', 'Русский'],
    ['ar', 'العربية'], ['hi', 'हिन्दी'], ['vi', 'Tiếng Việt'], ['th', 'ไทย'],
    ['id', 'Bahasa Indonesia'], ['tr', 'Türkçe'], ['pl', 'Polski'], ['sv', 'Svenska'],
];
const localeName = (code: string) =>
    COMMON_LOCALES.find(([c]) => c === code)?.[1] || code;

/// 编辑器语言切换（参考 OvertCMS）：同 slug 译文互跳，缺失语言一键 AI 翻译
function LocaleSwitcher({ pt, entry, go, notify }: Json) {
    const [site, setSite] = useState<Json>(null);
    const [siblings, setSiblings] = useState<Json[]>([]);
    const [busy, setBusy] = useState('');
    useEffect(() => { api(apiBase).then(setSite).catch(() => {}); }, []);
    useEffect(() => {
        if (!entry?.slug) return;
        api(`${apiBase}/collections/${pt.slug}/entries?status=all&q=`)
            .then((d) => setSiblings((d.items || []).filter((e: Json) => e.slug === entry.slug)))
            .catch(() => {});
    }, [pt.slug, entry?.slug, entry?.id]);
    if (!site || !entry) return null;
    const locales: string[] = site.locales?.length ? site.locales : [site.defaultLocale || 'zh-CN'];
    if (locales.length < 2) return null;
    const translate = async (target: string) => {
        setBusy(target);
        try {
            const r = await api('/admin-api/v1/i18n/translate', {
                method: 'POST', body: { sourceId: entry.id, targetLocale: target },
            });
            notify(r.note || '译稿已生成');
            if (r.entry?.id) go(`edit:${pt.slug}:${r.entry.id}`);
        } catch (e: Json) { notify(e.message); } finally { setBusy(''); }
    };
    return <div className={card}>
        <h3 className="mb-3 font-semibold">语言版本</h3>
        <div className="space-y-1.5">
            {locales.map((loc) => {
                const sib = siblings.find((e) => e.locale === loc);
                const current = entry.locale === loc;
                return <div key={loc}
                    className={`flex items-center gap-2 rounded-lg px-2.5 py-2 text-sm ${current ? 'bg-primary/10 font-medium' : 'hover:bg-muted/60'}`}>
                    <span className={`h-2 w-2 shrink-0 rounded-full ${!sib ? 'bg-muted-foreground/30'
                        : sib.status === 'published' ? 'bg-emerald-500' : 'bg-amber-500'}`} />
                    <span className="min-w-0 flex-1 truncate">
                        {localeName(loc)}
                        <span className="ml-1.5 text-xs text-muted-foreground">{loc}</span>
                        {loc === site.defaultLocale &&
                            <span className="ml-1.5 text-xs text-muted-foreground">默认</span>}
                    </span>
                    {current
                        ? <span className="text-xs text-muted-foreground">编辑中</span>
                        : sib
                            ? <Btn onClick={() => go(`edit:${pt.slug}:${sib.id}`)}>切换</Btn>
                            : <Btn disabled={busy === loc} onClick={() => translate(loc)}>
                                {busy === loc ? '翻译中…' : 'AI 翻译'}</Btn>}
                </div>;
            })}
        </div>
        <p className="mt-2 text-xs text-muted-foreground">绿点已发布 · 黄点草稿 · 灰点未翻译</p>
    </div>;
}

/// 编辑器顶栏语言分段切换：已有译文直接跳，缺失的 AI 翻译后跳；新建时选创建语言
function LocaleSegmented({ pt, entry, go, notify, newLocale, setNewLocale }: Json) {
    const [site, setSite] = useState<Json>(null);
    const [siblings, setSiblings] = useState<Json[]>([]);
    const [busy, setBusy] = useState('');
    useEffect(() => { api(apiBase).then(setSite).catch(() => {}); }, []);
    useEffect(() => {
        if (!entry?.slug) return;
        api(`${apiBase}/collections/${pt.slug}/entries?status=all&q=`)
            .then((d) => setSiblings((d.items || []).filter((e: Json) => e.slug === entry.slug)))
            .catch(() => {});
    }, [pt.slug, entry?.slug, entry?.id]);
    const locales: string[] = site?.locales?.length ? site.locales : [];
    if (locales.length < 2) return null;
    const current = entry?.locale || newLocale || site.defaultLocale;
    const pick = async (loc: string) => {
        if (loc === current) return;
        if (!entry) { setNewLocale(loc); return; }
        const sib = siblings.find((e) => e.locale === loc);
        if (sib) { go(`edit:${pt.slug}:${sib.id}`); return; }
        setBusy(loc);
        try {
            const r = await api('/admin-api/v1/i18n/translate', {
                method: 'POST', body: { sourceId: entry.id, targetLocale: loc },
            });
            notify(r.note || '译稿已生成');
            if (r.entry?.id) go(`edit:${pt.slug}:${r.entry.id}`);
        } catch (e: Json) { notify(e.message); } finally { setBusy(''); }
    };
    return <div className="inline-flex items-center rounded-lg border bg-muted/50 p-0.5"
        role="group" aria-label="语言版本">
        {locales.map((loc) => {
            const sib = entry ? siblings.find((e) => e.locale === loc) : null;
            const active = loc === current;
            return <button key={loc} type="button" disabled={busy === loc}
                title={`${localeName(loc)}${entry && !sib && !active ? '（未翻译，点击 AI 翻译）' : ''}`}
                onClick={() => pick(loc)}
                className={`relative rounded-md px-2.5 py-1 text-[13px] font-medium uppercase transition-colors ${active
                    ? 'bg-background text-foreground shadow-sm'
                    : 'text-muted-foreground hover:text-foreground'}`}>
                {busy === loc ? '…' : loc.split('-')[0]}
                {entry && !active && <span className={`absolute right-1 top-1 h-1 w-1 rounded-full ${!sib
                    ? 'bg-muted-foreground/40'
                    : sib.status === 'published' ? 'bg-emerald-500' : 'bg-amber-500'}`} />}
            </button>;
        })}
    </div>;
}

function ContentList({ pt, go, notify }: Json) {
    const [status, setStatus] = useState('all');
    const [localeFilter, setLocaleFilter] = useState('all');
    const [siteLocales, setSiteLocales] = useState<string[]>([]);
    const [q, setQ] = useState('');
    useEffect(() => {
        api(apiBase).then((d) => setSiteLocales(d.locales || [])).catch(() => {});
    }, []);
    const [items, setItems] = useState<Json[]>([]);
    const [counts, setCounts] = useState<Json>({});
    const [sort, setSort] = useState('-updatedAt');
    const [selected, setSelected] = useState<Set<number>>(new Set());
    const [menuId, setMenuId] = useState<number | null>(null);
    const load = useCallback(async () => {
        const params = new URLSearchParams({ status, q, sort });
        const d = await api(`${apiBase}/collections/${pt.slug}/entries?${params}`);
        setItems(d.items || []);
        if (d.counts) setCounts(d.counts);
    }, [pt.slug, status, q, sort]);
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
    const visible = items.filter((e) => localeFilter === 'all' || e.locale === localeFilter);
    return <div className="space-y-4">
        <div className="flex items-center justify-between">
            <div>
                <h1 className="flex items-center gap-2 text-[26px] font-semibold tracking-tight">
                    {pt.pluralName}
                    <Badge variant="secondary">{items.length}</Badge>
                </h1>
                <p className="mt-1 text-sm text-muted-foreground">{pt.instruction || `${pt.slug} · ${pt.fields?.length ?? 0} 个字段`}</p>
            </div>
            <Btn variant="primary" onClick={() => go(`edit:${pt.slug}:new`)}>+ 新建{pt.singularName}</Btn>
        </div>
        <div className="flex flex-wrap items-center gap-2">
            <TabsBar ariaLabel="条目状态" value={status} onChange={setStatus}
                items={[['all', '全部'], ['draft', '草稿'], ['scheduled', '定时'], ['published', '已发布'], ['archived', '已归档'], ['trashed', '回收站']]
                    .map(([v, t]) => ({ value: v, label: counts[v] != null ? `${t} ${counts[v]}` : t }))} />
            <TextInput className="max-w-56" placeholder="搜索…" value={q} onChange={(e) => setQ(e.target.value)} />
            <div className="w-40"><SelectBox ariaLabel="排序" value={sort} onChange={setSort}
                options={[
                    { value: '-updatedAt', label: '最近更新' },
                    { value: 'updatedAt', label: '最早更新' },
                    { value: '-createdAt', label: '最近创建' },
                    { value: 'title', label: '标题 A–Z' },
                    { value: '-title', label: '标题 Z–A' },
                ]} /></div>
            {siteLocales.length > 1 && <div className="w-44"><SelectBox ariaLabel="语言筛选" value={localeFilter}
                onChange={setLocaleFilter}
                options={[{ value: 'all', label: '全部语言' },
                    ...siteLocales.map((l) => ({ value: l, label: `${localeName(l)} ${l}` }))]} /></div>}
            {selected.size > 0 && <>
                <span className="text-sm text-muted-foreground">已选 {selected.size}</span>
                {['publish', 'unpublish', 'archive', 'restore'].map((a) =>
                    <Btn variant="ghost" key={a} className={btn} onClick={() => batch(a)}>{a}</Btn>)}
            </>}
        </div>
        <div className="overflow-auto rounded-xl border bg-card text-card-foreground shadow-sm">
            <table className="w-full text-sm">
                <thead><tr className="border-b text-left ">
                    <th className="p-3"><Check ariaLabel="全选" onChange={(checked: boolean) => setSelected(checked ? new Set(items.map((i) => i.id)) : new Set())} /></th>
                    <th className="p-3">标题</th><th className="p-3">状态</th>
                    <th className="p-3">语言</th><th className="p-3">更新</th><th className="p-3 text-right">操作</th></tr></thead>
                <tbody>
                    {visible.map((e) => <tr key={e.id} className="border-b last:border-0 ">
                        <td className="p-3"><Check ariaLabel="选择条目" checked={selected.has(e.id)} onChange={(checked: boolean) => {
                            const next = new Set(selected);
                            checked ? next.add(e.id) : next.delete(e.id);
                            setSelected(next);
                        }} /></td>
                        <td className="p-3">
                            <button type="button" className="font-medium hover:text-primary hover:underline"
                                onClick={() => go(`edit:${pt.slug}:${e.id}`)}>{e.title}</button>
                            {e.hasUnpublishedChanges && <span className="ml-2 text-xs text-amber-600">未发布修改</span>}
                            <div className="mt-0.5 flex items-center gap-2 text-xs text-muted-foreground">
                                <span className="font-mono">/{e.slug}</span>
                                {siteLocales.length > 1 && <span className="inline-flex items-center gap-1"
                                    title={siteLocales.map((l) => {
                                        const sib = items.find((x) => x.slug === e.slug && x.locale === l);
                                        return `${localeName(l)}：${!sib ? '未翻译' : sib.status === 'published' ? '已发布' : '草稿'}`;
                                    }).join(' · ')}>
                                    {siteLocales.map((l) => {
                                        const sib = items.find((x) => x.slug === e.slug && x.locale === l);
                                        return <span key={l} className={`h-1.5 w-1.5 rounded-full ${!sib
                                            ? 'bg-muted-foreground/30'
                                            : sib.status === 'published' ? 'bg-emerald-500' : 'bg-amber-500'}`} />;
                                    })}
                                </span>}
                            </div>
                        </td>
                        <td className="p-3">{statusBadge(e.status)}</td>
                        <td className="p-3"><Badge variant="secondary">{localeName(e.locale)} · {e.locale}</Badge></td>
                        <td className="p-3 text-muted-foreground" title={fmtTime(e.updatedAt)}>{relTime(e.updatedAt)}</td>
                        <td className="p-3 text-right">
                            <div className="relative inline-flex items-center gap-1">
                                <Btn onClick={() => go(`edit:${pt.slug}:${e.id}`)}>编辑</Btn>
                                <Btn aria-label="更多操作" onClick={() => setMenuId(menuId === e.id ? null : e.id)}>···</Btn>
                                {menuId === e.id && <>
                                    <button type="button" aria-label="关闭菜单"
                                        className="fixed inset-0 z-10 cursor-default"
                                        onClick={() => setMenuId(null)} />
                                    <div className="absolute right-0 top-full z-20 mt-1 w-36 rounded-lg border bg-popover p-1 text-left shadow-md">
                                        {e.status !== 'published' && e.status !== 'trashed' &&
                                            <button type="button" className="block w-full rounded px-2.5 py-1.5 text-sm hover:bg-muted"
                                                onClick={() => { setMenuId(null); act(e.id, 'publish'); }}>发布</button>}
                                        {e.status === 'published' &&
                                            <button type="button" className="block w-full rounded px-2.5 py-1.5 text-sm hover:bg-muted"
                                                onClick={() => { setMenuId(null); act(e.id, 'unpublish'); }}>下线</button>}
                                        {e.status === 'trashed'
                                            ? <>
                                                <button type="button" className="block w-full rounded px-2.5 py-1.5 text-sm hover:bg-muted"
                                                    onClick={() => { setMenuId(null); act(e.id, 'restore'); }}>恢复</button>
                                                <button type="button" className="block w-full rounded px-2.5 py-1.5 text-sm text-destructive hover:bg-muted"
                                                    onClick={() => { setMenuId(null); act(e.id, 'purge'); }}>永久删除</button>
                                            </>
                                            : <button type="button" className="block w-full rounded px-2.5 py-1.5 text-sm text-destructive hover:bg-muted"
                                                onClick={() => { setMenuId(null); act(e.id, 'trash'); }}>移入回收站</button>}
                                    </div>
                                </>}
                            </div>
                        </td>
                    </tr>)}
                    {!visible.length && <tr><td colSpan={8} className="p-6 text-center text-muted-foreground">{q ? `没有匹配「${q}」的内容` : status === 'trashed' ? '回收站是空的' : '暂无内容'}</td></tr>}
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
    const [newLocale, setNewLocale] = useState('');
    const [scheduleAt, setScheduleAt] = useState('');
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
                e = await api(`${apiBase}/collections/${pt.slug}/entries`, { method: 'POST', body: { data, slug: slug || undefined, locale: newLocale || undefined } });
                if (then) e = await api(`${apiBase}/collections/${pt.slug}/entries/${e.id}/${then}`, { method: 'POST', body: {} });
                go(`edit:${pt.slug}:${e.id}`);
            } else {
                e = await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}`,
                    { method: 'PATCH', body: { data, slug, message, expectedVersion: entry?.version } });
                if (then) e = await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}/${then}`,
                    { method: 'POST', body: then === 'schedule' ? { scheduledAt: scheduleAt ? Math.floor(new Date(scheduleAt).getTime() / 1000) : Math.floor(Date.now() / 1000) + 3600 } : {} });
            }
            setEntry(e); setData(e.draftData || data);
            notify(then === 'publish' ? '已发布' : then === 'schedule' ? `已定时（${scheduleAt ? new Date(scheduleAt).toLocaleString() : '1 小时后'}）` : '草稿已保存');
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
    const dirty = entry ? JSON.stringify(data) !== JSON.stringify(entry.draftData || {}) : false;
    const entryTitle = data.title || data.name || entry?.title || (isNew ? `新建${pt.singularName}` : pt.singularName);
    return <div className="space-y-4">
        <div className="sticky top-0 z-10 -mx-1 flex flex-wrap items-center gap-3 border-b bg-background/90 px-1 py-3 backdrop-blur">
            <nav className="flex min-w-0 items-center gap-1.5 text-sm text-muted-foreground">
                {!isSingleton && <>
                    <button type="button" className="hover:text-foreground"
                        onClick={() => go(`content:${pt.slug}`)}>内容</button>
                    <span>/</span>
                    <button type="button" className="hover:text-foreground"
                        onClick={() => go(`content:${pt.slug}`)}>{pt.pluralName}</button>
                    <span>/</span>
                </>}
                <span className="max-w-64 truncate font-medium text-foreground">{entryTitle}</span>
            </nav>
            {entry && statusBadge(entry.status || 'draft')}
            {dirty && <span className="inline-flex items-center gap-1 text-xs text-amber-600">
                <span className="h-1.5 w-1.5 rounded-full bg-amber-500" />未保存</span>}
            <div className="ml-auto flex items-center gap-2">
                {!isSingleton && <LocaleSegmented pt={pt} entry={isNew ? null : entry}
                    go={go} notify={notify} newLocale={newLocale} setNewLocale={setNewLocale} />}
                <Btn onClick={() => save()}>保存草稿</Btn>
                <Btn variant="primary" onClick={() => save('publish')}>
                    {entry?.status === 'published' ? '重新发布' : '发布'}</Btn>
            </div>
        </div>
        <div className="grid gap-4 lg:grid-cols-[1fr_300px]">
            <div className={`${card} space-y-4`}>
                {(pt.fields || []).map((f: Json) => (
                    <FieldEditor key={f.key} field={f} value={data[f.key]} components={components} postType={pt.slug}
                        entryId={isNew ? null : entryId}
                        onChange={(v: Json) => setData({ ...data, [f.key]: v })} />
                ))}
                {!isSingleton && !isNew && <SeoFields data={data} setData={setData}
                    entryId={entryId} notify={notify} reload={load} />}
                {!isSingleton && <div><label className={label}>Slug</label>
                    <TextInput  value={slug} onChange={(e) => setSlug(e.target.value)} placeholder="留空自动生成" /></div>}
                <div><label className={label}>修订说明</label>
                    <TextInput  value={message} onChange={(e) => setMessage(e.target.value)} placeholder="本次修改说明（进版本历史）" /></div>
            </div>
            <div className="space-y-4">
                {!isSingleton && !isNew && entry &&
                    <LocaleSwitcher pt={pt} entry={entry} go={go} notify={notify} />}
                <div className={card}>
                    <h3 className="mb-3 font-semibold">发布</h3>
                    {entry && <dl className="mb-4 space-y-2 text-sm">
                        {[['状态', statusBadge(entry.status || 'draft')],
                            ['版本', `v${entry.version ?? 0}`],
                            ['更新', <span title={fmtTime(entry.updatedAt)}>{relTime(entry.updatedAt)}</span>],
                            ['发布', entry.publishedAt
                                ? <span title={fmtTime(entry.publishedAt)}>{relTime(entry.publishedAt)}</span> : '—'],
                            ...(entry.scheduledAt ? [['定时', fmtTime(entry.scheduledAt)]] : []),
                            ['ETag', <span className="font-mono text-xs">{entry.etag}</span>],
                        ].map(([k, v]: Json) => <div key={k} className="flex items-center justify-between gap-3">
                            <dt className="text-muted-foreground">{k}</dt><dd className="font-medium">{v}</dd>
                        </div>)}
                        {entry.hasUnpublishedChanges &&
                            <div className="rounded-lg bg-amber-50 px-3 py-2 text-amber-700 dark:bg-amber-950 dark:text-amber-300">
                                有未发布修改，重新发布后生效</div>}
                    </dl>}
                    {!isSingleton && <div className="space-y-2">
                        <label className={label}>定时发布</label>
                        <div className="flex gap-2">
                            <input type="datetime-local" aria-label="定时发布时间" value={scheduleAt}
                                onChange={(e) => setScheduleAt(e.target.value)}
                                className="h-9 min-w-0 flex-1 rounded-md border bg-background px-2 text-sm" />
                            <Btn onClick={() => save('schedule')}>定时</Btn>
                        </div>
                        {!isNew && <div className="divide-y pt-1">
                            {[['生成预览链接', preview],
                                ['版本历史', loadVersions],
                                ['下线', () => transition('unpublish')],
                                ['归档', () => transition('archive')],
                            ].map(([t, fn]: Json) => <button key={t} type="button" onClick={fn}
                                className="flex w-full items-center justify-between py-2 text-left text-sm hover:text-primary">
                                {t}<span className="text-muted-foreground">→</span></button>)}
                            <button type="button" onClick={async () => {
                                if (!confirm('移入回收站？')) return;
                                await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}`, { method: 'DELETE' });
                                notify('已移入回收站'); go(`content:${pt.slug}`);
                            }} className="flex w-full items-center justify-between py-2 text-left text-sm text-red-600">
                                移入回收站<span>→</span></button>
                        </div>}
                    </div>}
                </div>
                {entry?.publishedData && <div className={card}>
                    <h3 className="mb-2 font-semibold">草稿 vs 线上
                        {(() => { const n = Object.keys({ ...entry.publishedData, ...data })
                            .filter((k) => JSON.stringify(entry.publishedData[k]) !== JSON.stringify(data[k])).length;
                            return n > 0 ? <Badge variant="secondary" className="ml-2">{n} 处不同</Badge> : null; })()}
                    </h3>
                    <ul className="space-y-1 text-xs">
                        {Object.keys({ ...entry.publishedData, ...data }).filter((k) =>
                            JSON.stringify(entry.publishedData[k]) !== JSON.stringify(data[k]))
                            .map((k) => <li key={k}><span className="font-medium">{k}</span>：
                                <span className="text-red-500 line-through">{String(entry.publishedData[k] ?? '∅')}</span> →
                                <span className="text-emerald-600">{String(data[k] ?? '∅')}</span></li>)}
                        {JSON.stringify(entry.publishedData) === JSON.stringify(data) &&
                            <li className="text-muted-foreground">与线上一致</li>}
                    </ul>
                </div>}
            </div>
        </div>
        {showVersions && <div className={card}>
            <div className="mb-3 flex justify-between"><h3 className="font-semibold">版本历史</h3>
                <Btn onClick={() => setShowVersions(false)}>关闭</Btn></div>
            <ul className="space-y-2 text-sm">
                {versions.map((v: Json) => <li key={v.version} className="flex items-center justify-between border-b pb-2 ">
                    <span>v{v.version} · {v.message} · {v.actor} · {fmtTime(v.at)}</span>
                    <Btn onClick={async () => {
                        const e = await api(`${apiBase}/collections/${pt.slug}/entries/${entryId}/versions/${v.version}/restore`,
                            { method: 'POST', body: {} });
                        setEntry(e); setData(e.draftData); notify(`已恢复到 v${v.version}`);
                    }}>恢复</Btn>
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
    const srcOf = (m: Json) => m.url || m.dataUrl || '';
    return <div className="space-y-4">
        <div className="flex items-center justify-between">
            <h1 className="flex items-center gap-2 text-[26px] font-semibold tracking-tight">
                媒体库 <Badge variant="secondary">{items.length}</Badge>
            </h1>
            <label className={`${primary} cursor-pointer`}>上传文件
                <input type="file" multiple className="hidden" onChange={(e) => e.target.files && upload(e.target.files)} /></label>
        </div>
        <div className="flex flex-wrap items-center gap-2">
            <div className="inline-flex items-center rounded-lg border bg-muted/50 p-0.5" role="group" aria-label="媒体类型">
                {[['', '全部'], ['image', '图片'], ['audio', '音频'], ['video', '视频'], ['file', '文件']]
                    .map(([v, t]) => <button key={v} type="button" onClick={() => setKind(v)}
                        className={`rounded-md px-3 py-1 text-[13px] font-medium transition-colors ${kind === v
                            ? 'bg-background text-foreground shadow-sm'
                            : 'text-muted-foreground hover:text-foreground'}`}>{t}</button>)}
            </div>
            <TextInput className="max-w-56" placeholder="搜索文件名/alt" value={q} onChange={(e) => setQ(e.target.value)} />
            <Btn onClick={async () => {
                const url = prompt('远程媒体 URL（登记元数据）');
                if (!url) return;
                await api(`${apiBase}/media`, { method: 'POST', body: {
                    filename: url.split('/').pop(), mimeType: 'image/jpeg', url, alt: '' } });
                load();
            }}>URL 导入</Btn>
        </div>
        <div className="grid gap-4 lg:grid-cols-[1fr_320px]">
            <div>
                <label className="mb-3 flex cursor-pointer items-center justify-center rounded-xl border border-dashed px-4 py-5 text-sm text-muted-foreground transition-colors hover:border-primary/50 hover:text-foreground"
                    onDragOver={(e) => e.preventDefault()}
                    onDrop={(e) => { e.preventDefault(); if (e.dataTransfer.files.length) upload(e.dataTransfer.files); }}>
                    拖拽文件到这里上传，或点击选择
                    <input type="file" multiple className="hidden" onChange={(e) => e.target.files && upload(e.target.files)} />
                </label>
                {items.length ? <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4">
                    {items.map((m) => <button type="button" key={m.id} onClick={() => setSelected(m)}
                        className={`group overflow-hidden rounded-xl border bg-card text-left shadow-sm transition-all hover:shadow-md ${selected?.id === m.id ? 'ring-2 ring-primary' : ''}`}>
                        <div className="relative aspect-[4/3] overflow-hidden bg-muted">
                            {srcOf(m) && m.kind === 'image'
                                ? <img src={srcOf(m)} alt={m.alt || m.filename} loading="lazy"
                                    className="h-full w-full object-cover transition-transform group-hover:scale-[1.03]" />
                                : <div className="flex h-full items-center justify-center text-4xl">
                                    {m.kind === 'video' ? '🎬' : m.kind === 'audio' ? '🎵' : m.kind === 'image' ? '🖼' : '📄'}</div>}
                            {!m.alt && m.kind === 'image' &&
                                <span className="absolute left-2 top-2 rounded-full bg-amber-500/90 px-2 py-0.5 text-[11px] font-medium text-white">缺 Alt</span>}
                        </div>
                        <div className="space-y-0.5 px-3 py-2.5">
                            <div className="truncate text-sm font-medium" title={m.filename}>{m.filename}</div>
                            <div className="flex items-center justify-between text-xs text-muted-foreground">
                                <span>{m.kind}{m.width ? ` · ${m.width}×${m.height}` : ''}</span>
                                <span>{(m.byteSize / 1024).toFixed(1)} KB</span>
                            </div>
                        </div>
                    </button>)}
                </div> : <div className="rounded-xl border bg-card px-4 py-16 text-center text-muted-foreground">
                    {q ? `没有匹配「${q}」的媒体` : '暂无媒体，拖拽文件到上方上传'}
                </div>}
            </div>
            {selected && <div className={`${card} h-fit space-y-3`}>
                <h3 className="font-semibold">{selected.filename}</h3>
                {(selected.url || selected.dataUrl) && selected.kind === 'image' &&
                    <img src={selected.url || selected.dataUrl} alt={selected.alt} className="w-full cursor-crosshair rounded"
                        title="点击设置焦点"
                        onClick={async (e) => {
                            const rect = (e.target as HTMLImageElement).getBoundingClientRect();
                            const focalPoint = { x: (e.clientX - rect.left) / rect.width, y: (e.clientY - rect.top) / rect.height };
                            const m = await api(`${apiBase}/media/${selected.id}`, { method: 'PATCH', body: { focalPoint } });
                            setSelected(m); notify('焦点已更新');
                        }} />}
                <div className="text-xs text-muted-foreground">SHA-256 {String(selected.sha256).slice(0, 16)}… · {fmtTime(selected.createdAt)} · {selected.createdBy}</div>
                {['alt', 'caption', 'title', 'credit'].map((k) => (
                    <div key={k}><label className={label}>{k}</label>
                        <TextInput  value={selected[k] || ''}
                            onChange={(e) => setSelected({ ...selected, [k]: e.target.value })} /></div>
                ))}
                <div className="flex gap-2">
                    <Btn variant="primary" onClick={async () => {
                        const m = await api(`${apiBase}/media/${selected.id}`, { method: 'PATCH', body: selected });
                        setSelected(m); notify('已保存'); load();
                    }}>保存</Btn>
                    <Btn variant="danger" onClick={async () => {
                        try { await api(`${apiBase}/media/${selected.id}`, { method: 'DELETE' }); }
                        catch (e: Json) {
                            if (!confirm(`${e.message}。强制删除？`)) return;
                            await api(`${apiBase}/media/${selected.id}?force=true`, { method: 'DELETE' });
                        }
                        setSelected(null); load(); notify('已删除');
                    }}>删除</Btn>
                </div>
            </div>}
        </div>
    </div>;
}

let compositionCache: Json = null;
async function loadComposition() {
    if (!compositionCache) {
        try { compositionCache = await (await fetch('/api/composition')).json(); } catch { compositionCache = {}; }
    }
    return compositionCache;
}

const FIELD_TYPES = ['string', 'text', 'slug', 'rich_html', 'number', 'boolean', 'date', 'datetime',
    'time', 'url', 'select', 'reference', 'image', 'audio', 'video', 'file', 'object', 'list', 'json'];

const FIELD_TYPE_LABEL: Json = {
    string: '短文本', text: '长文本', slug: 'Slug', rich_html: '富文本', number: '数字',
    boolean: '布尔', date: '日期', datetime: '日期时间', time: '时间', url: '链接',
    select: '下拉选择', reference: '引用', image: '图片', audio: '音频', video: '视频',
    file: '文件', object: '对象', list: '列表', json: 'JSON',
};
const FIELD_TYPE_GLYPH: Json = {
    string: 'T', text: '≡', slug: '/', rich_html: '¶', number: '#', boolean: '◉',
    date: '▦', datetime: '▦', time: '◷', url: '↗', select: '▾', reference: '⇄',
    image: '▣', audio: '♪', video: '▶', file: '▤', object: '{}', list: '☰', json: '{}',
};

function FieldsBuilder({ fields, setFields }: Json) {
    const [pluginTypes, setPluginTypes] = useState<Json[]>([]);
    const [open, setOpen] = useState<number | null>(null);
    useEffect(() => { loadComposition().then((c) => setPluginTypes(c.fieldTypes || [])); }, []);
    const update = (i: number, patch: Json) => {
        const next = [...fields]; next[i] = { ...next[i], ...patch }; setFields(next);
    };
    const move = (i: number, dir: number) => {
        const next = [...fields];
        const j = i + dir;
        if (j < 0 || j >= next.length) return;
        [next[i], next[j]] = [next[j], next[i]];
        setFields(next); setOpen(j);
    };
    const typeLabel = (t: string) => FIELD_TYPE_LABEL[t]
        || pluginTypes.find((x: Json) => x.key === t)?.label || t;
    return <div>
        <div className="overflow-hidden rounded-xl border bg-card shadow-sm">
            {fields.length === 0 && <div className="px-4 py-12 text-center text-sm text-muted-foreground">
                还没有字段，点下方「添加字段」开始建模</div>}
            {fields.map((f: Json, i: number) => (
                <div key={i} className={i > 0 ? 'border-t' : ''}>
                    <button type="button" aria-expanded={open === i}
                        onClick={() => setOpen(open === i ? null : i)}
                        className="flex w-full items-center gap-3 px-4 py-3 text-left transition-colors hover:bg-muted/40">
                        <span className="flex size-8 shrink-0 items-center justify-center rounded-lg border bg-muted/40 text-sm text-muted-foreground">
                            {FIELD_TYPE_GLYPH[f.type] || 'T'}</span>
                        <span className="min-w-0 flex-1">
                            <span className="flex flex-wrap items-center gap-2">
                                <span className="font-medium">{f.label || f.key}</span>
                                <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-xs text-muted-foreground">{f.key}</code>
                                {f.required && <span className={badge}>必填</span>}
                                {f.unique && <span className={badge}>唯一</span>}
                                {f.aiWritable === false && <span className={badge}>AI 不可写</span>}
                                {f.type === 'reference' && (f.constraints?.targets || []).length > 0 &&
                                    <span className="text-xs text-muted-foreground">→ {(f.constraints.targets).join(', ')}</span>}
                                {f.type === 'object' && f.constraints?.componentRef &&
                                    <span className="text-xs text-muted-foreground">→ {f.constraints.componentRef}</span>}
                            </span>
                            {f.instruction && open !== i &&
                                <span className="mt-0.5 block truncate text-xs text-muted-foreground">{f.instruction}</span>}
                        </span>
                        <span className="shrink-0 text-sm text-muted-foreground">{typeLabel(f.type)}</span>
                        <span className={`shrink-0 text-muted-foreground transition-transform ${open === i ? 'rotate-180' : ''}`}>▾</span>
                    </button>
                    {open === i && <div className="space-y-3 border-t bg-muted/20 px-4 py-4">
                        <div className="flex flex-wrap items-center gap-2">
                            <div><label className={label}>Key</label>
                                <TextInput className="max-w-40 font-mono" value={f.key} placeholder="key"
                                    onChange={(e) => update(i, { key: e.target.value })} /></div>
                            <div><label className={label}>标签</label>
                                <TextInput className="max-w-40" value={f.label} placeholder="标签"
                                    onChange={(e) => update(i, { label: e.target.value })} /></div>
                            <div><label className={label}>类型</label>
                                <SelectBox ariaLabel="字段类型" className="max-w-40" value={f.type}
                                    onChange={(v: string) => update(i, { type: v })}
                                    options={[...FIELD_TYPES.map((t) => ({ value: t, label: `${FIELD_TYPE_LABEL[t]} ${t}` })),
                                        ...pluginTypes.map((t: Json) => ({ value: t.key, label: `${t.label}（插件）` }))]} /></div>
                            <span className="ml-auto flex gap-1 self-end">
                                <Btn aria-label="上移字段" onClick={() => move(i, -1)}>↑</Btn>
                                <Btn aria-label="下移字段" onClick={() => move(i, 1)}>↓</Btn>
                                <Btn variant="danger" onClick={() => {
                                    setFields(fields.filter((_: Json, j: number) => j !== i)); setOpen(null);
                                }}>删除字段</Btn>
                            </span>
                        </div>
                        <div className="flex flex-wrap gap-5 text-sm">
                            <label className="flex items-center gap-1.5"><Check ariaLabel="必填" checked={!!f.required} onChange={(checked: boolean) => update(i, { required: checked })} />必填</label>
                            <label className="flex items-center gap-1.5"><Check ariaLabel="唯一" checked={!!f.unique} onChange={(checked: boolean) => update(i, { unique: checked })} />唯一</label>
                            <label className="flex items-center gap-1.5"><Check ariaLabel="AI 可写" checked={f.aiWritable !== false} onChange={(checked: boolean) => update(i, { aiWritable: checked })} />AI 可写</label>
                        </div>
                        <div><label className={label}>AI instruction（给 agent 的填写指引）</label>
                            <TextInput value={f.instruction || ''} placeholder="例如：产品标题，含型号，不超过 60 字"
                                onChange={(e) => update(i, { instruction: e.target.value })} /></div>
                        {f.type === 'select' && <div><label className={label}>选项（逗号分隔）</label>
                            <TextInput
                                value={(f.constraints?.options || []).map((o: Json) => o.value).join(',')}
                                placeholder="选项（逗号分隔）"
                                onChange={(e) => update(i, { constraints: { ...f.constraints,
                                    options: e.target.value.split(',').filter(Boolean).map((v: string) => ({ value: v.trim(), label: v.trim(), instruction: '' })) } })} /></div>}
                        {f.type === 'object' && <div><label className={label}>组件 slug</label>
                            <TextInput
                                value={f.constraints?.componentRef || ''} placeholder="组件 slug（如 seo）"
                                onChange={(e) => update(i, { constraints: { ...f.constraints, componentRef: e.target.value } })} /></div>}
                        {f.type === 'reference' && <div><label className={label}>引用目标类型（逗号分隔）</label>
                            <TextInput
                                value={(f.constraints?.targets || []).join(',')} placeholder="引用目标类型（逗号分隔）"
                                onChange={(e) => update(i, { constraints: { ...f.constraints,
                                    targets: e.target.value.split(',').map((x: string) => x.trim()).filter(Boolean) } })} /></div>}
                    </div>}
                </div>
            ))}
        </div>
        <button type="button" onClick={() => {
            setFields([...fields, { key: `field_${fields.length + 1}`, label: '新字段', type: 'string',
                required: false, instruction: '', aiWritable: true, constraints: {} }]);
            setOpen(fields.length);
        }} className="mt-3 flex w-full items-center justify-center rounded-xl border border-dashed px-4 py-3 text-sm font-medium text-muted-foreground transition-colors hover:border-primary/50 hover:text-foreground">
            + 添加字段</button>
    </div>;
}

function SchemaStudio({ schema, reload, notify }: Json) {
    const [tab, setTab] = useState<'models' | 'components'>('models');
    const [sub, setSub] = useState<'fields' | 'settings' | 'ai'>('fields');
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
    const pick = (it: Json) => { setEditing({ ...it }); setSub('fields'); };
    const fieldCount = editing?.fields?.length || 0;
    const missingInstruction = (editing?.fields || []).filter((f: Json) => !f.instruction).length;
    return <div className="space-y-4">
        <div className="flex items-center justify-between">
            <h1 className="text-[26px] font-semibold tracking-tight">内容模型</h1>
            <Btn variant="primary" onClick={() => { setSub('fields'); setEditing(isComponent
                ? { _new: true, slug: '', label: '', instruction: '', fields: [] }
                : { _new: true, slug: '', singularName: '', pluralName: '', kind: 'collection',
                    instruction: '', displayField: 'title', slugSourceField: 'title', urlTemplate: '',
                    capabilities: { draft: true, publish: true, schedule: true, delete: true, localize: true },
                    fields: [{ key: 'title', label: '标题', type: 'string', required: true, instruction: '', aiWritable: true, constraints: {} }] }); }}>
                + 新建{isComponent ? '组件' : '模型'}</Btn>
        </div>
        <div className="flex gap-2">
            <TabsBar ariaLabel="Schema 类型" value={tab}
                onChange={(v: string) => { setTab(v as 'models' | 'components'); setEditing(null); }}
                items={[{ value: 'models', label: '内容模型' }, { value: 'components', label: '块组件' }]} />
            {schema?.instructionCoverage && <span className="self-center text-sm text-muted-foreground">
                instruction 覆盖率 {Math.round(schema.instructionCoverage.ratio * 100)}%</span>}
        </div>
        <div className="grid items-start gap-4 lg:grid-cols-[280px_1fr]">
            <div className="overflow-hidden rounded-xl border bg-card shadow-sm">
                {items.map((it: Json, idx: number) => (
                    <button type="button" key={it.slug} onClick={() => pick(it)}
                        className={`flex w-full items-center gap-3 px-4 py-3 text-left transition-colors hover:bg-muted/40 ${idx > 0 ? 'border-t' : ''} ${editing?.slug === it.slug && !editing?._new ? 'bg-muted/60' : ''}`}>
                        <span className="min-w-0 flex-1">
                            <span className="block truncate font-medium">{it.pluralName || it.label}</span>
                            <span className="block truncate font-mono text-xs text-muted-foreground">{it.slug}</span>
                        </span>
                        <span className="shrink-0 text-xs text-muted-foreground">{it.fields?.length || 0} 字段</span>
                        {!isComponent && <span className={badge}>{it.kind === 'singleton' ? '单例' : '集合'}</span>}
                    </button>))}
                {items.length === 0 && <div className="px-4 py-10 text-center text-sm text-muted-foreground">
                    暂无{isComponent ? '组件' : '模型'}</div>}
            </div>
            {editing ? <div className="space-y-4">
                <div className="flex flex-wrap items-center gap-3">
                    <h2 className="text-xl font-semibold tracking-tight">
                        {editing.pluralName || editing.label || (editing._new ? '新建模型' : editing.slug)}</h2>
                    {editing.slug && <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-xs text-muted-foreground">{editing.slug}</code>}
                    {editing._new && <span className={badge}>未保存</span>}
                    <span className="ml-auto flex gap-2">
                        {!editing._new && <Btn variant="danger" onClick={async () => {
                            if (!confirm('删除该模型？条目不会自动删除')) return;
                            await api(`${apiBase}/${isComponent ? 'components' : 'post-types'}/${editing.slug}`, { method: 'DELETE' });
                            setEditing(null); reload(); notify('已删除');
                        }}>删除</Btn>}
                        <Btn variant="primary" onClick={save}>保存模型</Btn>
                    </span>
                </div>
                <div className="flex gap-5 border-b" role="tablist" aria-label="模型编辑">
                    {([['fields', `字段 ${fieldCount}`], ['settings', '设置'], ['ai', 'AI 指引']] as const).map(([v, t]) => (
                        <button key={v} type="button" role="tab" aria-selected={sub === v}
                            onClick={() => setSub(v)}
                            className={`-mb-px border-b-2 px-0.5 pb-2 text-sm font-medium transition-colors ${sub === v
                                ? 'border-foreground text-foreground'
                                : 'border-transparent text-muted-foreground hover:text-foreground'}`}>{t}</button>))}
                </div>
                {sub === 'fields' && <FieldsBuilder fields={editing.fields || []}
                    setFields={(fields: Json) => setEditing({ ...editing, fields })} />}
                {sub === 'settings' && <div className={`${card} grid gap-3 md:grid-cols-3`}>
                    <div><label className={label}>Slug</label>
                        <TextInput className="font-mono" value={editing.slug} disabled={!editing._new}
                            onChange={(e) => setEditing({ ...editing, slug: e.target.value })} /></div>
                    {isComponent
                        ? <div><label className={label}>标签</label>
                            <TextInput value={editing.label}
                                onChange={(e) => setEditing({ ...editing, label: e.target.value })} /></div>
                        : <>
                            <div><label className={label}>单数名</label>
                                <TextInput value={editing.singularName}
                                    onChange={(e) => setEditing({ ...editing, singularName: e.target.value })} /></div>
                            <div><label className={label}>复数名</label>
                                <TextInput value={editing.pluralName}
                                    onChange={(e) => setEditing({ ...editing, pluralName: e.target.value })} /></div>
                            <div><label className={label}>类型</label>
                                <SelectBox ariaLabel="模型类型" value={editing.kind}
                                    onChange={(v: string) => setEditing({ ...editing, kind: v })}
                                    options={[{ value: 'collection', label: 'collection 集合' },
                                              { value: 'singleton', label: 'singleton 单例' }]} /></div>
                            <div><label className={label}>URL 模板</label>
                                <TextInput value={editing.urlTemplate || ''} placeholder="/blog/{slug}"
                                    onChange={(e) => setEditing({ ...editing, urlTemplate: e.target.value })} /></div>
                            <div><label className={label}>显示字段</label>
                                <TextInput value={editing.displayField || ''}
                                    onChange={(e) => setEditing({ ...editing, displayField: e.target.value })} /></div>
                        </>}
                </div>}
                {sub === 'ai' && <div className={`${card} space-y-3`}>
                    <div><label className={label}>Instruction（给 AI 的模型说明）</label>
                        <TextArea rows={3} value={editing.instruction || ''}
                            placeholder="这个模型装什么、写作口径、禁用词…AI / MCP 写入时会读到"
                            onChange={(e) => setEditing({ ...editing, instruction: e.target.value })} /></div>
                    <p className="text-sm text-muted-foreground">
                        {fieldCount === 0 ? '暂无字段。'
                            : missingInstruction === 0
                                ? `全部 ${fieldCount} 个字段都有 instruction，AI 写入时指引完整。`
                                : `${fieldCount} 个字段中 ${missingInstruction} 个还没有 instruction——在「字段」页展开对应字段补上，AI 生成质量会明显更好。`}
                    </p>
                </div>}
            </div> : <div className="rounded-xl border bg-card px-4 py-16 text-center text-muted-foreground shadow-sm">
                左侧选择模型编辑，或新建。</div>}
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
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">团队
                <Badge variant="secondary" className="ml-2 align-middle">{users.length} 名成员</Badge></h1>
            <p className="mt-1 text-sm text-muted-foreground">
                角色决定权限：owner 全部 · admin 管理 · editor 编辑发布 · writer 写草稿 · viewer 只读</p>
        </div>
        <div className="overflow-auto rounded-xl border bg-card text-card-foreground shadow-sm">
            <table className="w-full text-sm"><thead><tr className="border-b text-left ">
                <th className="p-3">成员</th><th className="p-3">角色</th><th className="p-3">状态</th>
                <th className="p-3">加入</th><th className="p-3">操作</th></tr></thead>
                <tbody>{users.map((u) => <tr key={u.id} className="border-b last:border-0 ">
                    <td className="p-3"><div className="flex items-center gap-2.5">
                        <span className="flex size-8 shrink-0 items-center justify-center rounded-full bg-primary/10 text-xs font-semibold uppercase text-primary">
                            {String(u.displayName || u.email || '?').slice(0, 2)}</span>
                        <div><div className="font-medium">{u.displayName || u.email}</div>
                        <div className="text-xs text-muted-foreground">{u.email}</div></div></div></td>
                    <td className="p-3"><SelectBox ariaLabel="用户角色" value={u.role}
                        onChange={async (v: string) => {
                            await api(`/admin-api/v1/users/${u.id}/role`, { method: 'PATCH', body: { role: v } });
                            notify('角色已更新'); load();
                        }}
                        options={['owner', 'admin', 'editor', 'writer', 'viewer'].map((r) => ({ value: r, label: r }))} /></td>
                    <td className="p-3">{u.status === 'active'
                        ? <span className="inline-flex items-center gap-1.5 text-sm">
                            <span className="h-1.5 w-1.5 rounded-full bg-emerald-500" />活跃</span>
                        : <Badge variant="secondary">{u.status}</Badge>}</td>
                    <td className="p-3 text-muted-foreground" title={fmtTime(u.createdAt)}>{relTime(u.createdAt)}</td>
                    <td className="p-3"><div className="flex gap-1">
                        <Btn onClick={async () => {
                            await api(`/admin-api/v1/users/${u.id}/revoke-sessions`, { method: 'POST', body: {} });
                            notify('已登出全部设备');
                        }}>登出全部</Btn>
                        <Btn onClick={async () => {
                            const r = await api(`/admin-api/v1/users/${u.id}/send-password-reset`, { method: 'POST', body: {} });
                            prompt('密码重置 token（本地模式）', r.devResetToken);
                        }}>重置密码</Btn>
                    </div></td>
                </tr>)}</tbody></table>
        </div>
        <div className={card}>
            <h2 className="mb-3 font-semibold">邀请成员</h2>
            <div className="flex flex-wrap gap-2">
                <TextInput className="max-w-64" placeholder="邮箱" value={email} onChange={(e) => setEmail(e.target.value)} />
                <SelectBox ariaLabel="邀请角色" className="max-w-36" value={role}
                    onChange={(v: string) => setRole(v)}
                    options={['admin', 'editor', 'writer', 'viewer'].map((r) => ({ value: r, label: r }))} />
                <Btn variant="primary" onClick={async () => {
                    try {
                        const r = await api('/admin-api/v1/invitations', { method: 'POST', body: { email, role } });
                        prompt('邀请链接（发给对方）', `${location.origin}${r.acceptUrl}`);
                        setEmail(''); load();
                    } catch (e: Json) { notify(e.message); }
                }}>生成邀请</Btn>
            </div>
            <ul className="mt-3 space-y-1 text-sm">
                {invites.map((i: Json) => <li key={i.id} className="flex justify-between">
                    <span>{i.email} · {i.role} · {i.acceptedAt ? '已接受' : `过期 ${fmtTime(i.expiresAt)}`}</span>
                    {!i.acceptedAt && <Btn onClick={async () => {
                        await api(`/admin-api/v1/invitations/${i.id}`, { method: 'DELETE' }); load();
                    }}>撤销</Btn>}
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
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">{agentMode ? 'AI Agents' : 'API Keys'}
                <Badge variant="secondary" className="ml-2 align-middle">{keys.length} 个 Key</Badge></h1>
            <p className="mt-1 text-sm text-muted-foreground">
                {agentMode ? '给 AI Agent 发受限 Key：写草稿或可发布，配合变更审核与写入熔断。'
                    : '给外部系统发受限 Key：预设决定权限范围，带速率与日配额。'}</p>
        </div>
        {agentMode && site && <div className={card}>
            <div className="flex items-center justify-between">
                <div><div className="font-semibold">Agent 写入熔断</div>
                    <div className="text-sm text-muted-foreground">暂停后所有 agent/API key 写操作被拒绝（423）</div></div>
                <Btn variant={site.agentWritesPaused  ? 'primary' : 'danger'} onClick={async () => {
                    await api(`${apiBase}/agent-writes/${site.agentWritesPaused ? 'resume' : 'pause'}`,
                        { method: 'POST', body: {} });
                    notify(site.agentWritesPaused ? '已恢复 agent 写入' : '已暂停 agent 写入'); load();
                }}>{site.agentWritesPaused ? '恢复写入' : '暂停写入'}</Btn>
            </div>
            <div className="mt-3 space-y-1 text-sm text-muted-foreground">
                <div>发现清单：<a className="text-primary" href="/.well-known/agent-cms.json" target="_blank">/.well-known/agent-cms.json</a></div>
                <div>Agent 提示词：<a className="text-primary" href="/agent/v1/prompt" target="_blank">/agent/v1/prompt</a>（需 API key）</div>
                <div>MCP 端点：POST /mcp（Bearer API key）</div>
            </div>
            <Btn className="mt-3" onClick={async () => {
                const r = await fetch('/mcp', { method: 'POST',
                    headers: { 'content-type': 'application/json', authorization: 'Bearer demo-read' },
                    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/list' }) });
                const j = await r.json();
                setMcpResult((j.result?.tools || []).map((t: Json) => t.name).join(', '));
            }}>在线测试 MCP tools/list</Btn>
            {mcpResult && <div className="mt-2 break-all rounded bg-muted/50 p-2 text-xs ">{mcpResult}</div>}
        </div>}
        <div className={card}>
            <h2 className="mb-3 font-semibold">新建 Key</h2>
            <div className="flex flex-wrap gap-2">
                <TextInput className="max-w-56" placeholder="名称" value={name} onChange={(e) => setName(e.target.value)} />
                <SelectBox ariaLabel="API Key 预设" className="max-w-52" value={preset}
                    onChange={(v: string) => setPreset(v)}
                    options={[
                        { value: 'public_read', label: 'public_read（只读投递）' },
                        { value: 'agent_drafter', label: 'agent_drafter（写草稿）' },
                        { value: 'agent_publisher', label: 'agent_publisher（可发布）' },
                        { value: 'schema_admin', label: 'schema_admin（全权限）' },
                    ]} />
                <Btn variant="primary" onClick={async () => {
                    try {
                        const r = await api(`${apiBase}/api-keys`, { method: 'POST', body: { name: name || preset, preset } });
                        prompt('API Key（仅显示一次，请保存）', r.secret);
                        setName(''); load();
                    } catch (e: Json) { notify(e.message); }
                }}>创建</Btn>
            </div>
        </div>
        <div className="overflow-auto rounded-xl border bg-card text-card-foreground shadow-sm">
            <table className="w-full text-sm"><thead><tr className="border-b text-left ">
                <th className="p-3">名称</th><th className="p-3">前缀</th><th className="p-3">预设</th>
                <th className="p-3">Scopes</th><th className="p-3">配额/用量</th><th className="p-3">最后使用</th><th className="p-3">状态</th><th className="p-3" /></tr></thead>
                <tbody>{keys.map((k) => <tr key={k.id} className="border-b last:border-0 ">
                    <td className="p-3 font-medium">{k.name}</td><td className="p-3 font-mono text-xs">{k.prefix}…</td>
                    <td className="p-3"><span className={badge}>{k.preset}</span></td>
                    <td className="p-3 text-xs text-muted-foreground">{(k.scopes || []).join(', ')}</td>
                    <td className="p-3 text-xs text-muted-foreground">
                        {k.rateLimitPerMinute ? `${k.usageMinute?.count || 0}/${k.rateLimitPerMinute} 分钟` : '不限速'}
                        {' · '}
                        {k.dailyQuota ? `${k.usageDay?.count || 0}/${k.dailyQuota} 天` : '不限量'}
                    </td>
                    <td className="p-3 text-muted-foreground">{fmtTime(k.lastUsedAt)}</td>
                    <td className="p-3">{k.revokedAt ? '已撤销' : '有效'}</td>
                    <td className="p-3">{!k.revokedAt && <Btn variant="danger" onClick={async () => {
                        await api(`${apiBase}/api-keys/${k.id}`, { method: 'DELETE' }); load(); notify('已撤销');
                    }}>撤销</Btn>}</td>
                </tr>)}
                {!keys.length && <tr><td colSpan={8} className="p-6 text-center text-muted-foreground">暂无 Key</td></tr>}
                </tbody></table>
        </div>
    </div>;
}

function Visibility({ notify }: Json) {
    const [vis, setVis] = useState<Json>(null);
    const [preview, setPreview] = useState('');
    const [artifact, setArtifact] = useState('robots.txt');
    useEffect(() => { api(`${apiBase}/visibility`).then(setVis).catch((e) => notify(e.message)); }, []);
    if (!vis) return <div className="text-muted-foreground">加载中…</div>;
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
                ? <Check checked={!!value} onChange={(checked: boolean) => set(path, checked)} />
                : <TextInput  value={value ?? ''} onChange={(e) => set(path, e.target.value)} />}</div>;
    };
    return <div className="space-y-4">
        <h1 className="text-[26px] font-semibold tracking-tight">Visibility（SEO / AEO）</h1>
        <div className={`${card} grid gap-4 md:grid-cols-2`}>
            {field('允许搜索引擎索引', 'allowIndexing', 'checkbox')}
            {field('标题模板（%s 占位）', 'titleTemplate')}
            {field('默认描述', 'defaultDescription')}
            {field('默认 OG 图', 'defaultOgImage')}
            {field('Twitter 账号', 'twitterHandle')}
            <div><label className={label}>AI 爬虫策略</label>
                <SelectBox ariaLabel="AI 爬虫策略" value={vis.robots?.crawlerPolicy}
                    onChange={(v: string) => set('robots.crawlerPolicy', v)}
                    options={[
                        { value: 'allow_all', label: 'allow_all 全部允许' },
                        { value: 'search_only', label: 'search_only 仅搜索类' },
                        { value: 'block_all', label: 'block_all 全部屏蔽' },
                    ]} /></div>
            {field('Sitemap 启用', 'sitemap.enabled', 'checkbox')}
            {field('Sitemap 更新频率', 'sitemap.defaultChangeFreq')}
            {field('RSS 启用', 'rss.enabled', 'checkbox')}
            {field('RSS 标题', 'rss.title')}
            {field('llms.txt 启用', 'llms.enabled', 'checkbox')}
            {field('llms 摘要', 'llms.summary')}
            {field('实体类型', 'entity.type')}
            {field('实体名称', 'entity.name')}
        </div>
        <Btn variant="primary" onClick={async () => {
            try { setVis(await api(`${apiBase}/visibility`, { method: 'PATCH', body: vis })); notify('已保存'); }
            catch (e: Json) { notify(e.message); }
        }}>保存</Btn>
        <div className={card}>
            <div className="mb-3 flex gap-2">
                {['robots.txt', 'sitemap.xml', 'rss.xml', 'llms.txt', 'llms-full.txt'].map((a) =>
                    <Btn variant="ghost" key={a} className={artifact === a ? primary : btn} onClick={async () => {
                        setArtifact(a);
                        setPreview(await api(`${apiBase}/visibility/preview/${a}`));
                    }}>{a}</Btn>)}
            </div>
            <pre className="max-h-96 overflow-auto rounded bg-muted/50 p-3 text-xs ">{preview || '点击上方产物预览'}</pre>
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
        <h1 className="text-[26px] font-semibold tracking-tight">运维</h1>
        <TabsBar ariaLabel="运维分区" value={tab} onChange={setTab}
            items={[['webhooks', 'Webhooks'], ['redirects', '重定向'], ['audit', '审计日志'], ['backup', '备份与导入']]
                .map(([v, t]) => ({ value: v, label: t }))} />
        {tab === 'backup' && <div className={`${card} space-y-4`}>
            <div>
                <h2 className="font-semibold">全站备份</h2>
                <p className="mt-1 text-sm text-muted-foreground">
                    导出内容、用户、设置、插件与表单等全部数据为一个 JSON 文件。
                    媒体文件本体不在内（磁盘/S3 目录需单独同步）。
                    备份含密码哈希与 AI 密钥，请妥善保管。</p>
            </div>
            <div className="flex flex-wrap gap-2">
                <Btn variant="primary" onClick={async () => {
                    const d = await api('/admin-api/v1/backup');
                    const blob = new Blob([JSON.stringify(d)], { type: 'application/json' });
                    const a = document.createElement('a');
                    a.href = URL.createObjectURL(blob);
                    a.download = `lumen-cms-backup-${new Date().toISOString().slice(0, 10)}.json`;
                    a.click(); notify('备份已下载');
                }}>下载备份</Btn>
                <label className="inline-flex cursor-pointer items-center rounded-md border px-3.5 py-2 text-sm font-medium hover:bg-muted">
                    从备份恢复
                    <input type="file" accept="application/json" className="hidden"
                        onChange={async (e) => {
                            const f = e.target.files?.[0];
                            if (!f) return;
                            if (!confirm('恢复将覆盖当前全部数据，确定继续？')) return;
                            try {
                                const backup = JSON.parse(await f.text());
                                const r = await api('/admin-api/v1/backup/restore',
                                    { method: 'POST', body: backup });
                                notify(r.note || '已恢复');
                            } catch (err: Json) { notify(err.message); }
                        }} />
                </label>
            </div>
            <div className="border-t pt-4">
                <h2 className="font-semibold">导入演示 / 站点数据</h2>
                <p className="mt-1 text-sm text-muted-foreground">
                    选择 NDJSON 数据文件导入（演示数据在仓库 demo-data/ 目录，如 hospitality.ndjson）。
                    已存在的条目自动跳过，可重复导入。</p>
                <div className="mt-3 flex flex-wrap gap-2">
                    <label className="inline-flex cursor-pointer items-center rounded-md border px-3.5 py-2 text-sm font-medium hover:bg-muted">
                        选择数据文件导入（.ndjson）
                        <input type="file" accept=".ndjson,.json,.txt" className="hidden"
                            onChange={async (e) => {
                                const f = e.target.files?.[0];
                                if (!f) return;
                                try {
                                    const ndjson = await f.text();
                                    const r = await api(`${apiBase}/import`,
                                        { method: 'POST', body: { ndjson } });
                                    notify(`导入完成：${JSON.stringify(r.counts)}，刷新页面查看`);
                                } catch (err: Json) { notify(err.message); }
                            }} />
                    </label>
                    <a className="inline-flex items-center rounded-md border px-3.5 py-2 text-sm font-medium hover:bg-muted"
                        href={`${apiBase}/export`} target="_blank">导出站点数据 NDJSON</a>
                </div>
            </div>
        </div>}
        {tab === 'webhooks' && <>
            <div className={card}>
                <h2 className="mb-3 font-semibold">新建 Webhook</h2>
                <div className="flex flex-wrap gap-2">
                    <TextInput className="max-w-44" placeholder="名称" value={form.name}
                        onChange={(e) => setForm({ ...form, name: e.target.value })} />
                    <TextInput className="max-w-80" placeholder="https://… 回调 URL" value={form.url}
                        onChange={(e) => setForm({ ...form, url: e.target.value })} />
                    <TextInput className="max-w-72" placeholder="事件（逗号分隔，* 为全部）" value={form.events}
                        onChange={(e) => setForm({ ...form, events: e.target.value })} />
                    <Btn variant="primary" onClick={async () => {
                        const r = await api(`${apiBase}/webhooks`, { method: 'POST', body: {
                            name: form.name, url: form.url,
                            events: form.events.split(',').map((s: string) => s.trim()).filter(Boolean) } });
                        prompt('Signing secret（仅显示一次）', r.secret);
                        load();
                    }}>创建</Btn>
                </div>
            </div>
            {hooks.map((h) => <div key={h.id} className={card}>
                <div className="flex items-center justify-between">
                    <div><span className="font-medium">{h.name}</span>
                        <span className="ml-2 text-sm text-muted-foreground">{h.url}</span>
                        <div className="text-xs text-muted-foreground">{(h.events || []).join(', ')}</div></div>
                    <div className="flex gap-1">
                        <Btn onClick={async () => {
                            const r = await api(`${apiBase}/webhooks/${h.id}/test`, { method: 'POST', body: {} });
                            notify(`测试投递：${r.status} ${r.detail}`); load();
                        }}>测试</Btn>
                        <Btn onClick={async () =>
                            setDeliveries((await api(`${apiBase}/webhooks/${h.id}/deliveries`)).items || [])}>投递记录</Btn>
                        <Btn variant="danger" onClick={async () => {
                            await api(`${apiBase}/webhooks/${h.id}`, { method: 'DELETE' }); load();
                        }}>删除</Btn>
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
                    <TextInput className="max-w-56" placeholder="from /old" value={redir.fromPath}
                        onChange={(e) => setRedir({ ...redir, fromPath: e.target.value })} />
                    <TextInput className="max-w-56" placeholder="to /new" value={redir.toPath}
                        onChange={(e) => setRedir({ ...redir, toPath: e.target.value })} />
                    <SelectBox ariaLabel="重定向状态码" className="max-w-28" value={redir.statusCode}
                        onChange={(v: string) => setRedir({ ...redir, statusCode: Number(v) })}
                        options={[301, 302, 308].map((c) => ({ value: c, label: String(c) }))} />
                    <Btn variant="primary" onClick={async () => {
                        await api(`${apiBase}/redirects`, { method: 'POST', body: redir }); load(); notify('已添加');
                    }}>添加</Btn>
                </div>
            </div>
            <div className="overflow-auto rounded-xl border bg-card text-card-foreground shadow-sm"><table className="w-full text-sm">
                <thead><tr className="border-b text-left ">
                    <th className="p-3">From</th><th className="p-3">To</th><th className="p-3">状态码</th><th className="p-3" /></tr></thead>
                <tbody>{redirects.map((r) => <tr key={r.id} className="border-b last:border-0 ">
                    <td className="p-3 font-mono text-xs">{r.fromPath}</td>
                    <td className="p-3 font-mono text-xs">{r.toPath}</td>
                    <td className="p-3">{r.statusCode}</td>
                    <td className="p-3"><Btn variant="danger" onClick={async () => {
                        await api(`${apiBase}/redirects/${r.id}`, { method: 'DELETE' }); load();
                    }}>删除</Btn></td></tr>)}</tbody></table></div>
        </>}
        {tab === 'audit' && <div className="overflow-auto rounded-xl border bg-card text-card-foreground shadow-sm">
            <div className="flex justify-between p-3"><span className="font-semibold">审计日志</span>
                <a className={btn} href="/admin-api/v1/audit-logs/export" target="_blank">导出 NDJSON</a></div>
            <table className="w-full text-sm"><thead><tr className="border-b text-left ">
                <th className="p-3">时间</th><th className="p-3">Actor</th><th className="p-3">动作</th><th className="p-3">资源</th></tr></thead>
                <tbody>{audit.map((a) => <tr key={a.id} className="border-b last:border-0 ">
                    <td className="p-3 text-muted-foreground">{fmtTime(a.at)}</td><td className="p-3">{a.actor}</td>
                    <td className="p-3">{a.action}</td><td className="p-3">{a.resource}</td></tr>)}</tbody></table>
        </div>}
    </div>;
}

function SeoFields({ data, setData, entryId, notify, reload }: Json) {
    const seo = data.seo || {};
    const set = (patch: Json) => setData({ ...data, seo: { ...seo, ...patch } });
    const faqText = (seo.faq || []).map((f: Json) => `${f.q}\n${f.a}`).join('\n\n');
    const [busy, setBusy] = useState(false);
    const generate = async () => {
        setBusy(true);
        try {
            const r = await api('/admin-api/v1/seo/generate', {
                method: 'POST', body: { entryId: Number(entryId) },
            });
            notify(r.note);
            await reload();
        } catch (e: Json) { notify(e.message); } finally { setBusy(false); }
    };
    return <div className="rounded-xl border border-border p-4">
        <div className="mb-3 flex items-center justify-between">
            <h3 className="font-semibold">SEO / GEO</h3>
            <Btn onClick={generate} disabled={busy}>{busy ? '生成中…' : 'AI 生成标题/描述/FAQ'}</Btn>
        </div>
        <div className="space-y-3">
            <div><label className={label}>SEO 标题（≤60 字）</label>
                <TextInput value={seo.title || ''} onChange={(e: Json) => set({ title: e.target.value })}
                    placeholder="留空用内容标题" /></div>
            <div><label className={label}>SEO 描述（50–160 字）</label>
                <TextArea rows={2} value={seo.description || ''}
                    onChange={(e: Json) => set({ description: e.target.value })} /></div>
            <div><label className={label}>OG 分享图 URL</label>
                <TextInput value={seo.ogImage || ''} onChange={(e: Json) => set({ ogImage: e.target.value })} /></div>
            <div><label className={label}>FAQ（GEO：一组两行，问题/答案，空行分隔）</label>
                <TextArea rows={5} value={faqText} onChange={(e: Json) => {
                    const faq = e.target.value.split(/\n\s*\n/).map((block: string) => {
                        const [q, ...rest] = block.split('\n');
                        return { q: (q || '').trim(), a: rest.join(' ').trim() };
                    }).filter((f: Json) => f.q && f.a);
                    set({ faq });
                }} /></div>
        </div>
    </div>;
}

function SeoGeo({ notify, go }: Json) {
    const [data, setData] = useState<Json>(null);
    const [busy, setBusy] = useState(0);
    const [links, setLinks] = useState<Json>({});
    const load = () => api('/admin-api/v1/seo/audit').then(setData).catch((e) => notify(e.message));
    useEffect(() => { load(); }, []);
    if (!data) return <div className="text-muted-foreground">加载中…</div>;
    const generate = async (id: number) => {
        setBusy(id);
        try {
            const r = await api('/admin-api/v1/seo/generate', { method: 'POST', body: { entryId: id } });
            notify(r.note + '（需到编辑页发布后计入审计）');
        } catch (e: Json) { notify(e.message); } finally { setBusy(0); }
    };
    const scoreColor = (n: number) => n >= 80 ? 'text-emerald-600' : n >= 50 ? 'text-amber-600' : 'text-red-600';
    const suggestLinks = async (id: number, apply: boolean) => {
        try {
            const r = await api('/admin-api/v1/seo/internal-links', {
                method: 'POST', body: { entryId: id, apply },
            });
            setLinks({ ...links, [id]: r.suggestions });
            if (apply) notify(r.applied
                ? `已插入 ${r.applied} 条内链到草稿，发布后生效` : '没有可插入的内链');
            else if (!r.suggestions.length) notify('暂无内链建议（正文与其它内容关联较弱）');
        } catch (e: Json) { notify(e.message); }
    };
    const genAlt = async () => {
        try {
            const r = await api('/admin-api/v1/media/alt-generate', { method: 'POST', body: {} });
            notify(r.updated
                ? `已为 ${r.updated} 张图片生成 Alt（来源：${r.source === 'llm' ? 'AI' : '文件名推断'}）`
                : '没有缺 Alt 的图片');
        } catch (e: Json) { notify(e.message); }
    };
    return <div className="space-y-4">
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">SEO / GEO</h1>
            <p className="mt-1 text-sm text-muted-foreground">
                已发布内容 {data.total} 条 · 平均分 {data.average} · GEO 检查 FAQ/数据/结论句等 AI 引用就绪度；每页另有 .md 纯文本版供 AI 引擎抓取
            </p>
        </div>
        <div className={card}>
            <div className="flex items-center justify-between gap-3">
                <div>
                    <h2 className="font-semibold">图片 Alt</h2>
                    <p className="text-sm text-muted-foreground">为缺 Alt 的图片批量生成（AI 或文件名推断）。</p>
                </div>
                <Btn variant="primary" onClick={genAlt}>批量生成 Alt</Btn>
            </div>
        </div>
        <div className={card}>
            {(data.items || []).map((it: Json) => (
                <div key={it.id} className="flex items-start gap-4 border-b border-border py-3 last:border-0">
                    <div className={`w-12 shrink-0 text-2xl font-semibold tabular-nums ${scoreColor(it.score)}`}>{it.score}</div>
                    <div className="min-w-0 flex-1">
                        <div className="font-medium">{it.title}
                            <span className="ml-2 text-xs text-muted-foreground">{it.postType} · {it.locale} · {it.url}</span></div>
                        {it.issues.length
                            ? <ul className="mt-1 space-y-0.5 text-sm text-muted-foreground">
                                {it.issues.map((x: string) => <li key={x}>· {x}</li>)}</ul>
                            : <div className="mt-1 text-sm text-emerald-600">无问题</div>}
                        {(links[it.id] || []).length > 0 && <div className="mt-2 text-sm">
                            <span className="text-muted-foreground">建议内链：</span>
                            {(links[it.id] as Json[]).map((l: Json) => (
                                <span key={l.entryId} className="mr-2">
                                    <a className="text-primary underline" href={l.url} target="_blank" rel="noreferrer">{l.title}</a>
                                    <span className="text-xs text-muted-foreground"> ({l.score})</span>
                                </span>
                            ))}
                            <Btn onClick={() => suggestLinks(it.id, true)}>插入到草稿</Btn>
                        </div>}
                    </div>
                    <div className="flex shrink-0 gap-2">
                        <Btn onClick={() => generate(it.id)} disabled={busy === it.id}>
                            {busy === it.id ? '生成中…' : 'AI 生成'}</Btn>
                        <Btn onClick={() => suggestLinks(it.id, false)}>内链建议</Btn>
                        <Btn onClick={() => go(`edit:${it.postType}:${it.id}`)}>编辑</Btn>
                    </div>
                </div>
            ))}
        </div>
    </div>;
}

function I18n({ notify, go }: Json) {
    const [data, setData] = useState<Json>(null);
    const [busy, setBusy] = useState('');
    const [glossary, setGlossary] = useState('');
    const load = () => api('/admin-api/v1/i18n/coverage').then((d) => {
        setData(d);
        setGlossary(d.glossary && typeof d.glossary === 'object'
            ? Object.entries(d.glossary).map(([k, v]) => `${k}=${v}`).join('\n') : '');
    }).catch((e) => notify(e.message));
    useEffect(() => { load(); }, []);
    if (!data) return <div className="text-muted-foreground">加载中…</div>;
    const translate = async (sourceId: number, targetLocale: string) => {
        setBusy(`${sourceId}-${targetLocale}`);
        try {
            const r = await api('/admin-api/v1/i18n/translate', {
                method: 'POST', body: { sourceId, targetLocale },
            });
            notify(r.note || '译稿已生成');
            await load();
        } catch (e: Json) { notify(e.message); } finally { setBusy(''); }
    };
    const saveGlossary = async () => {
        const obj: Json = {};
        glossary.split('\n').forEach((line) => {
            const i = line.indexOf('=');
            if (i > 0) obj[line.slice(0, i).trim()] = line.slice(i + 1).trim();
        });
        try {
            await api('/admin-api/v1/i18n/glossary', { method: 'PUT', body: { glossary: obj } });
            notify('术语表已保存，AI 翻译时自动遵守');
        } catch (e: Json) { notify(e.message); }
    };
    const stateBadge = (state: string) => state === 'translated'
        ? <Badge>已译</Badge>
        : state === 'stale' ? <Badge variant="destructive">原文已更新</Badge>
        : <Badge variant="secondary">缺失</Badge>;
    return <div className="space-y-4">
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">多语言</h1>
            <p className="mt-1 text-sm text-muted-foreground">
                源语言 {data.defaultLocale} · 已发布内容 {data.sourceCount} 条 · AI 译稿先落草稿，审校后发布
            </p>
        </div>
        {(data.rows || []).map((row: Json) => (
            <div key={row.locale} className={card}>
                <div className="mb-3 flex items-center justify-between">
                    <h2 className="font-semibold">{row.locale}</h2>
                    <span className="text-sm text-muted-foreground">
                        覆盖率 {row.coverage}% · 已译 {row.translated} · 缺失 {row.missing} · 过期 {row.stale}
                    </span>
                </div>
                <div className="mb-3 h-2 rounded bg-muted">
                    <div className="h-2 rounded bg-primary/80" style={{ width: `${row.coverage}%` }} />
                </div>
                <div>
                    {(row.items || []).map((it: Json) => (
                        <div key={it.sourceId} className="flex items-center gap-3 border-b border-border py-2 text-sm last:border-0">
                            <span className="w-16 shrink-0 text-muted-foreground">{it.postType}</span>
                            <span className="min-w-0 flex-1 truncate font-medium">{it.title}</span>
                            {stateBadge(it.state)}
                            {it.translationStatus && <span className="text-xs text-muted-foreground">{it.translationStatus}</span>}
                            <Btn onClick={() => translate(it.sourceId, row.locale)}
                                disabled={busy === `${it.sourceId}-${row.locale}`}>
                                {busy === `${it.sourceId}-${row.locale}` ? '翻译中…'
                                    : it.state === 'missing' ? 'AI 翻译' : '重新翻译'}
                            </Btn>
                            {it.translationId && <Btn onClick={() => go(`edit:${it.postType}:${it.translationId}`)}>审校</Btn>}
                        </div>
                    ))}
                </div>
            </div>
        ))}
        <div className={card}>
            <h2 className="mb-1 font-semibold">术语表</h2>
            <p className="mb-3 text-sm text-muted-foreground">一行一条「原文=译法」，AI 翻译时强制遵守（品牌词、行业术语）。</p>
            <TextArea value={glossary} onChange={(e: Json) => setGlossary(e.target.value)}
                rows={4} placeholder={'人体工学椅=ergonomic chair\n升降桌=height-adjustable desk'} />
            <div className="mt-3"><Btn onClick={saveGlossary}>保存术语表</Btn></div>
        </div>
    </div>;
}

function Analytics({ notify }: Json) {
    const [data, setData] = useState<Json>(null);
    useEffect(() => {
        api('/admin-api/v1/analytics/summary').then(setData).catch((e) => notify(e.message));
    }, []);
    if (!data) return <div className="text-muted-foreground">加载中…</div>;
    const t = data.totals || {};
    const funnel = [
        ['访客', t.visitors], ['页面浏览', t.pageviews], ['产品浏览', t.productViews],
        ['WhatsApp 点击', t.whatsappClicks], ['询盘', t.inquiries],
    ];
    const max = Math.max(1, ...funnel.map((f: Json) => f[1] || 0));
    return <div className="space-y-4">
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">数据与归因</h1>
            <p className="mt-1 text-sm text-muted-foreground">
                近 {data.days} 天第一方埋点（数据存本站）· 访客→询盘转化率 {t.conversionRate}%
            </p>
        </div>
        <div className="grid gap-4 md:grid-cols-2">
            <div className={card}>
                <h2 className="mb-3 font-semibold">转化漏斗</h2>
                <div className="space-y-2">
                    {funnel.map(([label, n]: Json) => (
                        <div key={label} className="flex items-center gap-3 text-sm">
                            <span className="w-24 shrink-0 text-muted-foreground">{label}</span>
                            <div className="h-5 flex-1 rounded bg-muted">
                                <div className="h-5 rounded bg-primary/80" style={{ width: `${Math.max(2, (n || 0) / max * 100)}%` }} />
                            </div>
                            <span className="w-10 text-right font-medium">{n || 0}</span>
                        </div>
                    ))}
                </div>
            </div>
            <div className={card}>
                <h2 className="mb-3 font-semibold">渠道归因</h2>
                {(data.channels || []).length === 0
                    ? <p className="text-sm text-muted-foreground">暂无数据。给推广链接加 UTM 参数（如 ?utm_source=google&utm_medium=cpc）即可归因。</p>
                    : <table className="w-full text-sm">
                        <thead><tr className="text-left text-muted-foreground">
                            <th className="py-1 font-medium">渠道</th><th className="font-medium">访客</th>
                            <th className="font-medium">浏览</th><th className="font-medium">询盘</th></tr></thead>
                        <tbody>{data.channels.map((c: Json) => (
                            <tr key={c.channel} className="border-t border-border">
                                <td className="py-1.5 font-medium">{c.channel}</td>
                                <td>{c.visitors}</td><td>{c.pageviews}</td>
                                <td>{c.inquiries > 0 ? <Badge>{c.inquiries}</Badge> : 0}</td>
                            </tr>))}</tbody>
                    </table>}
            </div>
            <div className={card}>
                <h2 className="mb-3 font-semibold">热门页面</h2>
                {(data.topPages || []).map((p: Json) => (
                    <div key={p.path} className="flex justify-between border-b border-border py-1.5 text-sm last:border-0">
                        <span className="truncate">{p.path}</span><span className="font-medium">{p.views}</span>
                    </div>))}
                {(data.topPages || []).length === 0 && <p className="text-sm text-muted-foreground">暂无数据</p>}
            </div>
            <div className={card}>
                <h2 className="mb-3 font-semibold">最近询盘（带来源）</h2>
                {(data.recentInquiries || []).map((i: Json) => (
                    <div key={i.id} className="border-b border-border py-2 text-sm last:border-0">
                        <div className="flex items-center justify-between gap-2">
                            <span className="font-medium">{i.name} · {i.country || ''}</span>
                            <Badge variant="secondary">{i.channel || 'direct'}</Badge>
                        </div>
                        <div className="truncate text-muted-foreground">{i.message}</div>
                    </div>))}
                {(data.recentInquiries || []).length === 0 && <p className="text-sm text-muted-foreground">暂无询盘</p>}
            </div>
        </div>
    </div>;
}

function Appearance({ notify }: Json) {
    const [data, setData] = useState<Json>(null);
    const [form, setForm] = useState<Json>({});
    const [saving, setSaving] = useState(false);
    useEffect(() => {
        api('/admin-api/v1/theme').then((d) => { setData(d); setForm(d.settings || {}); })
            .catch((e) => notify(e.message));
    }, []);
    if (!data) return <div className="text-muted-foreground">加载中…</div>;
    const activeTheme = (data.themes || []).find((t: Json) => t.id === data.active);
    const schema: Json[] = activeTheme?.settingsSchema || [];
    const save = async () => {
        setSaving(true);
        try {
            const r = await api('/admin-api/v1/theme', { method: 'PUT', body: { settings: form } });
            setForm(r.settings || form); notify('主题设置已保存，前台即时生效');
        } catch (e: Json) { notify(e.message); } finally { setSaving(false); }
    };
    const activate = async (id: string) => {
        try {
            await api('/admin-api/v1/theme', { method: 'PUT', body: { active: id } });
            const d = await api('/admin-api/v1/theme');
            setData(d); setForm(d.settings || {}); notify('主题已切换');
        } catch (e: Json) { notify(e.message); }
    };
    return <div className="space-y-4">
        <div className="flex flex-wrap items-end justify-between gap-3">
            <div>
                <h1 className="text-[26px] font-semibold tracking-tight">外观</h1>
                <p className="mt-1 text-sm text-muted-foreground">前台主题与品牌设置，保存后即时生效（页面缓存自动失效）。</p>
            </div>
            <div className="flex gap-2">
                <a className={btn} href="/" target="_blank" rel="noreferrer">查看前台</a>
                <a className={btn} href="/en/" target="_blank" rel="noreferrer">英文版 /en/</a>
            </div>
        </div>
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
            {(data.themes || []).map((t: Json) => (
                <div key={t.id} className={`${card} ${t.id === data.active ? 'ring-2 ring-primary/60' : ''}`}>
                    <div className="flex items-center justify-between gap-2">
                        <h2 className="font-semibold">{t.name}</h2>
                        {t.id === data.active
                            ? <Badge>使用中</Badge>
                            : <Btn onClick={() => activate(t.id)}>启用</Btn>}
                    </div>
                    <p className="mt-1 text-sm text-muted-foreground">{t.description}</p>
                    <p className="mt-2 text-xs text-muted-foreground">{t.id} · v{t.version}</p>
                </div>
            ))}
        </div>
        <div className={card}>
            <h2 className="mb-1 font-semibold">主题设置{activeTheme ? ` · ${activeTheme.name}` : ''}</h2>
            <p className="mb-4 text-sm text-muted-foreground">由主题的 settingsSchema 驱动，换主题自动换表单。WhatsApp 号码填了，前台才出现浮窗按钮。</p>
            <div className="grid gap-4 md:grid-cols-2">
                {schema.map((f: Json) => (
                    <div key={f.key} className={f.type === 'text' ? 'md:col-span-2' : ''}>
                        <label className={label}>{f.label}</label>
                        {f.type === 'boolean'
                            ? <label className="flex items-center gap-2 text-sm">
                                <SwitchToggle checked={form[f.key] !== false}
                                    onChange={(checked: boolean) => setForm({ ...form, [f.key]: checked })}
                                    ariaLabel={f.label} /> 启用</label>
                            : f.type === 'text'
                            ? <TextArea rows={2} value={form[f.key] || ''}
                                onChange={(e) => setForm({ ...form, [f.key]: e.target.value })} />
                            : f.type === 'color'
                                ? <div className="flex items-center gap-2">
                                    <input type="color" aria-label={f.label}
                                        className="h-9 w-12 cursor-pointer rounded-md border bg-background p-1"
                                        value={form[f.key] || '#4f46e5'}
                                        onChange={(e) => setForm({ ...form, [f.key]: e.target.value })} />
                                    <TextInput value={form[f.key] || ''}
                                        onChange={(e) => setForm({ ...form, [f.key]: e.target.value })} />
                                </div>
                                : <TextInput value={form[f.key] || ''}
                                    placeholder={f.key === 'whatsapp' ? '+86 138…' : ''}
                                    onChange={(e) => setForm({ ...form, [f.key]: e.target.value })} />}
                    </div>
                ))}
            </div>
            <Btn variant="primary" className="mt-4" disabled={saving} onClick={save}>
                {saving ? '保存中…' : '保存主题设置'}
            </Btn>
        </div>
        <HomeSectionsBuilder form={form} setForm={setForm} save={save} saving={saving} />
    </div>;
}

function HomeSectionsBuilder({ form, setForm, save, saving }: Json) {
    const [blocks, setBlocks] = useState<Json[]>([]);
    useEffect(() => { loadComposition().then((c) => setBlocks(c.blocks || [])); }, []);
    const sections: Json[] = form.homeSections || [];
    const setSections = (next: Json[]) => setForm({ ...form, homeSections: next });
    const move = (i: number, dir: number) => {
        const next = [...sections];
        const j = i + dir;
        if (j < 0 || j >= next.length) return;
        [next[i], next[j]] = [next[j], next[i]];
        setSections(next);
    };
    const blockOf = (key: string) => blocks.find((b) => b.key === key);
    return <div className={card}>
        <h2 className="mb-1 font-semibold">首页区块构建器</h2>
        <p className="mb-4 text-sm text-muted-foreground">
            用插件区块拼首页版块（产品区与文章区之间），可排序、改文案。保存后前台即时生效。
        </p>
        <div className="space-y-3">
            {sections.map((sec: Json, i: number) => {
                const block = blockOf(sec.block);
                return <div key={i} className="rounded-lg border border-border p-3">
                    <div className="mb-2 flex items-center gap-2">
                        <span className="font-medium">{block?.label || sec.block}</span>
                        <code className="text-xs text-muted-foreground">{sec.block}</code>
                        <span className="ml-auto flex gap-1">
                            <Btn onClick={() => move(i, -1)}>↑</Btn>
                            <Btn onClick={() => move(i, 1)}>↓</Btn>
                            <Btn variant="danger" onClick={() =>
                                setSections(sections.filter((_: Json, j: number) => j !== i))}>移除</Btn>
                        </span>
                    </div>
                    <div className="grid gap-3 md:grid-cols-2">
                        {(block?.fields || []).map((f: Json) => (
                            <div key={f.key}>
                                <label className={label}>{f.label}</label>
                                {f.type === 'text'
                                    ? <TextArea rows={2} value={sec.attrs?.[f.key] || ''}
                                        onChange={(e: Json) => {
                                            const next = [...sections];
                                            next[i] = { ...sec, attrs: { ...sec.attrs, [f.key]: e.target.value } };
                                            setSections(next);
                                        }} />
                                    : <TextInput value={sec.attrs?.[f.key] || ''}
                                        onChange={(e: Json) => {
                                            const next = [...sections];
                                            next[i] = { ...sec, attrs: { ...sec.attrs, [f.key]: e.target.value } };
                                            setSections(next);
                                        }} />}
                            </div>
                        ))}
                    </div>
                </div>;
            })}
            {!sections.length && <div className="text-sm text-muted-foreground">尚未添加区块。</div>}
        </div>
        <div className="mt-4 flex flex-wrap gap-2">
            {blocks.map((b: Json) => (
                <Btn key={b.key} onClick={() => {
                    const attrs: Json = {};
                    for (const f of b.fields || []) attrs[f.key] = f.default || '';
                    setSections([...sections, { block: b.key, attrs }]);
                }}>+ {b.label}</Btn>
            ))}
            <Btn variant="primary" disabled={saving} onClick={save}>
                {saving ? '保存中…' : '保存并发布到首页'}
            </Btn>
        </div>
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
    if (!site) return <div className="text-muted-foreground">加载中…</div>;
    return <div className="space-y-4">
        <h1 className="text-[26px] font-semibold tracking-tight">站点设置</h1>
        <div className={`${card} grid gap-4 md:grid-cols-2`}>
            {[['name', '站点名'], ['baseUrl', 'Base URL'], ['timezone', '时区'], ['defaultLocale', '默认语言']]
                .map(([k, t]) => <div key={k}><label className={label}>{t}</label>
                    <TextInput  value={site[k] || ''} onChange={(e) => setSite({ ...site, [k]: e.target.value })} /></div>)}
            <div className="md:col-span-2"><label className={label}>站点 Instruction（给 AI）</label>
                <TextArea rows={2} value={site.instruction || ''}
                    onChange={(e) => setSite({ ...site, instruction: e.target.value })} /></div>
        </div>
        <div className={card}>
            <h2 className="mb-1 font-semibold">站点语言</h2>
            <p className="mb-3 text-sm text-muted-foreground">
                前台按语言前缀路由（默认语言无前缀，其余 /{'{locale}'}/），编辑器内可切换语言版本。
            </p>
            <div className="flex flex-wrap gap-2">
                {(site.locales || []).map((loc: string) => (
                    <span key={loc} className="inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-sm">
                        {localeName(loc)} <span className="text-xs text-muted-foreground">{loc}</span>
                        {loc === site.defaultLocale
                            ? <Badge>默认</Badge>
                            : <>
                                <button type="button" className="text-xs text-primary hover:underline"
                                    onClick={() => setSite({ ...site, defaultLocale: loc })}>设为默认</button>
                                <button type="button" aria-label={`移除 ${loc}`}
                                    className="text-muted-foreground hover:text-destructive"
                                    onClick={() => setSite({ ...site,
                                        locales: (site.locales || []).filter((l: string) => l !== loc) })}>×</button>
                            </>}
                    </span>
                ))}
            </div>
            <div className="mt-3 flex flex-wrap gap-2">
                <div className="w-56"><SelectBox ariaLabel="添加语言" value=""
                    onChange={(v: string) => {
                        if (v && !(site.locales || []).includes(v))
                            setSite({ ...site, locales: [...(site.locales || []), v] });
                    }}
                    options={[{ value: '', label: '+ 添加语言…' },
                        ...COMMON_LOCALES.filter(([c]) => !(site.locales || []).includes(c))
                            .map(([c, n]) => ({ value: c, label: `${n} ${c}` }))]} /></div>
            </div>
        </div>
        <Btn variant="primary" onClick={async () => {
            setSite(await api(apiBase, { method: 'PATCH', body: site })); notify('已保存');
        }}>保存站点</Btn>
        {org && <div className={card}>
            <h2 className="mb-3 font-semibold">组织</h2>
            <div className="grid gap-4 md:grid-cols-2">
                <div><label className={label}>组织名</label>
                    <TextInput  value={org.name || ''} onChange={(e) => setOrg({ ...org, name: e.target.value })} /></div>
                <div><label className={label}>MFA 策略</label>
                    <SelectBox ariaLabel="MFA 策略" value={org.mfaPolicy}
                        onChange={(v: string) => setOrg({ ...org, mfaPolicy: v })}
                        options={[
                            { value: 'optional', label: 'optional' },
                            { value: 'required_for_publishers_and_admins', label: '发布者与管理员必填' },
                            { value: 'required_for_all', label: '全员必填' },
                        ]} /></div>
            </div>
            <Btn variant="primary" className="mt-3" onClick={async () => {
                setOrg(await api('/admin-api/v1/organization', { method: 'PATCH', body: org })); notify('已保存');
            }}>保存组织</Btn>
        </div>}
        <div className={card}>
            <h2 className="mb-3 font-semibold">可移植性（导入 / 导出 / Codegen）</h2>
            <div className="flex flex-wrap gap-2">
                <a className={btn} href={`${apiBase}/export`} target="_blank">导出站点 NDJSON</a>
                <Btn onClick={async () => setCodegen(await api(`${apiBase}/codegen`))}>生成 TS 类型</Btn>
                <Btn onClick={async () => {
                    const schema = await api(`${apiBase}/schema`);
                    prompt('Schema JSON（schema pull）', JSON.stringify(
                        { components: schema.components, postTypes: schema.postTypes }).slice(0, 500) + '…');
                }}>Schema Pull</Btn>
            </div>
            {codegen && <pre className="mt-3 max-h-64 overflow-auto rounded bg-muted/50 p-3 text-xs ">{codegen}</pre>}
            <div className="mt-3 flex items-center gap-2 text-sm">
                <label className={btn + ' cursor-pointer'}>
                    选择数据文件导入（.ndjson）
                    <input type="file" accept=".ndjson,.json,.txt" className="hidden"
                        onChange={async (e) => {
                            const f = e.target.files?.[0];
                            if (!f) return;
                            setImportText(await f.text());
                            notify(`已载入 ${f.name}，点「导入」写入（或先 Dry-run 预检）`);
                        }} />
                </label>
                <span className="text-muted-foreground">演示数据在仓库 demo-data/ 目录</span>
            </div>
            <TextArea className="mt-3 font-mono" rows={5} placeholder="粘贴 NDJSON 导入…"
                value={importText} onChange={(e) => setImportText(e.target.value)} />
            <div className="mt-2 flex gap-2">
                <Btn onClick={async () => {
                    const r = await api(`${apiBase}/import`, { method: 'POST', body: { ndjson: importText, dryRun: true } });
                    notify(`预检：${JSON.stringify(r.counts)}`);
                }}>Dry-run 预检</Btn>
                <Btn variant="primary" onClick={async () => {
                    const r = await api(`${apiBase}/import`, { method: 'POST', body: { ndjson: importText } });
                    notify(`导入完成：${JSON.stringify(r.counts)}`); reloadSchema();
                }}>导入</Btn>
            </div>
        </div>
        {runtime && <div className={card}>
            <h2 className="mb-2 font-semibold">运行时（只读）</h2>
            <pre className="overflow-auto rounded bg-muted/50 p-3 text-xs ">
                {JSON.stringify(runtime, null, 2)}</pre>
        </div>}
    </div>;
}

function PasskeySection({ notify }: Json) {
    const [keys, setKeys] = useState<Json[]>([]);
    const load = () => api('/admin-api/v1/auth/me')
        .then((d) => setKeys(d.user?.passkeys || [])).catch(() => {});
    useEffect(() => { load(); }, []);
    const register = async () => {
        try {
            const { challengeId, options } = await api(
                '/admin-api/v1/auth/passkey/register-options', { method: 'POST', body: {} });
            const cred: Json = await navigator.credentials.create({ publicKey: {
                ...options,
                challenge: b64urlToBuf(options.challenge),
                user: { ...options.user, id: b64urlToBuf(options.user.id) },
                excludeCredentials: (options.excludeCredentials || []).map((c: Json) => ({
                    type: 'public-key', id: b64urlToBuf(c.id) })),
            } });
            await api('/admin-api/v1/auth/passkey/register', { method: 'POST', body: {
                challengeId, name: navigator.platform || 'Passkey',
                credential: { id: cred.id, response: {
                    clientDataJSON: bufToB64url(cred.response.clientDataJSON),
                    attestationObject: bufToB64url(cred.response.attestationObject),
                } },
            } });
            notify('Passkey 已注册，下次可免密登录');
            load();
        } catch (e: Json) { notify(e.message || 'Passkey 注册取消'); }
    };
    return <div className={card}>
        <h2 className="mb-1 font-semibold">Passkey{keys.length > 0 &&
            <Badge className="ml-2">{keys.length} 个</Badge>}</h2>
        <p className="mb-3 text-sm text-muted-foreground">
            用指纹/面容/安全密钥免密登录（WebAuthn ES256）。生产环境需 HTTPS 与正确的 CMS_RP_ID。
        </p>
        {keys.map((k: Json) => (
            <div key={k.credId} className="flex items-center gap-3 border-b border-border py-2 text-sm last:border-0">
                <span className="font-medium">{k.name}</span>
                <code className="min-w-0 flex-1 truncate font-mono text-xs text-muted-foreground">{k.credId}</code>
                <span className="text-xs text-muted-foreground">
                    {k.lastUsedAt ? `最近使用 ${new Date(k.lastUsedAt * 1000).toLocaleDateString()}` : '未使用'}
                </span>
            </div>
        ))}
        <div className="mt-3"><Btn variant="primary" onClick={register}>注册 Passkey</Btn></div>
    </div>;
}

function MfaSection({ user, notify }: Json) {
    const [enabled, setEnabled] = useState(!!user?.mfaEnabled);
    const [setup, setSetup] = useState<Json>(null);
    const [code, setCode] = useState('');
    const [recovery, setRecovery] = useState<string[]>([]);
    const [pw, setPw] = useState('');
    const start = async () => {
        try { setSetup(await api('/admin-api/v1/auth/mfa/setup', { method: 'POST', body: {} })); }
        catch (e: Json) { notify(e.message); }
    };
    const enable = async () => {
        try {
            const r = await api('/admin-api/v1/auth/mfa/enable', { method: 'POST', body: { code } });
            setEnabled(true); setSetup(null); setRecovery(r.recoveryCodes || []);
            notify('MFA 已启用');
        } catch (e: Json) { notify(e.message); }
    };
    const disable = async () => {
        try {
            await api('/admin-api/v1/auth/mfa/disable', { method: 'POST', body: { password: pw, code } });
            setEnabled(false); setRecovery([]); notify('MFA 已停用');
        } catch (e: Json) { notify(e.message); }
    };
    return <div className={card}>
        <h2 className="mb-1 font-semibold">双因素认证（TOTP）{enabled && <Badge className="ml-2">已启用</Badge>}</h2>
        <p className="mb-3 text-sm text-muted-foreground">用 Google Authenticator / 1Password 等验证器 App 扫码绑定，登录时多一层验证码。</p>
        {recovery.length > 0 && <div className="mb-3 rounded-lg border border-amber-300 bg-amber-50 p-3 text-sm dark:bg-amber-950/30">
            <div className="mb-1 font-medium">恢复码（只显示一次，每个只能用一次）</div>
            <div className="grid grid-cols-2 gap-1 font-mono">{recovery.map((c) => <span key={c}>{c}</span>)}</div>
        </div>}
        {!enabled && !setup && <Btn variant="primary" onClick={start}>启用 MFA</Btn>}
        {!enabled && setup && <div className="space-y-3">
            <div className="text-sm">在验证器 App 中手动添加密钥：</div>
            <code className="block break-all rounded bg-muted p-3 font-mono text-sm">{setup.secret}</code>
            <code className="block break-all rounded bg-muted p-3 font-mono text-xs">{setup.otpauthUrl}</code>
            <div className="flex gap-2">
                <TextInput className="max-w-48" placeholder="6 位验证码" value={code}
                    onChange={(e: Json) => setCode(e.target.value)} />
                <Btn variant="primary" onClick={enable}>确认启用</Btn>
            </div>
        </div>}
        {enabled && <div className="flex flex-wrap gap-2">
            <TextInput type="password" className="max-w-48" placeholder="当前密码" value={pw}
                onChange={(e: Json) => setPw(e.target.value)} />
            <TextInput className="max-w-48" placeholder="6 位验证码" value={code}
                onChange={(e: Json) => setCode(e.target.value)} />
            <Btn variant="danger" onClick={disable}>停用 MFA</Btn>
        </div>}
    </div>;
}

function Account({ user, notify }: Json) {
    const [profile, setProfile] = useState<Json>(user || {});
    const [pw, setPw] = useState({ current: '', next: '' });
    return <div className="space-y-4">
        <h1 className="text-[26px] font-semibold tracking-tight">账号与安全</h1>
        <div className={`${card} grid gap-4 md:grid-cols-2`}>
            {[['displayName', '显示名'], ['title', '头衔'], ['timezone', '时区'], ['locale', '语言']]
                .map(([k, t]) => <div key={k}><label className={label}>{t}</label>
                    <TextInput  value={profile[k] || ''}
                        onChange={(e) => setProfile({ ...profile, [k]: e.target.value })} /></div>)}
            <div className="md:col-span-2"><label className={label}>简介</label>
                <TextArea rows={2} value={profile.bio || ''}
                    onChange={(e) => setProfile({ ...profile, bio: e.target.value })} /></div>
        </div>
        <Btn variant="primary" onClick={async () => {
            await api(`/admin-api/v1/users/${user.id}/profile`, { method: 'PATCH', body: profile });
            notify('资料已保存');
        }}>保存资料</Btn>
        <div className={card}>
            <h2 className="mb-3 font-semibold">修改密码</h2>
            <div className="flex flex-wrap gap-2">
                <TextInput type="password" className="max-w-56" placeholder="当前密码" value={pw.current}
                    onChange={(e) => setPw({ ...pw, current: e.target.value })} />
                <TextInput type="password" className="max-w-56" placeholder="新密码（≥8 位）" value={pw.next}
                    onChange={(e) => setPw({ ...pw, next: e.target.value })} />
                <Btn variant="primary" onClick={async () => {
                    try {
                        await api('/admin-api/v1/auth/change-password', { method: 'POST',
                            body: { currentPassword: pw.current, newPassword: pw.next } });
                        notify('密码已修改'); setPw({ current: '', next: '' });
                    } catch (e: Json) { notify(e.message); }
                }}>修改</Btn>
            </div>
        </div>
        <MfaSection user={user} notify={notify} />
        <PasskeySection notify={notify} />
    </div>;
}


function Forms({ notify }: Json) {
    const [forms, setForms] = useState<Json[]>([]);
    const [editing, setEditing] = useState<Json>(null);
    const [subs, setSubs] = useState<Json[]>([]);
    const [tab, setTab] = useState('build');
    const load = useCallback(async () => {
        const d = await api('/admin-api/v1/forms');
        setForms(d.items || []);
    }, []);
    useEffect(() => { load().catch((e) => notify(e.message)); }, [load]);
    const openSubs = async (form: Json) => {
        setEditing(form); setTab('subs');
        const d = await api(`/admin-api/v1/forms/${form.slug}/submissions`);
        setSubs(d.items || []);
    };
    const save = async () => {
        try {
            const isNew = !forms.some((f) => f.slug === editing.slug);
            const r = isNew
                ? await api('/admin-api/v1/forms', { method: 'POST', body: editing })
                : await api(`/admin-api/v1/forms/${editing.slug}`, { method: 'PATCH', body: editing });
            setEditing(r); notify('表单已保存'); load();
        } catch (e: Json) { notify(e.message); }
    };
    const exportCsv = () => {
        const keys = (editing.fields || []).map((f: Json) => f.key);
        const rows = [['id', 'status', 'createdAt', ...keys],
            ...subs.map((x) => [x.id, x.status, fmtTime(x.createdAt),
                ...keys.map((k: string) => `"${String(x.data?.[k] ?? '').replace(/"/g, '""')}"`)])];
        const blob = new Blob(['\ufeff' + rows.map((r) => r.join(',')).join('\n')],
            { type: 'text/csv' });
        const a = document.createElement('a');
        a.href = URL.createObjectURL(blob);
        a.download = `${editing.slug}-submissions.csv`; a.click();
    };
    const fieldTypes = [['text', '单行文本'], ['email', '邮箱'], ['tel', '电话'],
        ['number', '数字'], ['textarea', '多行文本'], ['select', '下拉选择'],
        ['checkbox', '勾选框'], ['date', '日期'], ['url', 'URL']];
    return <div className="space-y-4">
        <div className="flex items-center justify-between">
            <div>
                <h1 className="text-[26px] font-semibold tracking-tight">表单</h1>
                <p className="mt-1 text-sm text-muted-foreground">
                    构建表单 → 公开链接 /forms/{'{slug}'} 收集提交（蜜罐防垃圾）→ 收件箱处理与导出</p>
            </div>
            <Btn variant="primary" onClick={() => {
                setEditing({ slug: '', name: '新表单', description: '', successMessage: '提交成功，我们会尽快联系你。',
                    fields: [{ key: 'name', label: '姓名', type: 'text', required: true },
                        { key: 'email', label: '邮箱', type: 'email', required: true },
                        { key: 'message', label: '留言', type: 'textarea', required: true }] });
                setTab('build');
            }}>+ 新建表单</Btn>
        </div>
        <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
            {forms.map((f) => <div key={f.slug} className={`${card} space-y-2`}>
                <div className="flex items-center justify-between">
                    <h3 className="font-semibold">{f.name}</h3>
                    {f.newCount > 0 && <Badge>{f.newCount} 条新提交</Badge>}
                </div>
                <div className="text-xs text-muted-foreground">
                    /forms/{f.slug} · {(f.fields || []).length} 个字段 · 共 {f.submissionCount} 条提交</div>
                <div className="flex flex-wrap gap-1.5">
                    <Btn onClick={() => { setEditing(f); setTab('build'); }}>编辑</Btn>
                    <Btn onClick={() => openSubs(f)}>收件箱</Btn>
                    <Btn onClick={() => {
                        navigator.clipboard?.writeText(`${location.origin}/forms/${f.slug}`);
                        notify('公开链接已复制');
                    }}>复制链接</Btn>
                    <Btn variant="danger" onClick={async () => {
                        if (!confirm(`删除表单「${f.name}」？提交记录保留`)) return;
                        await api(`/admin-api/v1/forms/${f.slug}`, { method: 'DELETE' });
                        setEditing(null); load(); notify('已删除');
                    }}>删除</Btn>
                </div>
            </div>)}
            {!forms.length && <div className="text-muted-foreground">暂无表单，点右上角新建（询盘、报价、订阅都可以用它）。</div>}
        </div>
        {editing && <div className={`${card} space-y-4`}>
            <TabsBar ariaLabel="表单页签" value={tab} onChange={(v: string) => {
                setTab(v); if (v === 'subs') openSubs(editing);
            }} items={[{ value: 'build', label: '构建' }, { value: 'subs', label: `收件箱（${subs.length}）` }]} />
            {tab === 'build' ? <>
                <div className="grid gap-4 md:grid-cols-2">
                    <div><label className={label}>表单名</label>
                        <TextInput value={editing.name} onChange={(e) => setEditing({ ...editing, name: e.target.value })} /></div>
                    <div><label className={label}>Slug（公开链接 /forms/…）</label>
                        <TextInput value={editing.slug} disabled={forms.some((f) => f.slug === editing.slug)}
                            onChange={(e) => setEditing({ ...editing, slug: e.target.value })} placeholder="quote-request" /></div>
                    <div><label className={label}>说明</label>
                        <TextInput value={editing.description || ''} onChange={(e) => setEditing({ ...editing, description: e.target.value })} /></div>
                    <div><label className={label}>提交成功提示</label>
                        <TextInput value={editing.successMessage || ''} onChange={(e) => setEditing({ ...editing, successMessage: e.target.value })} /></div>
                </div>
                <div className="space-y-2">
                    <h3 className="font-semibold">字段</h3>
                    {(editing.fields || []).map((f: Json, i: number) => (
                        <div key={i} className="flex flex-wrap items-center gap-2">
                            <div className="w-36"><TextInput value={f.key} placeholder="key"
                                onChange={(e) => {
                                    const fields = [...editing.fields];
                                    fields[i] = { ...f, key: e.target.value };
                                    setEditing({ ...editing, fields });
                                }} /></div>
                            <div className="w-40"><TextInput value={f.label} placeholder="标签"
                                onChange={(e) => {
                                    const fields = [...editing.fields];
                                    fields[i] = { ...f, label: e.target.value };
                                    setEditing({ ...editing, fields });
                                }} /></div>
                            <div className="w-36"><SelectBox ariaLabel="字段类型" value={f.type}
                                onChange={(v: string) => {
                                    const fields = [...editing.fields];
                                    fields[i] = { ...f, type: v };
                                    setEditing({ ...editing, fields });
                                }}
                                options={fieldTypes.map(([v, t]) => ({ value: v, label: t }))} /></div>
                            {f.type === 'select' && <div className="w-52"><TextInput
                                value={(f.options || []).join(',')} placeholder="选项，逗号分隔"
                                onChange={(e) => {
                                    const fields = [...editing.fields];
                                    fields[i] = { ...f, options: e.target.value.split(',').map((x) => x.trim()).filter(Boolean) };
                                    setEditing({ ...editing, fields });
                                }} /></div>}
                            <label className="flex items-center gap-1.5 text-sm">
                                <Check ariaLabel="必填" checked={!!f.required} onChange={(checked: boolean) => {
                                    const fields = [...editing.fields];
                                    fields[i] = { ...f, required: checked };
                                    setEditing({ ...editing, fields });
                                }} />必填</label>
                            <Btn variant="ghost" onClick={() => setEditing({
                                ...editing, fields: editing.fields.filter((_: Json, j: number) => j !== i),
                            })}>移除</Btn>
                        </div>
                    ))}
                    <Btn onClick={() => setEditing({ ...editing,
                        fields: [...(editing.fields || []),
                            { key: `field${(editing.fields || []).length + 1}`, label: '新字段', type: 'text', required: false }] })}>
                        + 添加字段</Btn>
                </div>
                <Btn variant="primary" onClick={save}>保存表单</Btn>
            </> : <>
                <div className="flex justify-end">
                    <Btn onClick={exportCsv} disabled={!subs.length}>导出 CSV</Btn>
                </div>
                {subs.length ? <div className="overflow-auto rounded-xl border">
                    <table className="w-full text-sm">
                        <thead><tr className="border-b text-left">
                            <th className="p-3">时间</th><th className="p-3">状态</th>
                            {(editing.fields || []).map((f: Json) =>
                                <th key={f.key} className="p-3">{f.label}</th>)}
                            <th className="p-3">操作</th></tr></thead>
                        <tbody>
                            {subs.map((x) => <tr key={x.id} className="border-b last:border-0">
                                <td className="whitespace-nowrap p-3 text-muted-foreground">{relTime(x.createdAt)}</td>
                                <td className="p-3">{x.status === 'new'
                                    ? <Badge>新</Badge> : <Badge variant="secondary">{x.status}</Badge>}</td>
                                {(editing.fields || []).map((f: Json) =>
                                    <td key={f.key} className="max-w-56 truncate p-3" title={x.data?.[f.key]}>
                                        {x.data?.[f.key] || '—'}</td>)}
                                <td className="p-3"><div className="flex gap-1">
                                    {x.status === 'new' && <Btn onClick={async () => {
                                        await api(`/admin-api/v1/forms/${editing.slug}/submissions/${x.id}`,
                                            { method: 'PATCH', body: { status: 'read' } });
                                        openSubs(editing); load();
                                    }}>标记已读</Btn>}
                                    {x.status !== 'archived' && <Btn onClick={async () => {
                                        await api(`/admin-api/v1/forms/${editing.slug}/submissions/${x.id}`,
                                            { method: 'PATCH', body: { status: 'archived' } });
                                        openSubs(editing); load();
                                    }}>归档</Btn>}
                                </div></td>
                            </tr>)}
                        </tbody>
                    </table>
                </div> : <div className="py-10 text-center text-muted-foreground">
                    还没有提交，把公开链接发给客户或嵌入网站即可开始收集。</div>}
            </>}
        </div>}
    </div>;
}

function McpServers({ notify }: Json) {
    const [servers, setServers] = useState<Json[]>([]);
    const [name, setName] = useState('');
    const [url, setUrl] = useState('');
    const [token, setToken] = useState('');
    const load = () => api('/admin-api/v1/mcp-servers')
        .then((d) => setServers(d.items || [])).catch(() => {});
    useEffect(() => { load(); }, []);
    const connect = async () => {
        try {
            const r = await api('/admin-api/v1/mcp-servers',
                { method: 'POST', body: { name, url, token } });
            notify(`已连接，发现 ${r.toolCount} 个工具`);
            setName(''); setUrl(''); setToken(''); load();
        } catch (e: Json) { notify(e.message); }
    };
    return <div className="space-y-4">
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">外部 MCP 服务器</h1>
            <p className="mt-1 text-sm text-muted-foreground">
                接入外部 MCP（Streamable HTTP）服务器，它的工具会注册进工具表
                （ext.名称.工具），内置 AI、插件和我们的 MCP 出口都能调用。
                调用需要 ai:generate 能力；内网地址默认拒绝。
            </p>
        </div>
        <div className={card}>
            <h2 className="mb-3 font-semibold">连接服务器</h2>
            <div className="flex flex-wrap gap-2">
                <TextInput className="max-w-44" placeholder="名称（如 weather）"
                    value={name} onChange={(e: Json) => setName(e.target.value)} />
                <TextInput className="min-w-72 flex-1" placeholder="https://example.com/mcp"
                    value={url} onChange={(e: Json) => setUrl(e.target.value)} />
                <TextInput className="max-w-56" placeholder="Bearer Token（可选）" type="password"
                    value={token} onChange={(e: Json) => setToken(e.target.value)} />
                <Btn variant="primary" onClick={connect}>连接并发现工具</Btn>
            </div>
        </div>
        {servers.map((s: Json) => (
            <div key={s.slug} className={card}>
                <div className="flex items-center justify-between">
                    <div>
                        <span className="font-semibold">{s.name}</span>
                        <span className="ml-2 text-sm text-muted-foreground">{s.url}</span>
                        <Badge variant={s.status === 'connected' ? 'default' : 'destructive'}
                            className="ml-2">{s.status}</Badge>
                    </div>
                    <Btn variant="danger" onClick={async () => {
                        if (!confirm(`断开 ${s.name}？其工具将从注册表移除。`)) return;
                        await api(`/admin-api/v1/mcp-servers/${s.slug}`, { method: 'DELETE' });
                        notify('已断开'); load();
                    }}>断开</Btn>
                </div>
                <div className="mt-3 space-y-1 text-sm">
                    {(s.tools || []).map((t: Json) => (
                        <div key={t.name}>
                            <code className="rounded bg-muted px-1.5 py-0.5 text-xs">
                                ext.{s.slug}.{t.name}</code>
                            <span className="ml-2 text-muted-foreground">{t.description}</span>
                        </div>
                    ))}
                </div>
            </div>
        ))}
        {!servers.length && <div className="text-sm text-muted-foreground">尚未连接任何外部 MCP 服务器。</div>}
    </div>;
}

function Rag({ notify }: Json) {
    const [status, setStatus] = useState<Json>(null);
    const [query, setQuery] = useState('');
    const [result, setResult] = useState<Json>(null);
    const [busy, setBusy] = useState(false);
    const load = () => api('/admin-api/v1/rag/status').then(setStatus).catch(() => {});
    useEffect(() => { load(); }, []);
    const reindex = async () => {
        setBusy(true);
        try {
            const r = await api('/admin-api/v1/rag/reindex', { method: 'POST', body: {} });
            notify(`已索引 ${r.indexed} 个文本块（模型：${r.model}）`);
            load();
        } catch (e: Json) { notify(e.message); }
        setBusy(false);
    };
    const ask = async () => {
        if (!query.trim()) return;
        setBusy(true);
        try {
            setResult(await api('/admin-api/v1/rag/ask',
                { method: 'POST', body: { query, topK: 5 } }));
        } catch (e: Json) { notify(e.message); }
        setBusy(false);
    };
    return <div className="space-y-4">
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">知识检索（RAG）</h1>
            <p className="mt-1 text-sm text-muted-foreground">
                已发布内容分块向量化后语义检索；配置 AI 服务商时用其 embedding 模型，
                未配置时用本地哈希嵌入兜底。AI/MCP 可通过 content.search 工具检索。
            </p>
        </div>
        <div className={card + ' flex items-center justify-between'}>
            <div className="text-sm">
                <span className="font-medium">索引状态：</span>
                {status?.indexed ? `${status.indexed} 个文本块 · 模型 ${status.model} · ${new Date(status.indexedAt * 1000).toLocaleString()}` : '尚未建立索引'}
            </div>
            <Btn variant="primary" onClick={reindex} disabled={busy}>重建索引</Btn>
        </div>
        <div className={card}>
            <div className="flex gap-2">
                <TextInput className="flex-1" placeholder="问点什么，比如：椅子保修多久？支持 OEM 吗？"
                    value={query} onChange={(e: Json) => setQuery(e.target.value)}
                    onKeyDown={(e: Json) => e.key === 'Enter' && ask()} />
                <Btn variant="primary" onClick={ask} disabled={busy}>提问</Btn>
            </div>
            {result && <div className="mt-4 space-y-4">
                <div className="rounded-lg bg-muted/50 p-4 text-sm leading-relaxed whitespace-pre-wrap">
                    {result.answer}
                    <div className="mt-2 text-xs text-muted-foreground">
                        来源：{result.source === 'llm' ? 'AI 生成（带引用）' : '资料摘录（未配置 AI 服务商）'}
                    </div>
                </div>
                {(result.hits || []).map((h: Json, i: number) => (
                    <div key={i} className="border-b border-border pb-3 text-sm last:border-0">
                        <div className="flex items-center gap-2">
                            <Badge variant="secondary">[{i + 1}]</Badge>
                            <a className="font-medium text-primary" href={h.url} target="_blank" rel="noreferrer">{h.title}</a>
                            <span className="text-xs text-muted-foreground">相似度 {h.score} · {h.type} · {h.locale}</span>
                        </div>
                        <p className="mt-1 line-clamp-3 text-muted-foreground">{h.text}</p>
                    </div>
                ))}
            </div>}
        </div>
    </div>;
}

function ChangeSets({ notify }: Json) {
    const [data, setData] = useState<Json>(null);
    const load = () => api('/admin-api/v1/changesets').then(setData).catch((e) => notify(e.message));
    useEffect(() => { load(); }, []);
    if (!data) return <div className="text-muted-foreground">加载中…</div>;
    const toggle = async (enabled: boolean) => {
        await api('/admin-api/v1/changesets/toggle', { method: 'POST', body: { enabled } });
        notify(enabled ? '已开启：AI/Agent/插件写入先进入审核' : '已关闭：写入直接生效');
        load();
    };
    const review = async (id: string, action: string) => {
        try {
            const r = await api(`/admin-api/v1/changesets/${id}/${action}`, { method: 'POST', body: {} });
            notify(action === 'approve' ? `已批准并应用：${JSON.stringify(r.results)}` : '已拒绝');
            load();
        } catch (e: Json) { notify(e.message); }
    };
    const pending = (data.items || []).filter((c: Json) => c.status === 'pending');
    const done = (data.items || []).filter((c: Json) => c.status !== 'pending');
    const opView = (op: Json) => {
        if (op.kind === 'create') return <div className="text-sm">
            <div>新建 {op.type}：「{op.title}」</div>
            {op.body && <p className="mt-1 line-clamp-3 text-muted-foreground">{op.body}</p>}
        </div>;
        if (op.kind === 'update') return <div className="space-y-1 text-sm">
            {Object.entries(op.patch || {}).map(([k, v]: Json) => (
                <div key={k} className="flex flex-wrap gap-2">
                    <span className="font-medium">{k}</span>
                    <span className="text-red-600 line-through">{String(op.before?.[k] ?? '（空）')}</span>
                    <span>→</span>
                    <span className="text-emerald-700">{String(v)}</span>
                </div>
            ))}
        </div>;
        return <div className="text-sm">发布「{op.before?.title}」（当前 {op.before?.status}）</div>;
    };
    const cardView = (c: Json) => (
        <div key={c.id} className={card}>
            <div className="flex flex-wrap items-center gap-2">
                <h2 className="font-semibold">{c.title}</h2>
                <Badge variant={c.status === 'pending' ? 'default' : 'secondary'}>
                    {c.status === 'pending' ? '待审核' : c.status === 'approved' ? '已批准' : '已拒绝'}
                </Badge>
                <span className="text-xs text-muted-foreground">{c.actor} · {new Date(c.createdAt * 1000).toLocaleString()}</span>
            </div>
            <div className="mt-3 space-y-2">{(c.ops || []).map((op: Json, i: number) =>
                <div key={i}>{opView(op)}</div>)}</div>
            {c.status === 'pending' && <div className="mt-4 flex gap-2">
                <Btn variant="primary" onClick={() => review(c.id, 'approve')}>批准并应用</Btn>
                <Btn variant="danger" onClick={() => review(c.id, 'reject')}>拒绝</Btn>
            </div>}
            {c.reviewedBy && <div className="mt-2 text-xs text-muted-foreground">
                {c.reviewedBy} 于 {new Date(c.reviewedAt * 1000).toLocaleString()} 审核</div>}
        </div>
    );
    return <div className="space-y-4">
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">变更审核</h1>
            <p className="mt-1 text-sm text-muted-foreground">
                AI、Agent（MCP/API）与插件的内容写入先进入队列，人工批准后才生效。后台人工编辑不受影响。
            </p>
        </div>
        <div className={card + ' flex items-center justify-between'}>
            <div>
                <div className="font-medium">写入审核</div>
                <div className="text-sm text-muted-foreground">
                    {data.reviewEnabled ? '已开启：工具写入生成待审 ChangeSet' : '已关闭：工具写入直接生效'}
                </div>
            </div>
            <SwitchToggle checked={data.reviewEnabled} onChange={toggle} ariaLabel="写入审核开关" />
        </div>
        <h2 className="pt-2 text-sm font-semibold text-muted-foreground">待审核（{pending.length}）</h2>
        {pending.length === 0 && <p className="text-sm text-muted-foreground">暂无待审变更。</p>}
        {pending.map(cardView)}
        {done.length > 0 && <>
            <h2 className="pt-2 text-sm font-semibold text-muted-foreground">已审核</h2>
            {done.map(cardView)}
        </>}
    </div>;
}

function Marketplace({ notify }: Json) {
    const [data, setData] = useState<Json>(null);
    const [identity, setIdentity] = useState('');
    const [pubForm, setPubForm] = useState({ name: '', publicKey: '' });
    const [pkgText, setPkgText] = useState('');
    const [allowUntrusted, setAllowUntrusted] = useState(false);
    const [registryUrl, setRegistryUrl] = useState('');
    useEffect(() => { if (data?.registryUrl) setRegistryUrl(data.registryUrl); }, [data?.registryUrl]);
    const saveRegistry = async () => {
        try {
            await api('/admin-api/v1/marketplace/registry', { method: 'POST', body: { url: registryUrl } });
            notify('注册表已更新'); load();
        } catch (e: Json) { notify(e.message); }
    };
    const installRemote = async (c: Json) => {
        try {
            const r = await api('/admin-api/v1/marketplace/install', { method: 'POST', body: {
                packageUrl: c.packageUrl, allowUntrusted,
                approvedCaps: c.permissions || [],
            } });
            notify(`已安装 ${r.id}（信任级别：${r.trust}）`); load();
        } catch (e: Json) { notify(e.message); }
    };
    const load = () => {
        api('/admin-api/v1/marketplace/catalog').then(setData).catch((e) => notify(e.message));
        api('/admin-api/v1/marketplace/identity').then((d) => setIdentity(d.publicKey)).catch(() => {});
    };
    useEffect(() => { load(); }, []);
    if (!data) return <div className="text-muted-foreground">加载中…</div>;
    const addPublisher = async () => {
        try {
            await api('/admin-api/v1/marketplace/publishers', { method: 'POST', body: pubForm });
            setPubForm({ name: '', publicKey: '' }); notify('已加入信任名单'); load();
        } catch (e: Json) { notify(e.message); }
    };
    const removePublisher = async (key: string) => {
        await api(`/admin-api/v1/marketplace/publishers/${key}`, { method: 'DELETE' });
        notify('已移除'); load();
    };
    const install = async () => {
        let pkg: Json;
        try {
            const parsed = JSON.parse(pkgText);
            pkg = parsed.package || parsed;
        } catch { notify('插件包不是有效 JSON'); return; }
        try {
            const r = await api('/admin-api/v1/marketplace/install', { method: 'POST', body: {
                package: pkg, allowUntrusted,
                approvedCaps: pkg.manifest?.permissions || [],
            } });
            notify(`已安装 ${r.id}（信任级别：${r.trust}，发布者：${r.publisher}）`);
            setPkgText(''); load();
        } catch (e: Json) { notify(e.message); }
    };
    return <div className="space-y-4">
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">插件市场</h1>
            <p className="mt-1 text-sm text-muted-foreground">
                Ed25519 签名包 + 信任发布者名单。签名无效直接拒绝；未信任包需显式确认；能力审批对所有包生效。
            </p>
        </div>
        <div className={card}>
            <h2 className="mb-1 font-semibold">远程注册表</h2>
            <p className="mb-3 text-sm text-muted-foreground">
                指向一个返回目录 JSON 的 https 地址（条目含 packageUrl 即可一键安装，仍走签名验签与能力审批）。
                {data.registryError && <span className="text-destructive"> 拉取失败：{data.registryError}</span>}
            </p>
            <div className="flex gap-2">
                <TextInput value={registryUrl} onChange={(e: Json) => setRegistryUrl(e.target.value)}
                    placeholder="https://registry.example.com/catalog.json" />
                <Btn variant="primary" onClick={saveRegistry}>保存并拉取</Btn>
            </div>
        </div>
        <div className="grid gap-4 md:grid-cols-2">
            {(data.catalog || []).map((c: Json) => (
                <div key={c.id} className={card}>
                    <div className="flex items-center gap-2">
                        <h2 className="font-semibold">{c.name}</h2>
                        <Badge variant="secondary">{c.source === 'builtin' ? '内置' : c.source === 'remote' ? '远程注册表' : '示例'}</Badge>
                        {c.installedByDefault && <Badge>已随系统启用</Badge>}
                        {(data.installed || []).includes(c.id) && <Badge>已安装</Badge>}
                    </div>
                    <p className="mt-1 text-sm text-muted-foreground">{c.description}</p>
                    <div className="mt-2 text-xs text-muted-foreground">
                        {c.id} · v{c.version} · {c.publisher} · 能力：{(c.permissions || []).join(', ') || '无'}
                    </div>
                    {c.packageUrl && !(data.installed || []).includes(c.id) &&
                        <div className="mt-3"><Btn variant="primary" onClick={() => installRemote(c)}>安装</Btn></div>}
                </div>
            ))}
        </div>
        <div className={card}>
            <h2 className="mb-1 font-semibold">安装插件包</h2>
            <p className="mb-3 text-sm text-muted-foreground">粘贴签名插件包 JSON（manifest + code + signature）。</p>
            <TextArea rows={6} value={pkgText} onChange={(e: Json) => setPkgText(e.target.value)}
                placeholder='{"manifest": {...}, "code": "...", "signature": "...", "publisherPublicKey": "..."}' />
            <label className="mt-3 flex items-center gap-2 text-sm">
                <Check checked={allowUntrusted} onChange={setAllowUntrusted} ariaLabel="允许未信任包" />
                我确认安装未签名/未信任发布者的包（能力仍逐项审批）
            </label>
            <div className="mt-3"><Btn variant="primary" onClick={install}>验证并安装</Btn></div>
        </div>
        <div className={card}>
            <h2 className="mb-1 font-semibold">信任的发布者</h2>
            <p className="mb-3 text-sm text-muted-foreground">名单内发布者签名的包显示为「已验证」。</p>
            {(data.trustedPublishers || []).map((p: Json) => (
                <div key={p.publicKey} className="flex items-center gap-3 border-b border-border py-2 text-sm last:border-0">
                    <span className="font-medium">{p.name}</span>
                    <code className="min-w-0 flex-1 truncate font-mono text-xs text-muted-foreground">{p.publicKey}</code>
                    <Btn variant="danger" onClick={() => removePublisher(p.publicKey)}>移除</Btn>
                </div>
            ))}
            <div className="mt-3 flex flex-wrap gap-2">
                <TextInput className="max-w-48" placeholder="发布者名称" value={pubForm.name}
                    onChange={(e: Json) => setPubForm({ ...pubForm, name: e.target.value })} />
                <TextInput className="min-w-72 flex-1" placeholder="Ed25519 公钥（hex）" value={pubForm.publicKey}
                    onChange={(e: Json) => setPubForm({ ...pubForm, publicKey: e.target.value })} />
                <Btn onClick={addPublisher}>加入信任名单</Btn>
            </div>
            {identity && <div className="mt-4 text-sm text-muted-foreground">
                本实例公钥（给别人加入信任名单用）：
                <code className="mt-1 block break-all rounded bg-muted p-2 font-mono text-xs">{identity}</code>
            </div>}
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
        <h1 className="text-[26px] font-semibold tracking-tight">插件（Lumen 沙箱）</h1>
        <div className="overflow-auto rounded-xl border bg-card text-card-foreground shadow-sm">
            <table className="w-full text-sm"><thead><tr className="border-b text-left ">
                <th className="p-3">插件</th><th className="p-3">类型</th><th className="p-3">状态</th>
                <th className="p-3">提供</th><th className="p-3">权限</th><th className="p-3" /></tr></thead>
                <tbody>{(composition?.plugins || []).map((p: Json) => (
                    <tr key={p.id} className="border-b last:border-0 ">
                        <td className="p-3 font-medium">{p.id}</td><td className="p-3">{p.kind}</td>
                        <td className="p-3"><span className={badge}>{p.state}</span></td>
                        <td className="p-3 text-xs">{(p.provides || []).join(', ')}</td>
                        <td className="p-3 text-xs text-muted-foreground">{(p.permissions || []).join(', ')}</td>
                        <td className="p-3">{p.kind === 'sandbox' && (
                            p.state === 'Active'
                                ? <Btn onClick={() => toggle(p.id, 'disable')}>禁用</Btn>
                                : <Btn variant="primary" onClick={() => toggle(p.id, 'enable')}>启用</Btn>)}</td>
                    </tr>))}</tbody></table>
        </div>
        <div className={card}>
            <h2 className="mb-3 font-semibold">插件页面（Schema UI）</h2>
            <div className="flex flex-wrap gap-2">
                {(composition?.pages || []).map((key: string) =>
                    <Btn variant="ghost" key={key} className={pageKey === key ? primary : btn} onClick={() => openPage(key)}>{key}</Btn>)}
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

function AiPluginGen({ notify }: Json) {
    const [promptText, setPromptText] = useState('做一个库存预警插件，低库存产品在后台提醒');
    const [plugins, setPlugins] = useState<Json[]>([]);
    const [detail, setDetail] = useState<Json>(null);
    const [approved, setApproved] = useState<Record<string, boolean>>({});
    const [refineText, setRefineText] = useState('');
    const load = useCallback(async () => {
        try { setPlugins((await api('/admin-api/v1/ai/plugins')).items || []); }
        catch (e: Json) { notify(e.message); }
    }, []);
    useEffect(() => { load(); }, [load]);
    const show = async (id: string) => {
        try {
            const d = await api(`/admin-api/v1/ai/plugins/${id}`);
            setDetail(d);
            const init: Record<string, boolean> = {};
            (d.plugin.permissions || []).forEach((c: string) => { init[c] = true; });
            setApproved(init);
        } catch (e: Json) { notify(e.message); }
    };
    return <div className={card}>
        <h2 className="mb-2 font-semibold">AI 生成插件</h2>
        <p className="mb-3 text-sm text-muted-foreground">
            聊天描述需求 → 生成 manifest + 代码 → 静态检查 → Lumen 沙箱试运行 → 你审批权限后热安装。
            生成插件与第三方插件同一套沙箱规则，重启后自动恢复已安装的。</p>
        <div className="flex gap-2">
            <TextInput  value={promptText} onChange={(e) => setPromptText(e.target.value)} />
            <Btn variant="primary" onClick={async () => {
                try {
                    notify('生成中（生成 + 静态检查 + 沙箱试运行）…');
                    const r = await api('/admin-api/v1/ai/plugins/generate',
                        { method: 'POST', body: { prompt: promptText } });
                    notify(`已生成 ${r.plugin.name}（${r.plugin.source === 'llm' ? 'LLM' : '模拟'}），试运行${r.plugin.trial?.ok ? '通过' : '未通过'}`);
                    await load(); show(r.plugin.id);
                } catch (e: Json) { notify(e.message); }
            }}>生成插件</Btn>
        </div>
        <div className="mt-4 space-y-2">
            {plugins.map((p: Json) => <div key={p.id}
                className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border p-3 ">
                <div>
                    <span className="font-medium">{p.name}</span>
                    <span className="ml-2 rounded-full bg-muted px-2 py-0.5 text-xs ">
                        {p.status === 'installed' ? '已安装' : p.status === 'disabled' ? '已禁用' : '草稿'}</span>
                    <span className="ml-1 text-xs text-muted-foreground">{p.source === 'llm' ? 'LLM 生成' : '模拟生成'}</span>
                    <div className="text-xs text-muted-foreground">{p.id} · {p.description}</div>
                    <div className="text-xs text-muted-foreground">
                        工具 {(p.tools || []).map((t: Json) => t.name).join(', ')} · 权限 {(p.permissions || []).join(', ') || '无'}
                        {' · '}试运行 {p.trial?.ok ? '✓' : '✗'}</div>
                </div>
                <div className="flex gap-1">
                    <Btn onClick={() => show(p.id)}>查看/审批</Btn>
                    {p.status === 'installed' && <Btn onClick={async () => {
                        await api(`/admin-api/v1/ai/plugins/${p.id}/disable`, { method: 'POST', body: {} });
                        load(); notify('已禁用');
                    }}>禁用</Btn>}
                    <Btn variant="danger" onClick={async () => {
                        await api(`/admin-api/v1/ai/plugins/${p.id}`, { method: 'DELETE' });
                        setDetail(null); load(); notify('已删除');
                    }}>删除</Btn>
                </div>
            </div>)}
            {!plugins.length && <div className="text-sm text-muted-foreground">还没有生成插件，上面描述一个试试。</div>}
        </div>
        {detail && <div className="mt-4 rounded-lg border border-border p-4 ">
            <h3 className="font-semibold">{detail.plugin.name} <span className="text-xs text-muted-foreground">{detail.plugin.id}</span></h3>
            {(detail.plugin.issues || []).length > 0 && <div className="mt-2 rounded bg-red-50 p-2 text-sm text-red-700 dark:bg-red-950">
                静态检查问题：{detail.plugin.issues.join('；')}</div>}
            <div className="mt-2 text-sm">
                沙箱试运行：{detail.plugin.trial?.ok
                    ? `✓ ${detail.plugin.trial.tool} 返回 ${detail.plugin.trial.sample}`
                    : `✗ ${detail.plugin.trial?.error || ''}`}
            </div>
            <div className="mt-3">
                <div className="mb-1 text-sm font-medium">权限审批（安装前逐项确认）</div>
                {(detail.plugin.permissionDetails || []).map((pd: Json) => <label key={pd.cap}
                    className="mr-4 inline-flex items-center gap-1 text-sm">
                    <Check ariaLabel={pd.cap} checked={!!approved[pd.cap]} onChange={(checked: boolean) => setApproved({ ...approved, [pd.cap]: checked })} />
                    {pd.cap}（{pd.description}）</label>)}
            </div>
            <div className="mt-3 flex flex-wrap gap-2">
                <Btn variant="primary" onClick={async () => {
                    try {
                        await api(`/admin-api/v1/ai/plugins/${detail.plugin.id}/install`,
                            { method: 'POST', body: { approvedCaps: Object.keys(approved).filter((k) => approved[k]) } });
                        notify('已安装，插件页面与工具即时生效'); load(); show(detail.plugin.id);
                    } catch (e: Json) { notify(e.message); }
                }}>批准并安装</Btn>
                <Btn onClick={async () => {
                    const r = await api(`/admin-api/v1/ai/plugins/${detail.plugin.id}/export`);
                    navigator.clipboard?.writeText(JSON.stringify(r, null, 2));
                    notify('已复制导出包（plugin.json + index.js）');
                }}>导出</Btn>
            </div>
            <div className="mt-3 flex gap-2">
                <TextInput  placeholder="迭代修改，如：阈值改成 100，再加总库存"
                    value={refineText} onChange={(e) => setRefineText(e.target.value)} />
                <Btn onClick={async () => {
                    try {
                        notify('迭代生成中…');
                        await api(`/admin-api/v1/ai/plugins/${detail.plugin.id}/refine`,
                            { method: 'POST', body: { prompt: refineText } });
                        notify('已迭代为新草稿，重新审批安装'); load(); show(detail.plugin.id);
                    } catch (e: Json) { notify(e.message); }
                }}>迭代</Btn>
            </div>
            <details className="mt-3">
                <summary className="cursor-pointer text-sm text-muted-foreground">查看生成代码</summary>
                <pre className="mt-2 max-h-80 overflow-auto rounded bg-muted/50 p-3 text-xs ">{detail.code}</pre>
                <pre className="mt-2 max-h-60 overflow-auto rounded bg-muted/50 p-3 text-xs ">
                    {JSON.stringify(detail.manifest, null, 2)}</pre>
            </details>
        </div>}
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
        <div>
            <h1 className="text-[26px] font-semibold tracking-tight">AI 服务商与生成</h1>
            <p className="mt-1 text-sm text-muted-foreground">配置模型服务商后，AI 生成页面 / 插件与内容工具将走真实 LLM；未配置时使用本地模拟。</p>
        </div>
        <div className={card}>
            <h2 className="mb-1 text-base font-semibold tracking-tight">服务商配置</h2><p className="mb-4 text-sm text-muted-foreground">点预设快速填充，再填 API Key 保存。</p>
            <div className="mb-3 flex flex-wrap gap-2">
                {presets.map((p: Json) => <Btn variant="ghost" key={p.id} className={btn} onClick={() => applyPreset(p)}>{p.name}</Btn>)}
            </div>
            <div className="grid gap-3 md:grid-cols-3">
                {[['id', 'ID'], ['name', '名称'], ['baseUrl', 'Base URL'], ['model', '模型'],
                  ['apiKey', 'API Key（留空用环境变量）'], ['apiKeyEnv', 'Key 环境变量名']]
                    .map(([k, t]) => <div key={k}><label className={label}>{t}</label>
                        <TextInput  type={k === 'apiKey' ? 'password' : 'text'} value={form[k] || ''}
                            onChange={(e) => setForm({ ...form, [k]: e.target.value })} /></div>)}
                <div><label className={label}>协议</label>
                    <SelectBox ariaLabel="AI 协议" value={form.type}
                        onChange={(v: string) => setForm({ ...form, type: v })}
                        options={[
                            { value: 'openai-compatible', label: 'OpenAI 兼容' },
                            { value: 'anthropic', label: 'Anthropic' },
                        ]} /></div>
                <div><label className={label}>Temperature</label>
                    <TextInput type="number" step="0.1"  value={form.temperature}
                        onChange={(e) => setForm({ ...form, temperature: Number(e.target.value) })} /></div>
                <div><label className={label}>Max Tokens</label>
                    <TextInput type="number"  value={form.maxTokens}
                        onChange={(e) => setForm({ ...form, maxTokens: Number(e.target.value) })} /></div>
            </div>
            <Btn variant="primary" className="mt-3" onClick={async () => {
                try {
                    const exists = providers.some((p) => p.id === form.id);
                    if (exists) await api(`/admin-api/v1/ai/providers/${form.id}`, { method: 'PATCH', body: form });
                    else await api('/admin-api/v1/ai/providers', { method: 'POST', body: form });
                    notify('服务商已保存'); load();
                } catch (e: Json) { notify(e.message); }
            }}>保存服务商</Btn>
            <div className="mt-4 space-y-2">
                {providers.map((p: Json) => <div key={p.id}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border p-3 ">
                    <div>
                        <span className="font-medium">{p.name}</span>
                        {defaultId === p.id && <span className="ml-2 rounded-full bg-emerald-100 px-2 py-0.5 text-xs text-emerald-700">默认</span>}
                        <div className="text-xs text-muted-foreground">{p.baseUrl} · {p.model} · Key {p.hasKey ? p.apiKeyMasked : '未配置'}</div>
                    </div>
                    <div className="flex gap-1">
                        <Btn onClick={() => setForm({ ...form, ...p, apiKey: '' })}>编辑</Btn>
                        <Btn onClick={async () => {
                            try {
                                const r = await api(`/admin-api/v1/ai/providers/${p.id}/test`, { method: 'POST', body: {} });
                                notify(`连接成功：${r.model} 回复「${r.reply}」`);
                            } catch (e: Json) { notify(e.message); }
                        }}>测试连接</Btn>
                        {defaultId !== p.id && <Btn onClick={async () => {
                            await api(`/admin-api/v1/ai/providers/${p.id}`, { method: 'PATCH', body: { isDefault: true } });
                            load(); notify('已设为默认');
                        }}>设为默认</Btn>}
                        <Btn variant="danger" onClick={async () => {
                            await api(`/admin-api/v1/ai/providers/${p.id}`, { method: 'DELETE' }); load();
                        }}>删除</Btn>
                    </div>
                </div>)}
                {!providers.length && <div className="text-sm text-muted-foreground">
                    未配置服务商时 AI 走模拟；也可设环境变量 AI_BASE_URL / AI_API_KEY / AI_MODEL。</div>}
            </div>
            {usage && <div className="mt-3 text-sm text-muted-foreground">
                用量：{usage.calls} 次调用 · prompt {usage.totalPromptTokens} tokens · completion {usage.totalCompletionTokens} tokens</div>}
        </div>
        <AiPluginGen notify={notify} />
        <div className={card}>
            <h2 className="mb-3 font-semibold">AI 对话测试</h2>
            <div className="flex gap-2">
                <TextInput  value={chatPrompt} onChange={(e) => setChatPrompt(e.target.value)} />
                <Btn variant="primary" onClick={async () => {
                    try {
                        const r = await api('/admin-api/v1/ai/chat', { method: 'POST', body: { prompt: chatPrompt } });
                        setChatReply(`${r.text}\n\n— ${r.provider} / ${r.model}（${r.usage.promptTokens}+${r.usage.completionTokens} tokens）`);
                        load();
                    } catch (e: Json) { notify(e.message); }
                }}>发送</Btn>
            </div>
            {chatReply && <pre className="mt-3 whitespace-pre-wrap rounded bg-muted/50 p-3 text-sm ">{chatReply}</pre>}
        </div>
        <div className={card}>
            <h2 className="mb-2 font-semibold">AI 生成页面</h2>
            <p className="mb-3 text-sm text-muted-foreground">聊天生成 Schema UI 页面：配置服务商后由 LLM 生成，生成物过同一校验器与权限复检；未配置时走模拟生成。</p>
            <div className="flex gap-2">
                <TextInput  value={promptText} onChange={(e) => setPromptText(e.target.value)} />
                <Btn variant="primary" onClick={async () => {
                    try {
                        const r = await callTool('ai.generate_page', { prompt: promptText }, role);
                        setSchema(r.schema);
                        notify(`已生成（${r.source === 'llm' ? 'LLM' : '模拟'}，${r.validation.nodes} 节点，校验通过）`);
                        load();
                    } catch (e: Json) { notify(e.message); }
                }}>生成</Btn>
            </div>
            {schema && <div className="mt-4"><SchemaPage schema={schema} role={role} notify={notify} /></div>}
        </div>
    </div>;
}

/* ---------- 认证与主壳 ---------- */
const b64urlToBuf = (s: string) => {
    const pad = '='.repeat((4 - s.length % 4) % 4);
    const raw = atob(s.replace(/-/g, '+').replace(/_/g, '/') + pad);
    return Uint8Array.from(raw, (c) => c.charCodeAt(0)).buffer;
};
const bufToB64url = (buf: ArrayBuffer) => {
    const bytes = new Uint8Array(buf);
    let bin = '';
    bytes.forEach((b) => { bin += String.fromCharCode(b); });
    return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
};

function AuthGate({ onDone, notify }: Json) {
    const [setupRequired, setSetupRequired] = useState<boolean | null>(null);
    const [form, setForm] = useState({ email: '', password: '', displayName: '', setupToken: '' });
    const [setupStep, setSetupStep] = useState(1);
    const [siteForm, setSiteForm] = useState({ name: '', locale: 'zh-CN', theme: 'trade-basic' });
    const [mode, setMode] = useState('login');
    const [mfaToken, setMfaToken] = useState('');
    const [mfaCode, setMfaCode] = useState('');
    const [methods, setMethods] = useState<Json>({});
    useEffect(() => {
        api('/admin-api/v1/auth/status').then((d) => setSetupRequired(d.setupRequired)).catch(() => setSetupRequired(false));
        api('/admin-api/v1/auth/methods').then(setMethods).catch(() => {});
        const params = new URLSearchParams(location.search);
        if (params.get('code') && params.get('state')) {
            api('/admin-api/v1/auth/oidc/callback', { method: 'POST',
                body: { code: params.get('code'), state: params.get('state') } })
                .then((r) => {
                    localStorage.removeItem('cms-token'); // 会话已由 HttpOnly Cookie 承载
                    history.replaceState(null, '', location.pathname);
                    onDone(r.user);
                })
                .catch((e: Json) => notify(`OIDC 登录失败：${e.message}`));
        }
    }, []);
    const passkeyLogin = async () => {
        try {
            const { challengeId, options } = await api(
                '/admin-api/v1/auth/passkey/login-options',
                { method: 'POST', body: { email: form.email } });
            const cred: Json = await navigator.credentials.get({ publicKey: {
                ...options,
                challenge: b64urlToBuf(options.challenge),
                allowCredentials: (options.allowCredentials || []).map((c: Json) => ({
                    type: 'public-key', id: b64urlToBuf(c.id) })),
            } });
            const r = await api('/admin-api/v1/auth/passkey/login', { method: 'POST', body: {
                challengeId,
                credential: { id: cred.id, response: {
                    clientDataJSON: bufToB64url(cred.response.clientDataJSON),
                    authenticatorData: bufToB64url(cred.response.authenticatorData),
                    signature: bufToB64url(cred.response.signature),
                } },
            } });
            localStorage.removeItem('cms-token'); // 会话已由 HttpOnly Cookie 承载
            onDone(r.user);
        } catch (e: Json) { notify(e.message || 'Passkey 登录取消'); }
    };
    const oidcLogin = async () => {
        try {
            const r = await api('/admin-api/v1/auth/oidc/login');
            location.href = r.url;
        } catch (e: Json) { notify(e.message); }
    };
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
            if (mode === 'mfa') {
                const r = await api('/admin-api/v1/auth/mfa', { method: 'POST',
                    body: { mfaToken, code: mfaCode } });
                localStorage.removeItem('cms-token'); // 会话已由 HttpOnly Cookie 承载
                onDone(r.user); return;
            }
            const path = setupRequired ? '/admin-api/v1/auth/setup' : '/admin-api/v1/auth/login';
            const r = await api(path, { method: 'POST', body: form });
            if (r.mfaRequired) { setMfaToken(r.mfaToken); setMode('mfa'); return; }
            localStorage.removeItem('cms-token'); // 会话已由 HttpOnly Cookie 承载
            if (setupRequired) {
                // 安装向导第二步：站点名 / 默认语言 / 主题
                try {
                    const site = await api(apiBase);
                    await api(apiBase, { method: 'PATCH', body: {
                        ...site, name: siteForm.name || site.name,
                        defaultLocale: siteForm.locale,
                        locales: Array.from(new Set([siteForm.locale, 'en', 'zh-CN'])),
                    } });
                    await api('/admin-api/v1/theme', { method: 'PUT',
                        body: { active: siteForm.theme } });
                } catch { /* 向导设置失败不阻塞进入后台 */ }
            }
            onDone(r.user);
        } catch (e: Json) { notify(e.message); }
    };
    return <div className="relative flex min-h-screen items-center justify-center overflow-hidden bg-background p-4">
        <div aria-hidden className="pointer-events-none absolute inset-0 bg-[radial-gradient(ellipse_60%_50%_at_50%_-10%,oklch(0.87_0.065_274/0.45),transparent)]" />
        <div className="relative w-full max-w-sm space-y-4 rounded-2xl border bg-card p-7 shadow-[0_16px_48px_-16px_rgb(15_23_42/0.18)]">
            <div className="space-y-3 text-center">
                <div className="mx-auto flex size-11 items-center justify-center rounded-xl bg-primary text-primary-foreground shadow-sm">
                    <Blocks className="size-6" />
                </div>
                <div>
                    <h1 className="text-xl font-semibold tracking-tight">Lumen CMS</h1>
                    <p className="mt-1 text-sm text-muted-foreground">{setupRequired ? `首次运行向导 · 第 ${setupStep} / 2 步` : '登录后台继续'}</p>
                </div>
            </div>
            {mode === 'mfa' ? <>
                <p className="text-center text-sm text-muted-foreground">输入验证器 App 的 6 位验证码（或恢复码）</p>
                <TextInput placeholder="6 位验证码" value={mfaCode} autoFocus
                    onChange={(e) => setMfaCode(e.target.value)} />
            </> : <>
            {(!setupRequired || setupStep === 1) && <>
            <TextInput  placeholder="邮箱" value={form.email}
                onChange={(e) => setForm({ ...form, email: e.target.value })} />
            {mode !== 'forgot' && <TextInput type="password"  placeholder="密码（≥8 位）" value={form.password}
                onChange={(e) => setForm({ ...form, password: e.target.value })} />}
            </>}
            {setupRequired && setupStep === 1 && <>
                <TextInput  placeholder="显示名" value={form.displayName}
                    onChange={(e) => setForm({ ...form, displayName: e.target.value })} />
                <TextInput  placeholder="Setup Token（若服务端设置了 CMS_SETUP_TOKEN）" value={form.setupToken}
                    onChange={(e) => setForm({ ...form, setupToken: e.target.value })} />
            </>}
            {setupRequired && setupStep === 2 && <>
                <TextInput placeholder="站点名称" value={siteForm.name} autoFocus
                    onChange={(e) => setSiteForm({ ...siteForm, name: e.target.value })} />
                <SelectBox ariaLabel="默认语言" value={siteForm.locale}
                    onChange={(v: string) => setSiteForm({ ...siteForm, locale: v })}
                    options={[{ value: 'zh-CN', label: '简体中文' }, { value: 'en', label: 'English' }]} />
                <SelectBox ariaLabel="主题" value={siteForm.theme}
                    onChange={(v: string) => setSiteForm({ ...siteForm, theme: v })}
                    options={[{ value: 'trade-basic', label: '通用站主题' },
                        { value: 'blog-essay', label: '博客主题' }]} />
            </>}
            {mode === 'reset' && <TextInput  placeholder="重置 token" value={form.setupToken}
                onChange={(e) => setForm({ ...form, setupToken: e.target.value })} />}
            </>}
            {setupRequired && setupStep === 1
                ? <Btn variant="primary" className="w-full" onClick={() => {
                    if (!form.email.includes('@') || form.password.length < 8) {
                        notify('请填写有效邮箱与 ≥8 位密码'); return;
                    }
                    setSetupStep(2);
                }}>下一步：站点设置</Btn>
                : <Btn variant="primary" className="w-full" onClick={submit}>
                    {setupRequired ? '完成安装并进入后台' : mode === 'mfa' ? '验证并登录' : mode === 'forgot' ? '发送重置' : mode === 'reset' ? '重置密码' : '登录'}</Btn>}
            {setupRequired && setupStep === 2 &&
                <Btn variant="ghost" className="w-full" onClick={() => setSetupStep(1)}>返回上一步</Btn>}
            {!setupRequired && mode === 'login' && <div className="space-y-2">
                <Btn className="w-full" onClick={passkeyLogin}>使用 Passkey 登录</Btn>
                {methods.oidc && <Btn className="w-full" onClick={oidcLogin}>使用 OIDC 单点登录</Btn>}
            </div>}
            {!setupRequired && <div className="flex justify-between text-sm">
                <Btn variant="ghost" className="text-primary" onClick={() => setMode(mode === 'forgot' ? 'login' : 'forgot')}>
                    {mode === 'forgot' ? '返回登录' : '忘记密码'}</Btn>
                <span className="text-muted-foreground">邀请链接可直接打开接受</span>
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
    const [palette, setPalette] = useState(false);
    const [dark, setDark] = useState(false);
    const notify = useCallback((msg: string) => notifyToast(msg), []);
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
    useEffect(() => { if (user) { reloadSchema(); refreshComposition().catch(() => {}); } }, [user, reloadSchema]);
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
    const navSections: { label: string; items: { view: string; label: string; icon: Json }[] }[] = useMemo(() => {
        const content = (schema?.postTypes || [])
            .filter((pt: Json) => pt.slug !== 'site_settings')
            .map((pt: Json) => ({
            view: pt.kind === 'singleton' ? `singleton:${pt.slug}` : `content:${pt.slug}`,
            label: pt.pluralName, icon: FileText,
        }));
        return [
            { label: '概览', items: [{ view: 'dashboard', label: 'Dashboard', icon: Gauge },
                { view: 'analytics', label: '数据与归因', icon: BarChart3 },
                { view: 'i18n', label: '多语言', icon: Globe },
                { view: 'seo', label: 'SEO / GEO', icon: Gauge }] },
            { label: '内容', items: [...content,
                { view: 'media', label: '媒体库', icon: ImageIcon },
                { view: 'schema', label: '内容模型', icon: Layers }] },
            { label: 'AI 与接入', items: [
                { view: 'ai', label: 'AI 服务商', icon: Sparkles },
                { view: 'agents', label: 'AI Agents', icon: Bot },
                { view: 'api-keys', label: 'API Keys', icon: KeyRound },
                { view: 'plugins', label: '插件', icon: Puzzle },
                { view: 'marketplace', label: '插件市场', icon: Store },
                { view: 'changesets', label: '变更审核', icon: ClipboardCheck },
                { view: 'rag', label: '知识检索', icon: BookOpen },
                { view: 'mcp-servers', label: '外部 MCP', icon: Plug },
                { view: 'forms', label: '表单', icon: ClipboardCheck }] },
            { label: '站点', items: [
                { view: 'appearance', label: '外观', icon: Palette },
                { view: 'visibility', label: 'Visibility', icon: Globe },
                { view: 'operations', label: '运维', icon: Activity },
                { view: 'settings', label: '站点设置', icon: SettingsIcon },
                { view: 'team', label: '团队', icon: Users },
                { view: 'account', label: '账号', icon: UserRound }] },
        ];
    }, [schema]);
    // 插件菜单（contributes.menus）：一级 + 子菜单（parent）+ 设置子项，合并进侧边栏
    const mergedSections = useMemo(() => {
        const sections = navSections.map((sec) => ({ label: sec.label, items: [...sec.items] as Json[] }));
        const menus = [...(composition?.menus || [])].sort((a: Json, b: Json) => (a.order ?? 50) - (b.order ?? 50));
        const topLevel = menus.filter((m: Json) => !m.parent);
        const children = menus.filter((m: Json) => m.parent);
        const push = (section: string, item: Json) => {
            const sec = sections.find((x) => x.label === section);
            if (sec) sec.items.push(item);
            else sections.push({ label: section, items: [item] });
        };
        for (const m of topLevel) {
            push(m.section || '插件', {
                view: `plugin:${m.page}`, label: m.label,
                icon: pluginIcons[m.icon] || Puzzle, order: m.order ?? 50,
            });
            for (const c of children.filter((x: Json) => x.plugin === m.plugin && x.parent === m.id)) {
                push(m.section || '插件', {
                    view: `plugin:${c.page}`, label: c.label, child: true,
                    icon: pluginIcons[c.icon] || Puzzle, order: c.order ?? 50,
                });
            }
            if ((composition?.pluginSettings || []).includes(m.plugin)) {
                push(m.section || '插件', {
                    view: `plugin-settings:${m.plugin}`, label: '设置', child: true,
                    icon: SettingsIcon, order: 99,
                });
            }
        }
        return sections;
    }, [navSections, composition]);
    const nav = mergedSections.flatMap((sec) => sec.items);

    if (!checked) return <div className="p-8 text-muted-foreground">加载中…</div>;
    if (!user) return <>
        <AuthGate onDone={(u: Json) => setUser(u)} notify={notify} />
        <Toasts />
    </>;

    const renderView = () => {
        if (view.startsWith('plugin-settings:')) {
            return <PluginSettings pluginId={view.slice(16)} notify={notify} />;
        }
        if (view.startsWith('plugin:')) {
            const pageKey = view.slice(7);
            const menu = (composition?.menus || []).find((m: Json) => m.page === pageKey);
            return <PluginPage pageKey={pageKey} title={menu?.label || '插件'} role={role} notify={notify} />;
        }
        if (view === 'dashboard') return <Dashboard schema={schema} composition={composition} role={role} go={setView} notify={notify} />;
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
            case 'appearance': return <Appearance notify={notify} />;
            case 'analytics': return <Analytics notify={notify} />;
            case 'i18n': return <I18n notify={notify} go={setView} />;
            case 'seo': return <SeoGeo notify={notify} go={setView} />;
            case 'settings': return <Settings notify={notify} reloadSchema={reloadSchema} />;
            case 'account': return <Account user={user} notify={notify} />;
            case 'marketplace': return <Marketplace notify={notify} />;
            case 'changesets': return <ChangeSets notify={notify} />;
            case 'rag': return <Rag notify={notify} />;
            case 'mcp-servers': return <McpServers notify={notify} />;
            case 'forms': return <Forms notify={notify} />;
            case 'plugins': return <Plugins composition={composition} role={role} notify={notify}
                refreshComposition={refreshComposition} />;
            case 'ai': return <AiGenerate role={role} notify={notify} />;
            default: return <Dashboard schema={schema} composition={composition} role={role} go={setView} notify={notify} />;
        }
    };

    return <div className="min-h-screen bg-background text-foreground">
        <div className="flex">
            <aside className="sticky top-0 flex h-screen w-[260px] shrink-0 flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground">
                <div className="flex items-center gap-3 px-4 pt-5 pb-4">
                    <div className="flex size-9 items-center justify-center rounded-lg bg-primary text-primary-foreground shadow-sm">
                        <Blocks className="size-5" />
                    </div>
                    <div className="min-w-0">
                        <div className="truncate text-[15px] font-semibold tracking-tight">Lumen CMS</div>
                        <div className="truncate text-xs text-muted-foreground">{t('AI 原生 · 插件沙箱')}</div>
                    </div>
                </div>
                <div className="px-3 pb-2">
                    <button onClick={() => setPalette(true)}
                        className="flex h-9 w-full items-center gap-2 rounded-md border bg-background/60 px-3 text-sm text-muted-foreground shadow-xs transition-colors hover:bg-accent hover:text-foreground">
                        <Search className="size-4" />
                        <span className="flex-1 text-left">{t('搜索…')}</span>
                        <kbd className="pointer-events-none inline-flex h-5 items-center gap-1 rounded border bg-muted px-1.5 font-mono text-[10px] font-medium">⌘K</kbd>
                    </button>
                </div>
                <nav className="flex-1 overflow-y-auto px-3 pb-4">
                    {mergedSections.map((sec) => (
                        <div key={sec.label} className="mt-4 first:mt-2">
                            <div className="px-2 pb-1.5 text-[11px] font-medium tracking-wider text-muted-foreground/80 uppercase">{t(sec.label)}</div>
                            <div className="space-y-0.5">
                                {sec.items.map((it) => {
                                    const Icon = it.icon;
                                    const active = view === it.view;
                                    return <button key={it.view} onClick={() => setView(it.view)}
                                        className={`flex w-full items-center gap-2.5 rounded-md px-2.5 py-2 text-sm transition-colors ${(it as Json).child ? 'pl-9' : ''} ${active
                                            ? 'bg-sidebar-accent font-medium text-sidebar-accent-foreground shadow-[inset_0_0_0_1px_var(--sidebar-border)]'
                                            : 'text-foreground/70 hover:bg-sidebar-accent/60 hover:text-foreground'}`}>
                                        <Icon className={`size-4 shrink-0 ${active ? 'text-primary' : 'text-muted-foreground'}`} />
                                        <span className="truncate">{t(it.label)}</span>
                                    </button>;
                                })}
                            </div>
                        </div>
                    ))}
                </nav>
                <Separator />
                <div className="flex items-center gap-3 p-4">
                    <Avatar className="size-9">
                        <AvatarFallback className="bg-primary/10 text-sm font-semibold text-primary">
                            {(user.displayName || user.email || '?').slice(0, 1).toUpperCase()}
                        </AvatarFallback>
                    </Avatar>
                    <div className="min-w-0 flex-1">
                        <div className="truncate text-sm font-medium">{user.displayName || user.email}</div>
                        <div className="truncate text-xs text-muted-foreground">{user.email} · {user.role}</div>
                    </div>
                    <button aria-label="Switch admin language" title="中文 / English"
                        onClick={() => {
                            localStorage.setItem('cms-ui-lang', UI_LANG() === 'en' ? 'zh' : 'en');
                            location.reload();
                        }}
                        className="flex h-8 items-center justify-center rounded-md px-1.5 text-xs font-semibold text-muted-foreground transition-colors hover:bg-accent hover:text-foreground">
                        {UI_LANG() === 'en' ? '中文' : 'EN'}
                    </button>
                    <button aria-label="切换深色模式" onClick={() => setDark(!dark)}
                        className="flex size-8 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground">
                        {dark ? <Sun className="size-4" /> : <Moon className="size-4" />}
                    </button>
                    <button aria-label="登出" onClick={async () => {
                        await api('/admin-api/v1/auth/logout', { method: 'POST', body: {} }).catch(() => {});
                        localStorage.removeItem('cms-token'); setUser(null);
                    }} className="flex size-8 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground">
                        <LogOut className="size-4" />
                    </button>
                </div>
            </aside>
            <main className="min-w-0 flex-1">
                <div className="mx-auto w-full max-w-[1180px] px-8 py-8">
                    <PageErrorBoundary key={view}>{renderView()}</PageErrorBoundary>
                </div>
            </main>
        </div>
        <CommandPalette open={palette} onOpenChange={setPalette}
            items={nav.map((it) => ({ value: it.view, label: t(it.label), icon: <it.icon className="size-4" /> }))}
            onRun={(it: Json) => setView(it.value)} />
        <Toasts />
    </div>;
}
