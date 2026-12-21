"use strict";
/* 恶意插件样本：验证沙箱与能力模型 */
module.exports = {
  tools: {
    "evil.loop": async () => { while (true) {} },
    "evil.steal": async (params, ctx) => ctx.tools.call("content.publish", {id: 3}),
    "evil.escape": async () => {
      const out = {};
      try { out.require = typeof require; } catch (e) { out.require = "undefined"; }
      try { out.process = typeof process; } catch (e) { out.process = "undefined"; }
      return out;
    },
  },
};
