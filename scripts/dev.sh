#!/usr/bin/env bash
# 一条命令本地跑起来：构建后端 + 前端、补 .env/APP_KEY、启动服务。
# 用法：./scripts/dev.sh          # 构建并启动 http://localhost:8000
#       CMS_DEV_NO_SERVE=1 ./scripts/dev.sh   # 只构建/检查，不启动
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

# rustup 装的 cargo 常不在 PATH 里
command -v cargo >/dev/null 2>&1 || export PATH="$HOME/.cargo/bin:$PATH"
for cmd in cargo node npm; do
  command -v "$cmd" >/dev/null 2>&1 || { echo "缺少 $cmd，请先安装（需要 Rust >= 1.99、Node >= 22）" >&2; exit 1; }
done
echo "cargo: $(cargo --version) | node: $(node -v)"

echo "==> cargo build --workspace"
cargo build --workspace

echo "==> 前端依赖 + 构建（拉了新代码后这步不能省，否则后台没样式）"
(cd app && npm install && npm run build)

# .env / APP_KEY：只补缺失，绝不覆盖已有密钥
if [ ! -f app/.env ]; then
  cp app/.env.example app/.env
  echo "==> 已从 app/.env.example 创建 app/.env"
fi
if ! grep -q '^APP_KEY=.\+' app/.env; then
  echo "==> 生成 APP_KEY"
  (cd app && ../target/debug/cms-app key:generate)
fi

if [ "${CMS_DEV_NO_SERVE:-}" = "1" ]; then
  echo "==> 检查完成（未启动）。启动：./scripts/dev.sh"
  exit 0
fi
echo "==> 启动 http://localhost:8000 （Ctrl+C 停止）"
# 本地演示：允许 x-role 头（生产部署请勿设置此变量）
export CMS_ALLOW_ROLE_HEADER="${CMS_ALLOW_ROLE_HEADER:-1}"
cd app && exec ../target/debug/cms-app serve
