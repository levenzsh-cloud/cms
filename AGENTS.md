# AGENTS.md

- 后台 UI 基于 shadcn/ui（new-york 风格，zinc + indigo 主色）：组件源码在
  `app/resources/js/components/ui/`（Radix 原语 + cva + lucide 图标），
  设计令牌在 `app/resources/css/app.css` 的 CSS 变量里，配置见 `app/components.json`。
  页面级适配层在 `app/resources/js/components/kit.tsx`（Btn/TextInput/SelectBox 等）。
- 不要手写 role=listbox/menu/dialog/tablist/switch 等 Radix 已提供的组件；
  新控件优先按 shadcn 方式加到 `components/ui/`。
- 每个控件要有可访问名称（label 或 aria-label）；危险操作要二次确认。
