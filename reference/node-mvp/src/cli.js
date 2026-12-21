"use strict";
/* CLI：serve / dump-config / mcp（stdio） */
const readline = require("readline");
const {createApp} = require("./app");
const {createServer} = require("./server");

async function main() {
  const cmd = process.argv[2] || "serve";
  const app = await createApp();
  if (cmd === "dump-config") {
    console.log(JSON.stringify(app.kernel.dumpComposition(), null, 2));
    process.exit(0);
  }
  if (cmd === "mcp") {
    const rl = readline.createInterface({input: process.stdin});
    for await (const line of rl) {
      if (!line.trim()) continue;
      let body; try { body = JSON.parse(line); } catch { continue; }
      const out = await app.handleMcp(body, process.env.CMS_MCP_TOKEN || "demo-write");
      process.stdout.write(JSON.stringify(out) + "\n");
    }
    process.exit(0);
  }
  const port = +(process.env.PORT || 3210);
  createServer(app).listen(port, () => {
    console.log("Lumen CMS MVP 已启动: http://localhost:" + port);
    console.log("插件组装树: http://localhost:" + port + "/api/composition");
  });
}
main().catch(e => { console.error(e); process.exit(1); });
