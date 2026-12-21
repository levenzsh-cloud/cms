import { useCallback, useEffect, useState } from 'react';

/* Schema UI 渲染器（React 宿主组件）+ CMS 后台。
   插件页面是声明式 Schema，由宿主组件渲染；动作只能调用 Tool Registry。 */

type Json = any;

async function callTool(name: string, params: Json, role: string): Promise<Json> {
    const r = await fetch(`/api/tools/${encodeURIComponent(name)}`, {
        method: 'POST',
        headers: { 'content-type': 'application/json', 'x-role': role },
        body: JSON.stringify({ params }),
    });
    const j = await r.json();
    if (!j.ok) throw new Error(j.error);
    return j.result;
}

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
    const a = resolve(m[1], scope);
    const b = Number(m[3]);
    return { '>': a > b, '<': a < b, '>=': a >= b, '<=': a <= b, '==': a === b, '!=': a !== b }[m[2] as string] ?? true;
}

const badgeCls = 'inline-block rounded-full bg-slate-100 px-2 py-0.5 text-xs';
const btnCls = 'rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-sm hover:bg-slate-50';
const primaryCls = 'rounded-lg bg-indigo-600 px-3 py-1.5 text-sm text-white hover:bg-indigo-500';

function SchemaNode({ node, scope, role, refresh }: { node: Json; scope: Json; role: string; refresh: () => void }) {
    if (!visible(node, scope)) return null;
    const kids = (node.children || []).map((c: Json, i: number) => (
        <SchemaNode key={i} node={c} scope={scope} role={role} refresh={refresh} />
    ));
    const act = async (action: Json, confirm?: Json) => {
        if (confirm && !window.confirm(confirm.title || '确认执行？')) return;
        try {
            const params: Json = {};
            for (const [k, v] of Object.entries(action.params || {})) params[k] = resolve(v, scope);
            const result = await callTool(action.tool, params, role);
            window.alert('完成：' + JSON.stringify(result).slice(0, 200));
            refresh();
        } catch (e: any) {
            window.alert('失败：' + e.message);
        }
    };
    switch (node.type) {
        case 'stack':
            return <div className="flex flex-col gap-4">{kids}</div>;
        case 'grid':
            return <div className={`grid gap-4 ${node.cols === 3 ? 'md:grid-cols-3' : 'md:grid-cols-2'}`}>{kids}</div>;
        case 'card':
            return (
                <div className="rounded-xl border border-slate-200 p-4">
                    {node.title && <h4 className="mb-3 font-semibold">{node.title}</h4>}
                    {kids}
                </div>
            );
        case 'text':
            return <div className={node.variant === 'muted' ? 'text-slate-500' : ''}>{String(resolve(node.value, scope) ?? '—')}</div>;
        case 'divider':
            return <hr className="border-slate-200" />;
        case 'alert':
            return <div className="rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-amber-800">{String(resolve(node.value, scope))}</div>;
        case 'stat-row':
            return (
                <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
                    {node.items.map((it: Json, i: number) => {
                        let v = resolve(it.value, scope);
                        if (it.format?.startsWith('number:') && v != null) v = Number(v).toFixed(Number(it.format.split(':')[1]));
                        return (
                            <div key={i} className="rounded-xl border border-slate-200 p-3">
                                <div className="text-2xl font-bold">{v ?? '—'}</div>
                                <div className="text-xs text-slate-500">{it.label}</div>
                            </div>
                        );
                    })}
                </div>
            );
        case 'progress': {
            const v = Number(resolve(node.value, scope)) || 0;
            const m = Number(resolve(node.max, scope)) || 100;
            return (
                <div>
                    <div className="text-xs text-slate-500">{node.label} {v} / {m}</div>
                    <div className="h-2 overflow-hidden rounded-full bg-slate-100">
                        <div className="h-full bg-indigo-600" style={{ width: `${Math.min(100, (v / m) * 100)}%` }} />
                    </div>
                </div>
            );
        }
        case 'chart': {
            const rows = resolve(node.source, scope) || [];
            const max = Math.max(...rows.map((r: Json) => r[node.valueField]), 1);
            return (
                <div className="flex h-36 items-end gap-2">
                    {rows.map((r: Json, i: number) => (
                        <div key={i} className="flex h-full flex-1 flex-col items-center justify-end gap-1">
                            <b className="text-xs">{r[node.valueField]}</b>
                            <div className="w-2/3 rounded-t bg-indigo-600" style={{ height: `${(r[node.valueField] / max) * 70}%` }} />
                            <span className="text-[11px] text-slate-500">{r[node.labelField]}</span>
                        </div>
                    ))}
                </div>
            );
        }
        case 'list': {
            const rows = resolve(node.source, scope) || [];
            return (
                <ul>
                    {rows.map((r: Json, i: number) => (
                        <li key={i} className="flex justify-between border-b border-slate-100 py-2">
                            <span>{r[node.titleField]} · {r[node.metaField] ?? ''}</span>
                            {node.badgeField && <span className={badgeCls}>{r[node.badgeField]}</span>}
                        </li>
                    ))}
                </ul>
            );
        }
        case 'table': {
            const rows = resolve(node.source, scope) || [];
            return (
                <table className="w-full text-sm">
                    <thead>
                        <tr>
                            {node.columns.map((c: Json) => (
                                <th key={c.field} className="border-b border-slate-200 p-2 text-left text-slate-500">{c.label}</th>
                            ))}
                            {node.rowActions?.length > 0 && <th className="border-b border-slate-200 p-2 text-left text-slate-500">操作</th>}
                        </tr>
                    </thead>
                    <tbody>
                        {rows.map((r: Json, i: number) => (
                            <tr key={i}>
                                {node.columns.map((c: Json) => {
                                    const v = r[c.field];
                                    if (c.component === 'score-badge') {
                                        const cls = v == null ? '' : v >= 80 ? 'bg-green-100 text-green-800' : v >= 60 ? 'bg-amber-100 text-amber-800' : 'bg-red-100 text-red-800';
                                        return (
                                            <td key={c.field} className="border-b border-slate-100 p-2">
                                                <span className={`${badgeCls} ${cls}`}>{v == null ? '未评分' : v}</span>
                                            </td>
                                        );
                                    }
                                    if (c.component === 'badge')
                                        return (
                                            <td key={c.field} className="border-b border-slate-100 p-2">
                                                <span className={badgeCls}>{v ?? '—'}</span>
                                            </td>
                                        );
                                    return (
                                        <td key={c.field} className="border-b border-slate-100 p-2">{v ?? '—'}</td>
                                    );
                                })}
                                {node.rowActions?.length > 0 && (
                                    <td className="border-b border-slate-100 p-2">
                                        {node.rowActions.map((a: Json, j: number) => (
                                            <button key={j} className={btnCls} onClick={() => act(a.action, a.confirm)}>
                                                {a.label}
                                            </button>
                                        ))}
                                    </td>
                                )}
                            </tr>
                        ))}
                    </tbody>
                </table>
            );
        }
        case 'button':
            return (
                <button className={node.variant === 'primary' ? primaryCls : btnCls} onClick={() => act(node.action, node.confirm)}>
                    {node.label}
                </button>
            );
        default:
            return <div className="text-slate-400">[未实现组件 {node.type}]</div>;
    }
}

function SchemaPage({ schema, role }: { schema: Json; role: string }) {
    const [data, setData] = useState<Json>({});
    const load = useCallback(async () => {
        const out: Json = {};
        for (const [name, q] of Object.entries<Json>(schema.data || {})) {
            try {
                out[name] = await callTool(q.query, q.params || {}, role);
            } catch {
                out[name] = {};
            }
        }
        setData(out);
    }, [schema, role]);
    useEffect(() => {
        void load();
    }, [load]);
    return (
        <div>
            <h3 className="mb-3 text-lg font-bold">{schema.title}</h3>
            <SchemaNode node={schema.layout} scope={{ data, state: schema.state || {}, context: {} }} role={role} refresh={load} />
        </div>
    );
}

export default function Admin({ composition, entries, generatedPages, role: initialRole }: Json) {
    const [role, setRole] = useState(initialRole || 'editor');
    const [comp, setComp] = useState(composition);
    const [pageKey, setPageKey] = useState<string | null>(null);
    const [pageSchema, setPageSchema] = useState<Json>(null);
    const [prompt, setPrompt] = useState('');

    const reloadComp = async () => {
        const r = await fetch('/api/composition');
        setComp(await r.json());
    };
    const togglePlugin = async (id: string, action: string) => {
        const r = await fetch(`/api/plugins/${encodeURIComponent(id)}/${action}`, {
            method: 'POST',
            headers: { 'x-role': role },
        });
        const j = await r.json();
        window.alert(j.ok ? '已' + (action === 'disable' ? '禁用' : '启用') : '失败：' + j.error);
        await reloadComp();
    };
    const openPage = async (key: string) => {
        // 页面 schema 经组装树不可得时从生成页/插件页接口取；这里用 composition.pages 列表 + 已知插件页由后端渲染数据
        setPageKey(key);
        const r = await fetch(`/api/composition`);
        const c = await r.json();
        setComp(c);
        // schema 本体通过 tool 不暴露；使用页面数据约定：请求后端页面 schema
        const s = await fetch(`/api/page-schema?key=${encodeURIComponent(key)}`, { headers: { 'x-role': role } });
        if (s.ok) setPageSchema(await s.json());
    };
    const generate = async () => {
        const r = await fetch('/api/ai/generate-page', {
            method: 'POST',
            headers: { 'content-type': 'application/json', 'x-role': role },
            body: JSON.stringify({ prompt }),
        });
        const j = await r.json();
        if (j.ok) {
            setPageKey('ai:' + j.result.schema.id);
            setPageSchema(j.result.schema);
        } else window.alert('生成失败：' + j.error);
    };
    const publish = async (id: number) => {
        try {
            await callTool('content.publish', { id }, role);
            window.location.reload();
        } catch (e: any) {
            window.alert('失败：' + e.message);
        }
    };

    return (
        <div className="min-h-screen bg-slate-100 text-slate-900">
            <header className="flex flex-wrap items-center gap-4 bg-slate-900 px-5 py-3 text-white">
                <b>Lumen CMS</b>
                <span className="text-sm text-slate-400">Rust 内核 · Lumen 插件 · 一切皆插件</span>
                <span className="flex-1" />
                <span className="text-sm">
                    角色{' '}
                    {['admin', 'editor', 'viewer'].map((r) => (
                        <button key={r} onClick={() => setRole(r)} className={`mx-1 ${role === r ? 'font-bold text-white' : 'text-slate-400'}`}>
                            {r}
                        </button>
                    ))}
                </span>
            </header>
            <main className="mx-auto max-w-6xl space-y-4 p-4">
                <section className="rounded-xl bg-white p-5">
                    <h2 className="mb-3 text-lg font-bold">插件（fiber 状态机）</h2>
                    <table className="w-full text-sm">
                        <thead>
                            <tr>{['插件', '信任', '状态', '提供', '依赖', '操作'].map((h) => (
                                <th key={h} className="border-b border-slate-200 p-2 text-left text-slate-500">{h}</th>
                            ))}</tr>
                        </thead>
                        <tbody>
                            {comp.plugins.map((p: Json) => (
                                <tr key={p.id}>
                                    <td className="border-b border-slate-100 p-2">{p.id} <span className="text-slate-400">v{p.version}</span></td>
                                    <td className="border-b border-slate-100 p-2">{p.trust}</td>
                                    <td className="border-b border-slate-100 p-2">
                                        <span className={`${badgeCls} ${p.state === 'ACTIVE' ? 'bg-green-100 text-green-800' : 'bg-amber-100 text-amber-800'}`}>{p.state}</span>
                                    </td>
                                    <td className="border-b border-slate-100 p-2">{p.provides.join(', ') || '—'}</td>
                                    <td className="border-b border-slate-100 p-2">{p.requires.join(', ') || '—'}</td>
                                    <td className="border-b border-slate-100 p-2">
                                        {p.state === 'ACTIVE' ? (
                                            <button className={btnCls} onClick={() => togglePlugin(p.id, 'disable')}>禁用</button>
                                        ) : (
                                            <button className={btnCls} onClick={() => togglePlugin(p.id, 'enable')}>启用</button>
                                        )}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                    <p className="mt-2 text-xs text-slate-500">禁用插件后其钩子 / Tool / 页面立即消失（effect 账本回滚）。启停需要 admin。</p>
                </section>

                <section className="rounded-xl bg-white p-5">
                    <h2 className="mb-3 text-lg font-bold">插件页面（Schema UI）</h2>
                    <div className="mb-3 flex flex-wrap gap-2">
                        {comp.pages.map((k: string) => (
                            <button key={k} className={pageKey === k ? primaryCls : btnCls} onClick={() => openPage(k)}>{k}</button>
                        ))}
                    </div>
                    <div className="mb-4 flex gap-2">
                        <input value={prompt} onChange={(e) => setPrompt(e.target.value)} placeholder="AI 生成页面，例如：做一个产品库存看板" className="w-96 rounded-lg border border-slate-200 px-3 py-1.5" />
                        <button className={primaryCls} onClick={generate}>生成</button>
                    </div>
                    {pageSchema && <SchemaPage schema={pageSchema} role={role} />}
                </section>

                <section className="rounded-xl bg-white p-5">
                    <h2 className="mb-3 text-lg font-bold">内容条目</h2>
                    <table className="w-full text-sm">
                        <thead>
                            <tr>{['ID', '类型', '标题', '状态', 'SEO', '操作'].map((h) => (
                                <th key={h} className="border-b border-slate-200 p-2 text-left text-slate-500">{h}</th>
                            ))}</tr>
                        </thead>
                        <tbody>
                            {entries.map((e: Json) => (
                                <tr key={e.id}>
                                    <td className="border-b border-slate-100 p-2">{e.id}</td>
                                    <td className="border-b border-slate-100 p-2">{e.type}</td>
                                    <td className="border-b border-slate-100 p-2">{e.title}</td>
                                    <td className="border-b border-slate-100 p-2"><span className={badgeCls}>{e.status}</span></td>
                                    <td className="border-b border-slate-100 p-2">{e.seoScore ?? '—'}</td>
                                    <td className="border-b border-slate-100 p-2">
                                        {e.status !== 'published' && (
                                            <button className={btnCls} onClick={() => publish(e.id)}>发布</button>
                                        )}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                    <p className="mt-2 text-xs text-slate-500">发布需要 content:publish（仅 admin）；发布前 SEO 插件钩子（Lumen 沙箱）自动补分。已生成页面 {generatedPages?.length ?? 0} 个。</p>
                </section>
            </main>
        </div>
    );
}
