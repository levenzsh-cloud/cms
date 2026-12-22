import puppeteer from 'puppeteer-core';
const exe = '/home/hatch/workspace/.shot/chrome-headless-shell/linux-159.0.8154.112/chrome-headless-shell-linux64/chrome-headless-shell';
const browser = await puppeteer.launch({ executablePath: exe, args: ['--no-sandbox'] });
const page = await browser.newPage();
await page.setViewport({ width: 1440, height: 900 });
let errors = [];
page.on('console', m => { if (m.type() === 'error') errors.push(m.text().slice(0, 200)); });
page.on('pageerror', e => errors.push('PAGEERROR: ' + String(e).slice(0, 300)));
await page.goto('http://localhost:8000/admin', { waitUntil: 'networkidle0' });
await page.evaluate(async () => {
  const r = await fetch('/admin-api/v1/auth/login', { method: 'POST', headers: {'content-type':'application/json'},
    body: JSON.stringify({ email: 'owner@example.com', password: 'owner12345' }) });
  const d = await r.json(); if (d.token) localStorage.setItem('cms-token', d.token);
});
await page.reload({ waitUntil: 'networkidle0' });
await new Promise(r => setTimeout(r, 1500));
const labels = await page.evaluate(() =>
  [...document.querySelectorAll('aside button, nav button')].map(e => e.textContent.trim()).filter(Boolean));
console.log('NAV:', JSON.stringify(labels));
for (const label of [...new Set(labels)]) {
  errors = [];
  const clicked = await page.evaluate((t) => {
    const el = [...document.querySelectorAll('aside button, nav button')]
      .find(e => e.textContent.trim() === t);
    if (el) { el.click(); return true; } return false;
  }, label);
  if (!clicked) continue;
  await new Promise(r => setTimeout(r, 900));
  const blank = await page.evaluate(() => document.body.innerText.trim().length < 50);
  console.log(`${label}: ${errors.length ? 'ERRORS ' + JSON.stringify(errors) : 'ok'}${blank ? ' BLANK!' : ''}`);
}
// 编辑器：产品 -> 编辑 -> 返回 -> 文章 -> 编辑
for (const [list, act] of [['产品','编辑'],['文章','编辑']]) {
  errors = [];
  await page.evaluate((t) => {
    const el = [...document.querySelectorAll('button')].find(e => e.textContent.trim() === t);
    if (el) el.click();
  }, list);
  await new Promise(r => setTimeout(r, 900));
  await page.evaluate((t) => {
    const el = [...document.querySelectorAll('button')].find(e => e.textContent.trim() === t);
    if (el) el.click();
  }, act);
  await new Promise(r => setTimeout(r, 1500));
  console.log(`editor ${list}: ${errors.length ? 'ERRORS ' + JSON.stringify(errors) : 'ok'}`);
}
await browser.close();
