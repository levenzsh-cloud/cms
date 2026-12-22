#!/usr/bin/env python3
"""从 app/src/full.rs 的 dispatch 路由表生成 OpenAPI 3.1 规格。
路由模式形如 ("GET", [p, s]) if p == "auth" && s == "status"，
未绑定字面量的段视为路径参数。生成 docs/openapi.json。
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
src = (ROOT / "app/src/full.rs").read_text()

# dispatch 入口按平面分发：admin-api / agent / delivery 共用同一张表的前缀剥离，
# 这里以 admin-api 为主平面生成，agent/delivery 同构路径见文档说明。
pattern = re.compile(
    r'\("(?P<method>GET|POST|PATCH|PUT|DELETE)",\s*\[(?P<segs>[^\]]*)\]\)'
    r'(?:\s+if\s+(?P<guard>[^{]+?))?\s*=>'
)
paths: dict = {}
for m in pattern.finditer(src):
    segs = [s.strip() for s in m.group("segs").split(",") if s.strip()]
    guard = m.group("guard") or ""
    literals = dict(re.findall(r'(\w+)\s*==\s*"([^"]+)"', guard))
    parts = []
    params = []
    for seg in segs:
        if seg in literals:
            parts.append(literals[seg])
        elif seg.startswith('"'):
            parts.append(seg.strip('"'))
        else:
            name = {"p": "resource", "s": "sub", "s2": "sub2", "t": "action",
                    "id": "id", "slug": "slug", "pt": "postType"}.get(seg, seg)
            parts.append("{" + name + "}")
            params.append(name)
    if not parts:
        continue
    path = "/admin-api/v1/" + "/".join(parts)
    op = {
        "summary": f"{m.group('method')} {'/'.join(parts)}",
        "responses": {
            "200": {"description": "成功"},
            "401": {"description": "未登录"},
            "403": {"description": "权限不足"},
            "422": {"description": "校验失败"},
        },
    }
    if params:
        op["parameters"] = [
            {"name": p, "in": "path", "required": True,
             "schema": {"type": "string"}}
            for p in params
        ]
    if m.group("method") in ("POST", "PATCH", "PUT"):
        op["requestBody"] = {
            "content": {"application/json": {"schema": {"type": "object"}}}
        }
    paths.setdefault(path, {})[m.group("method").lower()] = op

spec = {
    "openapi": "3.1.0",
    "info": {
        "title": "Lumen CMS API",
        "version": "0.1.0",
        "description": "AI 原生 CMS 三平面 API。Admin 平面 /admin-api/v1（会话 Cookie 或 Bearer）；"
                       "Agent 平面 /agent/v1 与 Delivery 平面 /delivery/v1 同构子集（API Key）；"
                       "MCP 端点 POST /mcp（JSON-RPC）。本规格由 scripts/gen-openapi.py 从路由表生成。",
    },
    "servers": [{"url": "http://localhost:8000"}],
    "components": {
        "securitySchemes": {
            "bearer": {"type": "http", "scheme": "bearer"},
            "cookie": {"type": "apiKey", "in": "cookie", "name": "cms-session"},
        }
    },
    "security": [{"bearer": []}, {"cookie": []}],
    "paths": dict(sorted(paths.items())),
}
out = ROOT / "docs/openapi.json"
out.write_text(json.dumps(spec, ensure_ascii=False, indent=2) + "\n")
print(f"wrote {out}: {len(paths)} paths, "
      f"{sum(len(v) for v in paths.values())} operations")
if len(paths) < 50:
    sys.exit("路由解析数量异常，检查 dispatch 模式是否变化")
