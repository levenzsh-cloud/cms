"use strict";
/* 信任微内核：服务注册表 / fiber 生命周期 / effect 账本 / 事件总线 / 能力复检 / 审计
   对应架构文档 §14.3。功能不在内核里，内核只管装配与信任。 */

const EVENT_MODES = ["emit", "waterfall", "serial", "bail", "parallel"];

class Kernel {
  constructor() {
    this.services = new Map();   // ctx key -> {provider, impl}
    this.fibers = new Map();     // plugin id -> fiber
    this.events = new Map();     // name -> {mode, listeners:[{owner, fn}]}
    this.auditLog = [];
    this.tools = new Map();      // tool name -> {risk, cap, description, inputSchema, handler, owner}
    this.pages = new Map();      // "pluginId/pageId" -> {pluginId, page}
  }

  audit(actor, action, detail, ok = true) {
    this.auditLog.push({at: new Date().toISOString(), actor, action, detail, ok});
    if (this.auditLog.length > 500) this.auditLog.shift();
  }

  /* ---- 事件总线：五种分发模式 ---- */
  defineEvent(name, mode) {
    if (!EVENT_MODES.includes(mode)) throw new Error("未知事件模式 " + mode);
    if (!this.events.has(name)) this.events.set(name, {mode, listeners: []});
    return this.events.get(name);
  }
  on(owner, name, fn) {
    const ev = this.events.get(name) || this.defineEvent(name, "emit");
    const entry = {owner, fn};
    ev.listeners.push(entry);
    return () => { ev.listeners = ev.listeners.filter(l => l !== entry); };
  }
  async dispatch(name, payload) {
    const ev = this.events.get(name);
    if (!ev || ev.listeners.length === 0) return payload;
    const ls = [...ev.listeners];
    switch (ev.mode) {
      case "emit": for (const l of ls) { try { await l.fn(payload); } catch (e) { this.audit(l.owner, "event:" + name, String(e && e.message || e), false); } } return payload;
      case "parallel": await Promise.allSettled(ls.map(l => l.fn(payload))); return payload;
      case "serial": { const out = []; for (const l of ls) out.push(await l.fn(payload)); return out; }
      case "bail": for (const l of ls) { const r = await l.fn(payload); if (r !== undefined) return r; } return undefined;
      case "waterfall": {
        let i = 0;
        const next = async (p) => {
          if (i >= ls.length) return p;
          const l = ls[i++];
          return l.fn(p, (np) => next(np === undefined ? p : np));
        };
        return next(payload);
      }
    }
  }

  /* ---- 插件装配：fiber 生命周期 ---- */
  async registerPlugin(manifest, apply, opts = {}) {
    const fiber = {
      id: manifest.id, manifest, apply,
      trust: opts.trust || "sandbox",          // native | sandbox | declarative
      state: "PENDING", effects: [], error: null,
      provides: manifest.provides || [], requires: manifest.requires || [],
    };
    this.fibers.set(manifest.id, fiber);
    await this._tryActivate(fiber);
    return fiber;
  }
  _depsReady(fiber) { return fiber.requires.every(k => this.services.has(k)); }
  async _tryActivate(fiber) {
    if (fiber.state === "ACTIVE" || fiber.state === "LOADING") return;
    if (!this._depsReady(fiber)) { fiber.state = "PENDING"; return; }
    fiber.state = "LOADING";
    const ctx = this._makeCtx(fiber);
    try {
      await fiber.apply(ctx);
      fiber.state = "ACTIVE"; fiber.error = null;
      this.audit("kernel", "plugin.activate", fiber.id);
    } catch (e) {
      fiber.state = "FAILED"; fiber.error = String(e && e.message || e);
      await this._runDisposers(fiber);
      this.audit("kernel", "plugin.activate", fiber.id + ": " + fiber.error, false);
      return;
    }
    // 新服务就绪可能解锁等待中的插件
    for (const f of this.fibers.values()) if (f.state === "PENDING") await this._tryActivate(f);
  }
  async _runDisposers(fiber) {
    const effects = fiber.effects.splice(0).reverse();
    for (const ef of effects) {
      try { await ef.dispose(); } catch (e) { this.audit("kernel", "effect.dispose", fiber.id + "/" + ef.label + ": " + e.message, false); }
    }
  }
  async disablePlugin(id) {
    const fiber = this.fibers.get(id);
    if (!fiber || fiber.state === "DISPOSED") return false;
    fiber.state = "UNLOADING";
    await this._runDisposers(fiber);
    fiber.state = "DISPOSED";
    this.audit("kernel", "plugin.disable", id);
    // 依赖它的插件随之卸载回 PENDING
    for (const f of this.fibers.values()) {
      if (f.state === "ACTIVE" && !this._depsReady(f)) {
        f.state = "UNLOADING"; await this._runDisposers(f); f.state = "PENDING";
        this.audit("kernel", "plugin.pending", f.id + "（依赖消失）");
      }
    }
    return true;
  }
  async enablePlugin(id) {
    const fiber = this.fibers.get(id);
    if (!fiber) return false;
    fiber.state = "PENDING";
    await this._tryActivate(fiber);
    return fiber.state === "ACTIVE";
  }

  _makeCtx(fiber) {
    const kernel = this;
    const effect = (label, dispose) => { fiber.effects.push({label, dispose}); return dispose; };
    return {
      id: fiber.id,
      effect,
      provide(key, impl) {
        if (kernel.services.has(key)) throw new Error("服务已被占用: " + key);
        kernel.services.set(key, {provider: fiber.id, impl});
        effect("provide:" + key, () => {
          const cur = kernel.services.get(key);
          if (cur && cur.provider === fiber.id) kernel.services.delete(key);
        });
      },
      get(key) {
        const s = kernel.services.get(key);
        if (!s) throw new Error("服务不存在: " + key);
        return s.impl;
      },
      on(event, fn) {
        const off = kernel.on(fiber.id, event, fn);
        effect("on:" + event, off);
        return off;
      },
      defineEvent(name, mode) { kernel.defineEvent(name, mode); },
      dispatch(name, payload) { return kernel.dispatch(name, payload); },
      registerTool(name, def) {
        if (kernel.tools.has(name)) throw new Error("工具已被占用: " + name);
        kernel.tools.set(name, {...def, owner: fiber.id});
        effect("tool:" + name, () => { kernel.tools.delete(name); });
      },
      registerPage(page) {
        const key = fiber.id + "/" + page.id;
        kernel.pages.set(key, {pluginId: fiber.id, page});
        effect("page:" + page.id, () => { kernel.pages.delete(key); });
      },
      audit(action, detail, ok) { kernel.audit(fiber.id, action, detail, ok); },
    };
  }

  /* ---- 能力复检与工具执行：一切能力调用的唯一入口 ---- */
  authorize(toolName, actor) {
    const tool = this.tools.get(toolName);
    if (!tool) return {ok: false, reason: "未知工具 " + toolName};
    if (actor.pluginCaps && !actor.pluginCaps.includes(tool.cap))
      return {ok: false, reason: "插件未获能力 " + tool.cap};
    if (!actor.userCaps.includes(tool.cap))
      return {ok: false, reason: "当前用户无能力 " + tool.cap};
    return {ok: true, tool};
  }
  async callTool(toolName, params, actor) {
    const auth = this.authorize(toolName, actor);
    if (!auth.ok) {
      this.audit(actor.label, "tool:" + toolName, "拒绝：" + auth.reason, false);
      const err = new Error(auth.reason); err.code = "FORBIDDEN"; throw err;
    }
    const result = await auth.tool.handler(params || {}, actor);
    this.audit(actor.label, "tool:" + toolName, JSON.stringify(params || {}).slice(0, 200));
    return result;
  }

  /* ---- 组装树导出（等价 dsh --dump-config） ---- */
  dumpComposition() {
    return {
      services: [...this.services.entries()].map(([key, s]) => ({key, provider: s.provider})),
      plugins: [...this.fibers.values()].map(f => ({
        id: f.id, version: f.manifest.version, trust: f.trust, state: f.state,
        provides: f.provides, requires: f.requires,
        permissions: f.manifest.permissions || [],
        effects: f.effects.map(e => e.label), error: f.error,
      })),
      tools: [...this.tools.entries()].map(([name, t]) =>
        ({name, risk: t.risk, cap: t.cap, owner: t.owner})),
      pages: [...this.pages.keys()],
      events: [...this.events.entries()].map(([name, e]) =>
        ({name, mode: e.mode, listeners: e.listeners.map(l => l.owner)})),
    };
  }
}

const ROLE_CAPS = {
  admin:  ["content:read","content:write","content:publish","inquiry:read","inquiry:write","settings:write","ai:generate","plugin:manage"],
  editor: ["content:read","content:write","inquiry:read","inquiry:write","ai:generate"],
  viewer: ["content:read","inquiry:read"],
};

module.exports = {Kernel, ROLE_CAPS, EVENT_MODES};
