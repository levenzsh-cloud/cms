module.exports = {
  tools: {
    'announcement.status': async (params, ctx) => {
      const settings = (await ctx.kv.get('settings')) || {};
      return {
        state: settings.enabled ? '已启用' : '未启用',
        text: settings.text || '（未设置文案）',
        link: settings.link || '',
      };
    },
  },
};
