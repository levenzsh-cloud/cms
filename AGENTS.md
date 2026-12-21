# AGENTS.md

- 后台 UI 基于 @ui-sdk/react（vercel-labs/ui）：使用前先读
  `app/node_modules/@ui-sdk/react/docs/llms.txt`，组件从各自入口导入
  （如 `@ui-sdk/react/select`），适配层在 `app/resources/js/components/ui.tsx`。
- 不要手写 role=listbox/menu/dialog/tablist/switch 等 ui-sdk 已提供的组件。
- 每个控件要有可访问名称（label 或 aria-label）；危险操作加 data-agent-confirm。
