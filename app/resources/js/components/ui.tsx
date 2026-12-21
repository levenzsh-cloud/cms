/* 后台 UI 适配层：基于 @ui-sdk/react（vercel-labs/ui）。
   组件无样式，行为（键盘/焦点/ARIA/弹窗）由 ui-sdk 提供，
   外观由 Tailwind + @ui-sdk/core/web.css 的 --ui-* tokens 决定。 */
import React from 'react';
import { Button } from '@ui-sdk/react/button';
import { Input } from '@ui-sdk/react/input';
import { Textarea } from '@ui-sdk/react/textarea';
import { Checkbox, CheckboxIndicator } from '@ui-sdk/react/checkbox';
import { Switch, SwitchThumb } from '@ui-sdk/react/switch';
import {
    Select, SelectContent, SelectItem, SelectTrigger, SelectValue,
} from '@ui-sdk/react/select';
import { Tabs, TabsList, TabsTab } from '@ui-sdk/react/tabs';
import {
    Toast, ToastClose, ToastDescription, ToastRegion, ToastTitle, createToaster,
} from '@ui-sdk/react/toast';
import {
    Command, CommandEmpty, CommandInput, CommandItem, CommandList,
} from '@ui-sdk/react/command';
import {
    Dialog, DialogBackdrop, DialogContent, DialogTitle,
} from '@ui-sdk/react/dialog';

type Json = any;

export const btnCls = 'inline-flex items-center justify-center gap-1 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-sm hover:bg-slate-50 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-900 dark:hover:bg-slate-800';
export const primaryCls = 'inline-flex items-center justify-center gap-1 rounded-lg bg-indigo-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-indigo-500 disabled:opacity-50';
export const dangerCls = 'inline-flex items-center justify-center gap-1 rounded-lg border border-red-300 bg-white px-3 py-1.5 text-sm text-red-600 hover:bg-red-50 disabled:opacity-50 dark:bg-slate-900';
export const inputCls = 'w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm dark:border-slate-700 dark:bg-slate-900';
export const labelCls = 'mb-1 block text-sm font-medium text-slate-700 dark:text-slate-300';
export const cardCls = 'rounded-xl border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-slate-900';

export function Btn({ variant = 'default', className = '', ...props }:
    React.ButtonHTMLAttributes<HTMLButtonElement> & { variant?: string }) {
    const base = variant === 'primary' ? primaryCls : variant === 'danger' ? dangerCls : variant === 'ghost' ? '' : btnCls;
    return <Button className={`${base} ${className}`} {...(props as Json)} />;
}

export function TextInput({ onChange, className = '', ...props }:
    Omit<React.InputHTMLAttributes<HTMLInputElement>, 'onChange'> &
    { onChange?: (e: { target: { value: string } }) => void }) {
    return (
        <Input
            className={`${inputCls} ${className}`}
            onValueChange={(value: string) => onChange?.({ target: { value } })}
            {...(props as Json)}
            value={props.value == null ? undefined : String(props.value)}
        />
    );
}

export function TextArea({ onChange, className = '', ...props }:
    Omit<React.TextareaHTMLAttributes<HTMLTextAreaElement>, 'onChange'> &
    { onChange?: (e: { target: { value: string } }) => void }) {
    return (
        <Textarea
            className={`${inputCls} ${className}`}
            onValueChange={(value: string) => onChange?.({ target: { value } })}
            {...(props as Json)}
            value={props.value == null ? undefined : String(props.value)}
        />
    );
}

export function SelectBox({ value, onChange, options, ariaLabel, placeholder, className = '' }: Json) {
    return (
        <Select
            placeholder={placeholder || '请选择'}
            value={value === '' || value == null ? null : String(value)}
            onValueChange={(v: Json) => onChange(v ?? '')}
        >
            <SelectTrigger aria-label={ariaLabel || '选择'} className={`${inputCls} ${className} flex items-center justify-between`}>
                <SelectValue />
            </SelectTrigger>
            <SelectContent className="z-50 max-h-72 overflow-auto rounded-lg border border-slate-200 bg-white p-1 shadow-lg dark:border-slate-700 dark:bg-slate-900">
                {(options || []).map((o: Json) => (
                    <SelectItem
                        key={String(o.value)}
                        value={String(o.value)}
                        className="cursor-pointer rounded-md px-2 py-1.5 text-sm outline-none data-[highlighted]:bg-slate-100 dark:data-[highlighted]:bg-slate-800"
                    >
                        {o.label ?? o.value}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    );
}

export function Check({ checked, onChange, ariaLabel }: Json) {
    return (
        <Checkbox
            aria-label={ariaLabel || '勾选'}
            checked={!!checked}
            onCheckedChange={(next: Json) => onChange(next === true)}
            className="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded border border-slate-400 bg-white data-[checked]:border-indigo-600 data-[checked]:bg-indigo-600 data-[checked]:text-white dark:bg-slate-900"
        >
            <CheckboxIndicator>
                <svg viewBox="0 0 12 12" className="h-3 w-3" fill="none" stroke="currentColor" strokeWidth="2">
                    <path d="M2 6.5 4.8 9 10 3" />
                </svg>
            </CheckboxIndicator>
        </Checkbox>
    );
}

export function SwitchToggle({ checked, onChange, ariaLabel }: Json) {
    return (
        <Switch
            aria-label={ariaLabel || '开关'}
            checked={!!checked}
            onCheckedChange={(next: Json) => onChange(next === true)}
            className="inline-flex h-5 w-9 shrink-0 items-center rounded-full bg-slate-300 px-0.5 transition-colors data-[checked]:bg-indigo-600 dark:bg-slate-700"
        >
            <SwitchThumb className="h-4 w-4 rounded-full bg-white shadow transition-transform data-[checked]:translate-x-4" />
        </Switch>
    );
}

export function TabsBar({ value, onChange, items, ariaLabel }: Json) {
    return (
        <Tabs value={value} onValueChange={(v: Json) => v && onChange(v)}>
            <TabsList aria-label={ariaLabel || '标签页'} className="flex flex-wrap gap-1">
                {items.map((it: Json) => (
                    <TabsTab
                        key={it.value}
                        value={it.value}
                        className="rounded-full border border-slate-300 px-3 py-1 text-sm data-[selected]:border-indigo-600 data-[selected]:bg-indigo-600 data-[selected]:text-white dark:border-slate-700"
                    >
                        {it.label}
                    </TabsTab>
                ))}
            </TabsList>
        </Tabs>
    );
}

/* Toast：全局单例，notify() 兼容旧调用 */
export const toaster = createToaster();
export function notifyToast(message: string) {
    toaster(String(message));
}
export function Toasts() {
    return (
        <ToastRegion toaster={toaster} className="fixed bottom-4 right-4 z-[60] flex w-80 flex-col gap-2">
            {() => (
                <Toast className="flex items-start justify-between gap-2 rounded-xl bg-slate-900 px-4 py-3 text-sm text-white shadow-lg dark:bg-white dark:text-slate-900">
                    <div>
                        <ToastTitle />
                        <ToastDescription />
                    </div>
                    <ToastClose aria-label="关闭通知" className="opacity-60 hover:opacity-100">✕</ToastClose>
                </Toast>
            )}
        </ToastRegion>
    );
}

/* 命令面板：Dialog + Command（键盘导航/过滤由 ui-sdk 提供） */
export function CommandPalette({ open, onOpenChange, items, onRun }: Json) {
    return (
        <Dialog open={open} onOpenChange={(next: boolean) => onOpenChange(next)}>
            <DialogBackdrop className="fixed inset-0 z-50 bg-black/40" />
            <DialogContent className="fixed left-1/2 top-24 z-50 w-[min(560px,92vw)] -translate-x-1/2 rounded-2xl border border-slate-200 bg-white p-2 shadow-2xl dark:border-slate-700 dark:bg-slate-900">
                <DialogTitle className="sr-only">命令面板</DialogTitle>
                <Command>
                    <CommandInput
                        aria-label="搜索命令"
                        placeholder="搜索页面与操作…"
                        className="w-full rounded-lg border border-slate-200 px-3 py-2 text-sm outline-none dark:border-slate-700 dark:bg-slate-800"
                    />
                    <CommandEmpty className="px-3 py-4 text-sm text-slate-400">没有匹配的命令</CommandEmpty>
                    <CommandList className="mt-1 max-h-80 overflow-auto">
                        {items.map((it: Json) => (
                            <CommandItem
                                key={it.value}
                                value={it.value}
                                onSelect={() => { onOpenChange(false); onRun(it); }}
                                className="cursor-pointer rounded-lg px-3 py-2 text-sm data-[highlighted]:bg-slate-100 dark:data-[highlighted]:bg-slate-800"
                            >
                                {it.label}
                            </CommandItem>
                        ))}
                    </CommandList>
                </Command>
            </DialogContent>
        </Dialog>
    );
}
