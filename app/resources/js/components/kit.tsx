/* 后台页面适配层：基于 shadcn/ui 组件（components/ui/*，Radix + cva + lucide）。
   页面沿用 Btn/TextInput/SelectBox 等简写 API，底层全部是 shadcn 组件。 */
import React from 'react';
import { toast, Toaster } from 'sonner';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { Checkbox } from '@/components/ui/checkbox';
import { Switch } from '@/components/ui/switch';
import {
    Select, SelectContent, SelectItem, SelectTrigger, SelectValue,
} from '@/components/ui/select';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import {
    CommandDialog, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList,
} from '@/components/ui/command';
import { cn } from '@/lib/utils';

type Json = any;

/* 旧页面直接拼 className 的场景（btn/primary/card 等常量） */
export const btnCls = 'inline-flex h-9 items-center justify-center gap-2 whitespace-nowrap rounded-md border bg-background px-4 text-sm font-medium shadow-xs transition-colors hover:bg-accent hover:text-accent-foreground disabled:pointer-events-none disabled:opacity-50 dark:bg-input/30 dark:border-input';
export const primaryCls = 'inline-flex h-9 items-center justify-center gap-2 whitespace-nowrap rounded-md bg-primary px-4 text-sm font-medium text-primary-foreground shadow-xs transition-colors hover:bg-primary/90 disabled:pointer-events-none disabled:opacity-50';
export const dangerCls = 'inline-flex h-9 items-center justify-center gap-2 whitespace-nowrap rounded-md border border-destructive/40 bg-background px-4 text-sm font-medium text-destructive shadow-xs transition-colors hover:bg-destructive/10 disabled:pointer-events-none disabled:opacity-50';
export const inputCls = 'h-9 w-full min-w-0 rounded-md border border-input bg-transparent px-3 py-1 text-sm shadow-xs outline-none transition-[color,box-shadow] placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-ring/50 focus-visible:ring-[3px] dark:bg-input/30';
export const labelCls = 'mb-1.5 block text-sm font-medium leading-none text-foreground';
export const cardCls = 'rounded-xl border bg-card p-5 text-card-foreground shadow-sm';

const variantMap: Json = { default: 'outline', primary: 'default', danger: 'outline', ghost: 'ghost' };

export function Btn({ variant = 'default', className = '', ...props }:
    React.ButtonHTMLAttributes<HTMLButtonElement> & { variant?: string }) {
    return (
        <Button
            variant={variantMap[variant] || 'outline'}
            className={cn(variant === 'danger' && 'border-destructive/40 text-destructive hover:bg-destructive/10 hover:text-destructive', className)}
            {...(props as Json)}
        />
    );
}

export function TextInput({ className = '', ...props }: React.InputHTMLAttributes<HTMLInputElement>) {
    return <Input className={className} {...(props as Json)} value={props.value == null ? undefined : String(props.value)} />;
}

export function TextArea({ className = '', ...props }: React.TextareaHTMLAttributes<HTMLTextAreaElement>) {
    return <Textarea className={className} {...(props as Json)} value={props.value == null ? undefined : String(props.value)} />;
}

export function SelectBox({ value, onChange, options, ariaLabel, placeholder, className = '' }: Json) {
    return (
        <Select
            value={value === '' || value == null ? undefined : String(value)}
            onValueChange={(v: string) => onChange(v)}
        >
            <SelectTrigger aria-label={ariaLabel || '选择'} className={cn('w-full', className)}>
                <SelectValue placeholder={placeholder || '请选择'} />
            </SelectTrigger>
            <SelectContent>
                {(options || []).map((o: Json) => (
                    <SelectItem key={String(o.value)} value={String(o.value)}>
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
        />
    );
}

export function SwitchToggle({ checked, onChange, ariaLabel }: Json) {
    return (
        <Switch
            aria-label={ariaLabel || '开关'}
            checked={!!checked}
            onCheckedChange={(next: boolean) => onChange(next === true)}
        />
    );
}

export function TabsBar({ value, onChange, items, ariaLabel }: Json) {
    return (
        <Tabs value={value} onValueChange={(v: string) => v && onChange(v)}>
            <TabsList aria-label={ariaLabel || '标签页'} className="flex-wrap">
                {items.map((it: Json) => (
                    <TabsTrigger key={it.value} value={it.value} className="px-3">
                        {it.label}
                    </TabsTrigger>
                ))}
            </TabsList>
        </Tabs>
    );
}

/* Toast：sonner，notify() 兼容旧调用 */
export function notifyToast(message: string) {
    toast(String(message));
}
export function Toasts() {
    return <Toaster position="bottom-right" richColors closeButton />;
}

/* 命令面板：shadcn CommandDialog（cmdk） */
export function CommandPalette({ open, onOpenChange, items, onRun }: Json) {
    return (
        <CommandDialog
            open={open}
            onOpenChange={onOpenChange}
            title="命令面板"
            description="搜索页面与操作"
            className="top-[18vh] translate-y-0 sm:max-w-xl"
        >
            <CommandInput placeholder="搜索页面与操作…" />
            <CommandList>
                <CommandEmpty>没有匹配的命令</CommandEmpty>
                <CommandGroup heading="页面">
                    {items.map((it: Json) => (
                        <CommandItem
                            key={it.value}
                            value={`${it.label} ${it.value}`}
                            onSelect={() => { onOpenChange(false); onRun(it); }}
                        >
                            {it.icon}
                            <span>{it.label}</span>
                        </CommandItem>
                    ))}
                </CommandGroup>
            </CommandList>
        </CommandDialog>
    );
}
