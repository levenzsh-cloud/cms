# 安全

## 报告漏洞
请通过 GitHub Security Advisories 私下报告，或邮件联系维护者。
请勿在公开 issue 中披露未修复的漏洞细节。

## 安全模型摘要
- 插件运行在独立沙箱进程（Lumen JS 引擎），无文件/网络/进程访问；
  能力逐项审批，有效权限 = 插件批准能力 ∩ 触发用户权限，每次调用复检；
  死循环超时 kill，崩溃自动恢复。
- AI 生成的插件/页面先过静态检查与沙箱试运行，再经人工逐项审批才安装；
  AI 内容写入可开启 ChangeSet 审核（先审后发）。
- 密码 Argon2id 哈希；登录限流与锁定；TOTP 双因素、Passkey、OIDC SSO；
  会话为 HttpOnly Cookie + CSRF 双提交校验（生产请设 CMS_COOKIE_SECURE=1 并走 HTTPS）。
- 插件包 Ed25519 签名，签名不符一律拒绝；未签名/未信任发布者需显式确认。
- API Key 支持权限预设、速率与日配额、Agent 写入熔断。

## 部署清单
- HTTPS + CMS_COOKIE_SECURE=1；CMS_RP_ID 设为实际域名（Passkey）。
- 首装设置 CMS_SETUP_TOKEN；生产不要设置 CMS_ALLOW_ROLE_HEADER。
- 定期备份（运维 → 备份恢复 + 媒体目录同步）。
