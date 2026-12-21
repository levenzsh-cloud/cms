// @vitest-environment jsdom
import React from 'react';
import { cleanup, render, screen } from '@testing-library/react';
import { createAgent } from '@ui-sdk/react/agent';
import { afterEach, expect, test } from 'vitest';
import { Btn, SelectBox, TabsBar, TextInput } from './ui';

// jsdom stubs ui-sdk 组件需要的浏览器 API
globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
} as never;
Element.prototype.scrollIntoView ??= () => {};
Element.prototype.hasPointerCapture ??= () => false;
Element.prototype.setPointerCapture ??= () => {};
Element.prototype.releasePointerCapture ??= () => {};

afterEach(cleanup);

function Fixture() {
    const [name, setName] = React.useState('');
    const [role, setRole] = React.useState('editor');
    const [tab, setTab] = React.useState('all');
    return (
        <div>
            <label>
                项目名称
                <TextInput aria-label="项目名称" value={name}
                    onChange={(e) => setName(e.target.value)} />
            </label>
            <SelectBox ariaLabel="角色" value={role} onChange={setRole}
                options={[
                    { value: 'admin', label: '管理员' },
                    { value: 'editor', label: '编辑' },
                ]} />
            <TabsBar ariaLabel="状态" value={tab} onChange={setTab}
                items={[
                    { value: 'all', label: '全部' },
                    { value: 'draft', label: '草稿' },
                ]} />
            <Btn variant="primary">保存项目</Btn>
        </div>
    );
}

test('agent 能找到并操作后台控件', async () => {
    const agent = createAgent();
    render(<Fixture />);
    const components = agent.snapshot().filter(
        (entry: any) => !entry.offPage
            && entry.component !== 'more' && entry.component !== 'closed',
    );
    for (const entry of components) {
        expect(entry.label, `${entry.component} ${entry.ref} 没有名称`).toBeTruthy();
    }
    const labels = components.map((entry: any) => entry.label);
    for (const label of ['项目名称', '角色', '保存项目']) {
        expect(labels, `缺少 ${label}`).toContain(label);
    }
    const result = await agent.act({
        steps: [
            { ref: '项目名称', action: 'setValue', args: ['Atlas'] },
            { ref: '角色', action: 'setValue', args: ['管理员'] },
        ],
    } as never);
    expect(result.ok, (result as any).error?.message).toBe(true);
    expect(screen.getByLabelText<HTMLInputElement>('项目名称').value).toBe('Atlas');
});
