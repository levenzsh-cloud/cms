"use strict";
/* JSON 文件存储（MVP-0）；MVP-1 换 Postgres，接口不变 */
const fs = require("fs");
const path = require("path");

const SEED = {
  entries: [
    {id: 1, type: "article", title: "人体工学椅选购指南", status: "published", seoScore: 86, body: "…", rev: 3},
    {id: 2, type: "article", title: "外贸独立站 SEO 入门", status: "published", seoScore: 64, body: "…", rev: 2},
    {id: 3, type: "article", title: "WhatsApp 获客实操", status: "draft", seoScore: null, body: "…", rev: 1},
    {id: 4, type: "product", title: "ATLAS X1 人体工学椅", status: "published", sku: "CHAIR-X1", stock: 320, rev: 5},
    {id: 5, type: "product", title: "升降桌 Pro", status: "published", sku: "DESK-PRO", stock: 18, rev: 2},
  ],
  inquiries: [
    {id: 1, company: "Nordic Living AB", country: "瑞典", status: "待跟进"},
    {id: 2, company: "OfficePro GmbH", country: "德国", status: "已报价"},
    {id: 3, company: "SitWell Inc", country: "美国", status: "待跟进"},
    {id: 4, company: "Maison Bureau", country: "法国", status: "已成交"},
  ],
  kv: {}, settings: {}, generatedPages: [], nextId: 100,
};

class Store {
  constructor(file) {
    this.file = file || path.join(__dirname, "..", "data", "db.json");
    if (fs.existsSync(this.file)) {
      try { this.db = JSON.parse(fs.readFileSync(this.file, "utf8")); }
      catch { this.db = structuredClone(SEED); }
    } else this.db = structuredClone(SEED);
  }
  save() {
    fs.mkdirSync(path.dirname(this.file), {recursive: true});
    const tmp = this.file + ".tmp";
    fs.writeFileSync(tmp, JSON.stringify(this.db, null, 2));
    fs.renameSync(tmp, this.file);
  }
}
module.exports = {Store, SEED};
