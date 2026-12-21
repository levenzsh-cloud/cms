// @vitest-environment jsdom
import React from 'react';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, test } from 'vitest';
import { Btn, SelectBox, TabsBar, TextInput } from './kit';

// jsdom stubs Radix 组件需要的浏览器 API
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
                    onChange={(e: any) => setName(e.target.value)} />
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
            <span data-testid="state">{name}|{role}|{tab}</span>
        </div>
    );
}

test('shadcn 适配层控件可交互', () => {
    render(<Fixture />);
    fireEvent.change(screen.getByLabelText('项目名称'), { target: { value: 'Atlas' } });
    expect(screen.getByTestId('state').textContent).toContain('Atlas|editor|all');
    fireEvent.mouseDown(screen.getByRole('tab', { name: '草稿' }));
    expect(screen.getByTestId('state').textContent).toContain('|draft');
    expect(screen.getByRole('button', { name: '保存项目' })).toBeTruthy();
    expect(screen.getByLabelText('角色')).toBeTruthy();
});
