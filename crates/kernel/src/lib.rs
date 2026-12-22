//! 信任微内核：服务注册表 / fiber 生命周期 / effect 账本 / 事件总线 /
//! 能力复检 / Tool Registry / 审计。功能不在内核里，内核只管装配与信任。
//! 对应架构文档 §14「一切皆插件 + 信任微内核」。

pub mod sandbox;
pub mod schema_ui;

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

pub type BoxFut<T> = Pin<Box<dyn Future<Output = T> + Send>>;
pub type ToolHandler =
    Arc<dyn Fn(Json, Actor) -> BoxFut<Result<Json, String>> + Send + Sync>;
pub type EventListener =
    Arc<dyn Fn(Json, Next) -> BoxFut<Result<Json, String>> + Send + Sync>;
pub type Next = Arc<dyn Fn(Json) -> BoxFut<Result<Json, String>> + Send + Sync>;
pub type ApplyFn = Arc<dyn Fn(&mut PluginCtx) -> Result<(), String> + Send + Sync>;

#[derive(Clone, Debug)]
pub struct Actor {
    pub label: String,
    pub role: String,
    pub user_caps: Vec<String>,
    pub plugin_caps: Option<Vec<String>>,
}

impl Actor {
    pub fn user(role: &str) -> Self {
        Self {
            label: format!("user:{role}"),
            role: role.to_string(),
            user_caps: role_caps(role).iter().map(|s| s.to_string()).collect(),
            plugin_caps: None,
        }
    }
}

/// 5 角色 RBAC（owner > admin > editor > writer > viewer），含旧 content:* 能力别名。
pub fn role_caps(role: &str) -> &'static [&'static str] {
    match role {
        "owner" => &[
            "content:read", "content:write", "content:publish", "inquiry:read",
            "inquiry:write", "settings:write", "ai:generate", "plugin:manage",
            "entry:read", "entry:create", "entry:edit_all", "entry:publish",
            "entry:delete", "media:read", "media:upload", "media:delete",
            "schema:read", "schema:manage", "api_key:manage", "user:manage",
            "audit:read", "site:manage", "org:manage",
        ],
        "admin" => &[
            "content:read", "content:write", "content:publish", "inquiry:read",
            "inquiry:write", "settings:write", "ai:generate", "plugin:manage",
            "entry:read", "entry:create", "entry:edit_all", "entry:publish",
            "entry:delete", "media:read", "media:upload", "media:delete",
            "schema:read", "schema:manage", "api_key:manage", "user:manage",
            "audit:read", "site:manage",
        ],
        "editor" => &[
            "content:read", "content:write", "content:publish", "inquiry:read",
            "inquiry:write", "ai:generate",
            "entry:read", "entry:create", "entry:edit_all", "entry:publish",
            "entry:delete", "media:read", "media:upload", "media:delete",
            "schema:read", "audit:read",
        ],
        "writer" => &[
            "content:read", "content:write", "inquiry:read", "ai:generate",
            "entry:read", "entry:create", "entry:edit_own",
            "media:read", "media:upload", "schema:read",
        ],
        _ => &["content:read", "inquiry:read", "entry:read", "media:read", "schema:read"],
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default)]
    pub provides: Vec<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub contributes: Contributes,
    /// 生命周期钩子工具：install（首次）/ upgrade（版本变化）/ uninstall（删除前）
    #[serde(default)]
    pub lifecycle: Lifecycle,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Lifecycle {
    #[serde(default)]
    pub install: String,
    #[serde(default)]
    pub upgrade: String,
    #[serde(default)]
    pub uninstall: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Contributes {
    #[serde(default)]
    pub hooks: Vec<HookContrib>,
    #[serde(default)]
    pub tools: Vec<ToolContrib>,
    #[serde(default)]
    pub pages: Vec<Json>,
    /// 后台一级菜单（WordPress add_menu_page 等价物）
    #[serde(default)]
    pub menus: Vec<MenuContrib>,
    /// 公开/受保护路由（挂载在 /p/{pluginId}/ 下，转发到插件工具）
    #[serde(default)]
    pub routes: Vec<RouteContrib>,
    /// 设置页 schema：{fields:[{key,label,type,default,options?}]}
    /// 宿主自动生成表单，值存插件 KV settings（ctx.kv.get('settings')）
    #[serde(default)]
    pub settings: Option<Json>,
    /// Dashboard 小部件：{id,title,page}，page 指向本插件 Schema 页
    #[serde(default)]
    pub widgets: Vec<WidgetContrib>,
    /// 内容区块：编辑器插入，前台按 template 渲染
    #[serde(default)]
    pub blocks: Vec<BlockContrib>,
    /// 自定义字段类型：基于内置 base 类型
    #[serde(default)]
    pub field_types: Vec<FieldTypeContrib>,
    /// 定时任务：宿主按 every_minutes 调用插件工具（能力仍受插件权限约束）
    #[serde(default)]
    pub cron: Vec<CronContrib>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CronContrib {
    pub id: String,
    /// 要调用的工具名（通常是本插件工具）
    pub tool: String,
    #[serde(default = "default_cron_minutes")]
    pub every_minutes: u64,
    #[serde(default)]
    pub description: String,
}
fn default_cron_minutes() -> u64 { 60 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlockContrib {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub description: String,
    /// [{key,label,type,default}] type: string|text|number|boolean
    #[serde(default)]
    pub fields: Vec<Json>,
    /// minijinja 模板，变量为字段值（自动转义）
    pub template: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FieldTypeContrib {
    pub id: String,
    pub label: String,
    /// string | text | number | select | boolean | color
    pub base: String,
    #[serde(default)]
    pub options: Vec<Json>,
    #[serde(default)]
    pub instruction: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WidgetContrib {
    pub id: String,
    pub title: String,
    pub page: String,
    #[serde(default = "default_menu_order")]
    pub order: i64,
}

/// 后台菜单贡献：label/icon/section/order 决定侧边栏呈现，page 指向 contributes.pages 的 id。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MenuContrib {
    pub id: String,
    pub label: String,
    #[serde(default = "default_menu_icon")]
    pub icon: String,
    #[serde(default = "default_menu_section")]
    pub section: String,
    #[serde(default = "default_menu_order")]
    pub order: i64,
    pub page: String,
    /// 可见所需能力（空 = 所有登录用户）
    #[serde(default)]
    pub cap: Option<String>,
    /// 父菜单 id（本插件内，子菜单缩进显示在父菜单下）
    #[serde(default)]
    pub parent: Option<String>,
}
fn default_menu_icon() -> String { "puzzle".to_string() }
fn default_menu_section() -> String { "插件".to_string() }
fn default_menu_order() -> i64 { 50 }

/// 路由贡献：path 形如 "/feed.xml"，实际地址 /p/{pluginId}/feed.xml，
/// 请求转发给本插件的 tool；tool 返回 {contentType, body} 则按原文输出，否则 JSON。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RouteContrib {
    pub path: String,
    pub tool: String,
    #[serde(default = "default_route_method")]
    pub method: String,
    /// true = 免登录公开（仍受插件能力 ∩ 工具能力约束）
    #[serde(default)]
    pub public: bool,
}
fn default_route_method() -> String { "GET".to_string() }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HookContrib {
    pub event: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolContrib {
    pub name: String,
    pub risk: String,
    pub cap: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum FiberState {
    Pending,
    Loading,
    Active,
    Unloading,
    Disposed,
    Failed,
}

pub struct ToolDef {
    pub risk: String,
    pub cap: String,
    pub description: String,
    pub owner: String,
    pub handler: ToolHandler,
}

struct Effect {
    label: String,
    dispose: Box<dyn FnOnce() + Send>,
}

struct Fiber {
    manifest: Manifest,
    apply: ApplyFn,
    trust: String,
    state: FiberState,
    effects: Vec<Effect>,
    error: Option<String>,
}

struct EventDef {
    mode: String,
    listeners: Vec<(String, EventListener)>,
}

#[derive(Default)]
struct State {
    services: HashMap<String, String>, // ctx key -> provider plugin id
    fibers: HashMap<String, Fiber>,
    fiber_order: Vec<String>,
    events: HashMap<String, EventDef>,
    tools: HashMap<String, Arc<ToolDef>>,
    pages: HashMap<String, (String, Json)>, // "plugin/page" -> (plugin, schema)
    menus: HashMap<String, (String, MenuContrib)>, // "plugin/menu" -> (owner, menu)
    routes: HashMap<String, (String, RouteContrib)>, // "plugin/path" -> (owner, route)
    settings: HashMap<String, Json>, // plugin -> settings schema
    widgets: HashMap<String, (String, WidgetContrib)>, // "plugin/widget" -> (owner, widget)
    blocks: HashMap<String, (String, BlockContrib)>,
    field_types: HashMap<String, (String, FieldTypeContrib)>,
    crons: HashMap<String, (String, CronContrib, Vec<String>)>,
    audit: Vec<Json>,
}

pub struct Kernel {
    state: Mutex<State>,
}

/// 插件装配上下文：一切注册都登记为可逆 effect。
pub struct PluginCtx {
    plugin_id: String,
    effects: Vec<Effect>,
    services: Vec<String>,
    tools: Vec<(String, Arc<ToolDef>)>,
    pages: Vec<(String, Json)>,
    menus: Vec<(String, MenuContrib)>,
    routes: Vec<(String, RouteContrib)>,
    settings_schema: Option<Json>,
    widgets: Vec<(String, WidgetContrib)>,
    blocks: Vec<(String, BlockContrib)>,
    field_types: Vec<(String, FieldTypeContrib)>,
    crons: Vec<(String, CronContrib)>,
    listeners: Vec<(String, EventListener)>,
    event_defs: Vec<(String, String)>,
    kernel: Arc<Kernel>,
}

impl PluginCtx {
    pub fn kernel(&self) -> Arc<Kernel> {
        self.kernel.clone()
    }
    pub fn provide(&mut self, key: &str) {
        self.services.push(key.to_string());
    }
    pub fn define_event(&mut self, name: &str, mode: &str) {
        self.event_defs.push((name.to_string(), mode.to_string()));
    }
    pub fn on(&mut self, event: &str, listener: EventListener) {
        self.listeners.push((event.to_string(), listener));
    }
    pub fn register_tool(&mut self, name: &str, risk: &str, cap: &str, desc: &str, handler: ToolHandler) {
        self.tools.push((
            name.to_string(),
            Arc::new(ToolDef {
                risk: risk.to_string(),
                cap: cap.to_string(),
                description: desc.to_string(),
                owner: self.plugin_id.clone(),
                handler,
            }),
        ));
    }
    pub fn register_page(&mut self, schema: Json) {
        let page_id = schema["id"].as_str().unwrap_or("page").to_string();
        self.pages.push((format!("{}/{page_id}", self.plugin_id), schema));
    }
    pub fn register_menu(&mut self, menu: MenuContrib) {
        self.menus.push((format!("{}/{}", self.plugin_id, menu.id), menu));
    }
    pub fn register_settings(&mut self, schema: Json) {
        self.settings_schema = Some(schema);
    }
    pub fn register_widget(&mut self, widget: WidgetContrib) {
        self.widgets.push((format!("{}/{}", self.plugin_id, widget.id), widget));
    }
    pub fn register_block(&mut self, block: BlockContrib) {
        self.blocks.push((format!("{}/{}", self.plugin_id, block.id), block));
    }
    pub fn register_field_type(&mut self, ft: FieldTypeContrib) {
        self.field_types.push((format!("{}/{}", self.plugin_id, ft.id), ft));
    }
    pub fn register_cron(&mut self, cron: CronContrib) {
        self.crons.push((format!("{}/{}", self.plugin_id, cron.id), cron));
    }
    pub fn register_route(&mut self, route: RouteContrib) {
        let path = route.path.trim_start_matches('/').to_string();
        self.routes.push((format!("{}/{path}", self.plugin_id), route));
    }
    pub fn effect(&mut self, label: &str, dispose: impl FnOnce() + Send + 'static) {
        self.effects.push(Effect {
            label: label.to_string(),
            dispose: Box::new(dispose),
        });
    }
}

impl Kernel {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State::default()),
        })
    }

    pub fn audit(&self, actor: &str, action: &str, detail: &str, ok: bool) {
        let mut st = self.state.lock().unwrap();
        st.audit.push(json!({
            "at": chrono_now(), "actor": actor, "action": action,
            "detail": detail, "ok": ok,
        }));
        if st.audit.len() > 500 {
            st.audit.remove(0);
        }
    }
    pub fn audit_log(&self) -> Vec<Json> {
        self.state.lock().unwrap().audit.clone()
    }

    pub fn register_plugin(
        self: &Arc<Self>,
        manifest: Manifest,
        trust: &str,
        apply: ApplyFn,
    ) -> FiberState {
        let id = manifest.id.clone();
        {
            let mut st = self.state.lock().unwrap();
            if !st.fibers.contains_key(&id) {
                st.fiber_order.push(id.clone());
            }
            st.fibers.insert(
                id.clone(),
                Fiber {
                    manifest,
                    apply,
                    trust: trust.to_string(),
                    state: FiberState::Pending,
                    effects: Vec::new(),
                    error: None,
                },
            );
        }
        self.try_activate(&id);
        self.fiber_state(&id)
    }

    pub fn fiber_state(&self, id: &str) -> FiberState {
        self.state
            .lock()
            .unwrap()
            .fibers
            .get(id)
            .map(|f| f.state)
            .unwrap_or(FiberState::Disposed)
    }

    fn deps_ready(&self, st: &State, requires: &[String]) -> bool {
        requires.iter().all(|k| st.services.contains_key(k))
    }

    fn try_activate(self: &Arc<Self>, id: &str) {
        let apply = {
            let mut st = self.state.lock().unwrap();
            let requires = match st.fibers.get(id) {
                Some(f) if !matches!(f.state, FiberState::Active | FiberState::Loading) => {
                    f.manifest.requires.clone()
                }
                _ => return,
            };
            if !self.deps_ready(&st, &requires) {
                if let Some(f) = st.fibers.get_mut(id) {
                    f.state = FiberState::Pending;
                }
                return;
            }
            let fiber = st.fibers.get_mut(id).unwrap();
            fiber.state = FiberState::Loading;
            fiber.apply.clone()
        };
        let mut ctx = PluginCtx {
            plugin_id: id.to_string(),
            effects: Vec::new(),
            services: Vec::new(),
            tools: Vec::new(),
            pages: Vec::new(),
            menus: Vec::new(),
            routes: Vec::new(),
            settings_schema: None,
            widgets: Vec::new(),
            blocks: Vec::new(),
            field_types: Vec::new(),
            crons: Vec::new(),
            listeners: Vec::new(),
            event_defs: Vec::new(),
            kernel: self.clone(),
        };
        match apply(&mut ctx) {
            Ok(()) => {
                let mut st = self.state.lock().unwrap();
                for (name, mode) in ctx.event_defs {
                    st.events.entry(name).or_insert(EventDef {
                        mode,
                        listeners: Vec::new(),
                    });
                }
                let mut effects = ctx.effects;
                for key in ctx.services {
                    st.services.insert(key.clone(), id.to_string());
                    effects.push(Effect {
                        label: format!("provide:{key}"),
                        dispose: Box::new(|| {}), // 服务移除由 disable 统一处理
                    });
                }
                for (name, tool) in ctx.tools {
                    effects.push(Effect {
                        label: format!("tool:{name}"),
                        dispose: Box::new(|| {}),
                    });
                    st.tools.insert(name, tool);
                }
                for (key, schema) in ctx.pages {
                    effects.push(Effect {
                        label: format!("page:{key}"),
                        dispose: Box::new(|| {}),
                    });
                    st.pages.insert(key, (id.to_string(), schema));
                }
                for (key, menu) in ctx.menus {
                    effects.push(Effect {
                        label: format!("menu:{key}"),
                        dispose: Box::new(|| {}),
                    });
                    st.menus.insert(key, (id.to_string(), menu));
                }
                for (key, route) in ctx.routes {
                    effects.push(Effect {
                        label: format!("route:{key}"),
                        dispose: Box::new(|| {}),
                    });
                    st.routes.insert(key, (id.to_string(), route));
                }
                if let Some(schema) = ctx.settings_schema {
                    effects.push(Effect {
                        label: format!("settings:{id}"),
                        dispose: Box::new(|| {}),
                    });
                    st.settings.insert(id.to_string(), schema);
                }
                for (key, widget) in ctx.widgets {
                    effects.push(Effect {
                        label: format!("widget:{key}"),
                        dispose: Box::new(|| {}),
                    });
                    st.widgets.insert(key, (id.to_string(), widget));
                }
                for (key, block) in ctx.blocks {
                    effects.push(Effect {
                        label: format!("block:{key}"),
                        dispose: Box::new(|| {}),
                    });
                    st.blocks.insert(key, (id.to_string(), block));
                }
                for (key, ft) in ctx.field_types {
                    effects.push(Effect {
                        label: format!("field_type:{key}"),
                        dispose: Box::new(|| {}),
                    });
                    st.field_types.insert(key, (id.to_string(), ft));
                }
                for (key, cron) in ctx.crons {
                    effects.push(Effect {
                        label: format!("cron:{key}"),
                        dispose: Box::new(|| {}),
                    });
                    let perms = st.fibers.get(id)
                        .map(|f| f.manifest.permissions.clone()).unwrap_or_default();
                    st.crons.insert(key, (id.to_string(), cron, perms));
                }
                for (event, listener) in ctx.listeners {
                    effects.push(Effect {
                        label: format!("on:{event}"),
                        dispose: Box::new(|| {}),
                    });
                    st.events
                        .entry(event)
                        .or_insert(EventDef {
                            mode: "emit".to_string(),
                            listeners: Vec::new(),
                        })
                        .listeners
                        .push((id.to_string(), listener));
                }
                if let Some(fiber) = st.fibers.get_mut(id) {
                    fiber.effects = effects;
                    fiber.state = FiberState::Active;
                    fiber.error = None;
                }
                drop(st);
                self.audit("kernel", "plugin.activate", id, true);
                // 新服务可能解锁等待者
                let pending: Vec<String> = {
                    let st = self.state.lock().unwrap();
                    st.fiber_order
                        .iter()
                        .filter(|fid| {
                            st.fibers
                                .get(*fid)
                                .map(|f| f.state == FiberState::Pending)
                                .unwrap_or(false)
                        })
                        .cloned()
                        .collect()
                };
                for pid in pending {
                    self.try_activate(&pid);
                }
            }
            Err(e) => {
                let mut st = self.state.lock().unwrap();
                if let Some(fiber) = st.fibers.get_mut(id) {
                    fiber.state = FiberState::Failed;
                    fiber.error = Some(e.clone());
                }
                drop(st);
                self.audit("kernel", "plugin.activate", &format!("{id}: {e}"), false);
            }
        }
    }

    pub fn disable_plugin(self: &Arc<Self>, id: &str) -> bool {
        let effects = {
            let mut st = self.state.lock().unwrap();
            let Some(fiber) = st.fibers.get_mut(id) else { return false };
            if fiber.state == FiberState::Disposed {
                return false;
            }
            fiber.state = FiberState::Unloading;
            let effects = std::mem::take(&mut fiber.effects);
            fiber.state = FiberState::Disposed;
            // 撤销全部注册（effect 账本）
            st.services.retain(|_, provider| provider != id);
            st.tools.retain(|_, t| t.owner != id);
            st.pages.retain(|_, (owner, _)| owner != id);
            st.menus.retain(|_, (owner, _)| owner != id);
            st.routes.retain(|_, (owner, _)| owner != id);
            st.settings.remove(id);
            st.widgets.retain(|_, (owner, _)| owner != id);
            st.blocks.retain(|_, (owner, _)| owner != id);
            st.field_types.retain(|_, (owner, _)| owner != id);
            st.crons.retain(|_, (owner, _, _)| owner != id);
            for ev in st.events.values_mut() {
                ev.listeners.retain(|(owner, _)| owner != id);
            }
            effects
        };
        for ef in effects.into_iter().rev() {
            (ef.dispose)();
        }
        self.audit("kernel", "plugin.disable", id, true);
        // 依赖者回落 PENDING
        let dependents: Vec<String> = {
            let st = self.state.lock().unwrap();
            st.fiber_order
                .iter()
                .filter(|fid| {
                    st.fibers
                        .get(*fid)
                        .map(|f| f.state == FiberState::Active && !self.deps_ready(&st, &f.manifest.requires))
                        .unwrap_or(false)
                })
                .cloned()
                .collect()
        };
        for dep in dependents {
            self.disable_plugin(&dep);
            let mut st = self.state.lock().unwrap();
            if let Some(f) = st.fibers.get_mut(&dep) {
                f.state = FiberState::Pending;
            }
            drop(st);
            self.audit("kernel", "plugin.pending", &format!("{dep}（依赖消失）"), true);
        }
        true
    }

    /// 彻底移除插件（禁用 + 删除 fiber），用于卸载/重装生成插件
    pub fn remove_plugin(self: &Arc<Self>, id: &str) -> bool {
        let existed = self.state.lock().unwrap().fibers.contains_key(id);
        if !existed {
            return false;
        }
        self.disable_plugin(id);
        {
            let mut st = self.state.lock().unwrap();
            st.fibers.remove(id);
            st.fiber_order.retain(|f| f != id);
        }
        self.audit("kernel", "plugin.remove", id, true);
        true
    }

    pub fn enable_plugin(self: &Arc<Self>, id: &str) -> bool {
        {
            let mut st = self.state.lock().unwrap();
            match st.fibers.get_mut(id) {
                Some(f) => f.state = FiberState::Pending,
                None => return false,
            }
        }
        self.try_activate(id);
        self.fiber_state(id) == FiberState::Active
    }

    /* ---- 事件分发：五模式 ---- */
    pub async fn dispatch(&self, name: &str, payload: Json) -> Result<Json, String> {
        let (mode, listeners) = {
            let st = self.state.lock().unwrap();
            match st.events.get(name) {
                Some(ev) => (ev.mode.clone(), ev.listeners.clone()),
                None => return Ok(payload),
            }
        };
        match mode.as_str() {
            "parallel" => {
                let futs: Vec<_> = listeners
                    .iter()
                    .map(|(_, l)| l(payload.clone(), noop_next()))
                    .collect();
                for f in futs {
                    let _ = f.await;
                }
                Ok(payload)
            }
            "serial" => {
                let mut out = Vec::new();
                for (_, l) in &listeners {
                    out.push(l(payload.clone(), noop_next()).await?);
                }
                Ok(Json::Array(out))
            }
            "bail" => {
                for (_, l) in &listeners {
                    let r = l(payload.clone(), noop_next()).await?;
                    if !r.is_null() {
                        return Ok(r);
                    }
                }
                Ok(Json::Null)
            }
            "waterfall" => {
                fn chain(
                    listeners: Vec<(String, EventListener)>,
                    idx: usize,
                ) -> Next {
                    Arc::new(move |payload: Json| {
                        let listeners = listeners.clone();
                        Box::pin(async move {
                            if idx >= listeners.len() {
                                return Ok(payload);
                            }
                            let listener = listeners[idx].1.clone();
                            listener(payload, chain(listeners, idx + 1)).await
                        })
                    })
                }
                chain(listeners, 0)(payload).await
            }
            _ => {
                // emit
                for (owner, l) in &listeners {
                    if let Err(e) = l(payload.clone(), noop_next()).await {
                        self.audit(owner, &format!("event:{name}"), &e, false);
                    }
                }
                Ok(payload)
            }
        }
    }

    /* ---- 能力复检与工具执行：一切能力调用的唯一入口 ---- */
    pub async fn call_tool(
        &self,
        name: &str,
        params: Json,
        actor: &Actor,
    ) -> Result<Json, String> {
        let tool = {
            let st = self.state.lock().unwrap();
            st.tools.get(name).cloned()
        };
        let Some(tool) = tool else {
            return Err(format!("未知工具 {name}"));
        };
        if let Some(caps) = &actor.plugin_caps {
            if !caps.contains(&tool.cap) {
                self.audit(&actor.label, &format!("tool:{name}"), "拒绝：插件未获能力", false);
                return Err(format!("插件未获能力 {}", tool.cap));
            }
        }
        if !actor.user_caps.contains(&tool.cap) {
            self.audit(&actor.label, &format!("tool:{name}"), "拒绝：用户无能力", false);
            return Err(format!("当前用户无能力 {}", tool.cap));
        }
        let result = (tool.handler)(params.clone(), actor.clone()).await;
        self.audit(
            &actor.label,
            &format!("tool:{name}"),
            &params.to_string().chars().take(200).collect::<String>(),
            result.is_ok(),
        );
        result
    }

    pub fn tool_names(&self) -> Vec<String> {
        self.state.lock().unwrap().tools.keys().cloned().collect()
    }
    pub fn page(&self, key: &str) -> Option<Json> {
        self.state
            .lock()
            .unwrap()
            .pages
            .get(key)
            .map(|(_, s)| s.clone())
    }
    /// 全部插件菜单（按 section/order/label 排序），供后台侧边栏合并。
    pub fn menus(&self) -> Vec<Json> {
        let st = self.state.lock().unwrap();
        let mut items: Vec<Json> = st.menus.iter().map(|(key, (owner, m))| json!({
            "key": key, "plugin": owner, "id": m.id, "label": m.label, "icon": m.icon,
            "section": m.section, "order": m.order, "page": format!("{owner}/{}", m.page),
            "cap": m.cap, "parent": m.parent,
        })).collect();
        items.sort_by(|a, b| {
            (a["section"].as_str(), a["order"].as_i64(), a["label"].as_str())
                .cmp(&(b["section"].as_str(), b["order"].as_i64(), b["label"].as_str()))
        });
        items
    }
    /// 路由查找：key = "{pluginId}/{path}"，返回 (owner, route, 插件权限)
    pub fn route(&self, key: &str) -> Option<(String, RouteContrib, Vec<String>)> {
        let st = self.state.lock().unwrap();
        let (owner, route) = st.routes.get(key)?;
        let perms = st.fibers.get(owner)
            .map(|f| f.manifest.permissions.clone()).unwrap_or_default();
        Some((owner.clone(), route.clone(), perms))
    }
    pub fn event_mode(&self, name: &str) -> Option<String> {
        self.state
            .lock()
            .unwrap()
            .events
            .get(name)
            .map(|e| e.mode.clone())
    }

    fn menus_locked(&self, st: &State) -> Vec<Json> {
        let mut items: Vec<Json> = st.menus.iter().map(|(key, (owner, m))| json!({
            "key": key, "plugin": owner, "id": m.id, "label": m.label, "icon": m.icon,
            "section": m.section, "order": m.order, "page": format!("{owner}/{}", m.page),
            "cap": m.cap, "parent": m.parent,
        })).collect();
        items.sort_by(|a, b| {
            (a["section"].as_str(), a["order"].as_i64(), a["label"].as_str())
                .cmp(&(b["section"].as_str(), b["order"].as_i64(), b["label"].as_str()))
        });
        items
    }

    pub fn settings_schema(&self, plugin: &str) -> Option<Json> {
        self.state.lock().unwrap().settings.get(plugin).cloned()
    }
    fn widgets_locked(&self, st: &State) -> Vec<Json> {
        let mut items: Vec<Json> = st.widgets.iter().map(|(key, (owner, w))| json!({
            "key": key, "plugin": owner, "id": w.id, "title": w.title,
            "page": format!("{owner}/{}", w.page), "order": w.order,
        })).collect();
        items.sort_by_key(|w| w["order"].as_i64().unwrap_or(50));
        items
    }
    pub fn widgets(&self) -> Vec<Json> {
        let st = self.state.lock().unwrap();
        self.widgets_locked(&st)
    }
    fn blocks_locked(&self, st: &State) -> Vec<Json> {
        st.blocks.iter().map(|(key, (owner, b))| json!({
            "key": key, "plugin": owner, "id": b.id, "label": b.label,
            "description": b.description, "fields": b.fields,
            "template": b.template,
        })).collect()
    }
    pub fn blocks(&self) -> Vec<Json> {
        let st = self.state.lock().unwrap();
        self.blocks_locked(&st)
    }
    fn field_types_locked(&self, st: &State) -> Vec<Json> {
        st.field_types.iter().map(|(key, (owner, f))| json!({
            "key": key, "plugin": owner, "id": f.id, "label": f.label,
            "base": f.base, "options": f.options, "instruction": f.instruction,
        })).collect()
    }
    pub fn field_types(&self) -> Vec<Json> {
        let st = self.state.lock().unwrap();
        self.field_types_locked(&st)
    }
    fn crons_locked(&self, st: &State) -> Vec<Json> {
        st.crons.iter().map(|(key, (owner, c, perms))| json!({
            "key": key, "plugin": owner, "id": c.id, "tool": c.tool,
            "everyMinutes": c.every_minutes, "description": c.description,
            "permissions": perms,
        })).collect()
    }
    pub fn crons(&self) -> Vec<Json> {
        let st = self.state.lock().unwrap();
        self.crons_locked(&st)
    }

    /// 组装树导出（等价 dsh --dump-config）
    pub fn dump_composition(&self) -> Json {
        let st = self.state.lock().unwrap();
        json!({
            "services": st.services.iter().map(|(k, p)| json!({"key": k, "provider": p})).collect::<Vec<_>>(),
            "plugins": st.fiber_order.iter().filter_map(|id| st.fibers.get(id)).map(|f| json!({
                "id": f.manifest.id, "version": f.manifest.version, "trust": f.trust,
                "state": f.state, "provides": f.manifest.provides,
                "requires": f.manifest.requires, "permissions": f.manifest.permissions,
                "effects": f.effects.iter().map(|e| e.label.clone()).collect::<Vec<_>>(),
                "error": f.error,
            })).collect::<Vec<_>>(),
            "tools": st.tools.iter().map(|(name, t)| json!({
                "name": name, "risk": t.risk, "cap": t.cap, "owner": t.owner,
            })).collect::<Vec<_>>(),
            "pages": st.pages.keys().collect::<Vec<_>>(),
            "menus": self.menus_locked(&st),
            "pluginSettings": st.settings.keys().collect::<Vec<_>>(),
            "widgets": self.widgets_locked(&st),
            "blocks": self.blocks_locked(&st),
            "fieldTypes": self.field_types_locked(&st),
            "crons": self.crons_locked(&st),
            "routes": st.routes.iter().map(|(key, (owner, r))| json!({
                "key": key, "plugin": owner, "path": format!("/p/{key}"),
                "method": r.method, "tool": r.tool, "public": r.public,
            })).collect::<Vec<_>>(),
            "events": st.events.iter().map(|(name, e)| json!({
                "name": name, "mode": e.mode,
                "listeners": e.listeners.iter().map(|(o, _)| o.clone()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    }
}

fn noop_next() -> Next {
    Arc::new(|payload| Box::pin(async move { Ok(payload) }))
}

fn chrono_now() -> String {
    // 无 chrono 依赖：Unix 秒即可（审计排序用）
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    secs.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(id: &str, provides: &[&str], requires: &[&str]) -> Manifest {
        Manifest {
            id: id.to_string(),
            version: "1.0.0".to_string(),
            provides: provides.iter().map(|s| s.to_string()).collect(),
            requires: requires.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn pending_until_dependency_ready_then_rollback() {
        let kernel = Kernel::new();
        let state = kernel.register_plugin(
            manifest("consumer", &[], &["ctx.x"]),
            "native",
            Arc::new(|ctx: &mut PluginCtx| {
                ctx.register_tool("x.use", "read", "content:read", "", Arc::new(|_, _| {
                    Box::pin(async { Ok(json!(1)) })
                }));
                ctx.register_page(json!({"id": "p", "title": "P"}));
                Ok(())
            }),
        );
        assert_eq!(state, FiberState::Pending);
        assert!(!kernel.tool_names().contains(&"x.use".to_string()));

        kernel.register_plugin(
            manifest("provider", &["ctx.x"], &[]),
            "native",
            Arc::new(|ctx: &mut PluginCtx| {
                ctx.provide("ctx.x");
                Ok(())
            }),
        );
        assert_eq!(kernel.fiber_state("consumer"), FiberState::Active);
        assert!(kernel.tool_names().contains(&"x.use".to_string()));

        kernel.disable_plugin("provider");
        assert_eq!(kernel.fiber_state("consumer"), FiberState::Pending);
        assert!(!kernel.tool_names().contains(&"x.use".to_string()));
        assert!(kernel.page("consumer/p").is_none());

        kernel.enable_plugin("provider");
        assert_eq!(kernel.fiber_state("consumer"), FiberState::Active);
    }

    #[tokio::test]
    async fn menu_and_route_contributions_are_reversible() {
        let kernel = Kernel::new();
        kernel.register_plugin(
            manifest("acme.rss", &[], &[]),
            "sandbox",
            Arc::new(|ctx: &mut PluginCtx| {
                ctx.register_page(json!({"id": "home", "title": "RSS"}));
                ctx.register_menu(MenuContrib {
                    id: "rss".into(), label: "RSS 订阅".into(), icon: "rss".into(),
                    section: "内容".into(), order: 60, page: "home".into(), cap: None, parent: None,
                });
                ctx.register_route(RouteContrib {
                    path: "/feed.xml".into(), tool: "plugin.rss.feed".into(),
                    method: "GET".into(), public: true,
                });
                Ok(())
            }),
        );
        let menus = kernel.menus();
        assert_eq!(menus.len(), 1);
        assert_eq!(menus[0]["page"], "acme.rss/home");
        assert!(kernel.route("acme.rss/feed.xml").is_some());
        kernel.disable_plugin("acme.rss");
        assert!(kernel.menus().is_empty());
        assert!(kernel.route("acme.rss/feed.xml").is_none());
    }

    #[tokio::test]
    async fn waterfall_and_capability() {
        let kernel = Kernel::new();
        kernel.register_plugin(
            manifest("core", &[], &[]),
            "native",
            Arc::new(|ctx: &mut PluginCtx| {
                ctx.define_event("e.water", "waterfall");
                ctx.on("e.water", Arc::new(|p, next| {
                    Box::pin(async move {
                        let mut p = p;
                        p["a"] = json!(1);
                        next(p).await
                    })
                }));
                ctx.on("e.water", Arc::new(|p, next| {
                    Box::pin(async move {
                        let mut p = p;
                        p["b"] = json!(2);
                        next(p).await
                    })
                }));
                ctx.register_tool("content.publish", "publish", "content:publish", "",
                    Arc::new(|_, _| Box::pin(async { Ok(json!({"ok": true})) })));
                Ok(())
            }),
        );
        let out = kernel.dispatch("e.water", json!({})).await.unwrap();
        assert_eq!(out, json!({"a": 1, "b": 2}));
        // writer 无发布能力；editor/admin 可发布（5 角色 RBAC）
        assert!(kernel
            .call_tool("content.publish", json!({}), &Actor::user("writer"))
            .await
            .is_err());
        assert!(kernel
            .call_tool("content.publish", json!({}), &Actor::user("editor"))
            .await
            .is_ok());
        assert!(kernel
            .call_tool("content.publish", json!({}), &Actor::user("admin"))
            .await
            .is_ok());
    }
}
