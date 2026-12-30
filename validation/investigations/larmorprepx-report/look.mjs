// SPDX-License-Identifier: Apache-2.0
// Opens a report in headless Chrome from the disk with the network shut, runs what it is told, and photographs it.
//
//   node look.mjs <report.html> <folder> [--sizes 1440x900,390x844] [--themes light,dark] [--shots shots.json] [--name n]
//
// shots.json: [{"name": "overview", "do": "<JavaScript, may wait>", "at": "#anatomy" | 1200, "full": false, "wait": 800}]. Without it: the whole page.
// What the page writes on its console, and every request it tries to make, is printed; the exit status is 1 when there was an error or a request.
// (The way of driving Chrome is this project's documentation site's, tools/review/shoot.mjs.) Node 22 and Google Chrome.
import { spawn } from 'node:child_process';
import { mkdtempSync, writeFileSync, mkdirSync, rmSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [file, out, ...rest] = process.argv.slice(2), opt = { sizes: '1440x900', themes: 'light', shots: '', name: 'report', chrome: '/usr/bin/google-chrome', settle: 4000 };
for (let i = 0; i < rest.length; i += 2) opt[rest[i].slice(2)] = rest[i + 1];
const shots = opt.shots ? JSON.parse(readFileSync(opt.shots, 'utf8')) : [{ name: 'whole', full: true }];
const profile = mkdtempSync(join(tmpdir(), 'look-'));
const chrome = spawn(opt.chrome, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--no-first-run', '--no-default-browser-check', '--hide-scrollbars', '--enable-unsafe-swiftshader', '--use-angle=swiftshader', '--ignore-gpu-blocklist', '--force-color-profile=srgb', '--disable-background-networking', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
const address = await new Promise((done, fail) => { let s = ''; chrome.stderr.on('data', (d) => { s += d; const m = s.match(/DevTools listening on (ws:\/\/\S+)/); if (m) done(m[1]); }); setTimeout(() => fail(new Error('Chrome did not start')), 20000); });
const ws = new WebSocket(address); await new Promise((r) => ws.addEventListener('open', r, { once: true }));
let n = 0, errors = 0; const waiting = new Map();
ws.addEventListener('message', (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && waiting.has(m.id)) { const [ok, no] = waiting.get(m.id); waiting.delete(m.id); m.error ? no(new Error(m.error.message)) : ok(m.result); return; }
  if (m.method === 'Runtime.exceptionThrown') { errors++; const d = m.params.exceptionDetails; console.log('EXCEPTION', d.exception?.description || d.text); }
  if (m.method === 'Runtime.consoleAPICalled') { if (['error', 'warning'].includes(m.params.type)) errors++; console.log(m.params.type, ...m.params.args.map((a) => a.value ?? a.description)); }
  if (m.method === 'Log.entryAdded' && m.params.entry.level === 'error') { errors++; console.log('LOG', m.params.entry.text, m.params.entry.url || ''); }
  if (m.method === 'Network.requestWillBeSent' && !/^(file|data|blob|about):/.test(m.params.request.url)) { errors++; console.log('REQUEST', m.params.request.url); }
});
const send = (method, params = {}, sessionId) => new Promise((ok, no) => { const id = ++n; waiting.set(id, [ok, no]); ws.send(JSON.stringify({ id, method, params, sessionId })); });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const { targetId } = await send('Target.createTarget', { url: 'about:blank' }), { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true }), s = (m, p) => send(m, p, sessionId);
for (const d of ['Page', 'Runtime', 'Log', 'Network']) await s(`${d}.enable`);
await s('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
mkdirSync(out, { recursive: true });
for (const size of opt.sizes.split(',')) for (const theme of opt.themes.split(',')) {
  const [w, h] = size.split('x').map(Number), phone = w < 700;
  await s('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: phone ? 2 : 1, mobile: phone }); await s('Emulation.setTouchEmulationEnabled', { enabled: phone });
  await s('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: theme }, { name: 'prefers-reduced-motion', value: 'reduce' }] });
  const start = Date.now(); await s('Page.navigate', { url: pathToFileURL(resolve(file)).href });
  for (let i = 0; i < 400; i++) { await sleep(50); const r = await s('Runtime.evaluate', { expression: "document.documentElement.classList.contains('ready')", returnByValue: true }); if (r.result.value) break; }
  console.log(`${size} ${theme}: ready after ${((Date.now() - start) / 1000).toFixed(1)} s`); await sleep(+opt.settle);
  for (const shot of shots) {
    if (shot.do) { const r = await s('Runtime.evaluate', { expression: `(async () => { ${shot.do} })()`, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) { errors++; console.log('EXCEPTION in', shot.name, r.exceptionDetails.exception?.description); } else if (r.result.value !== undefined) console.log(shot.name, r.result.value); }
    if (shot.at !== undefined) await s('Runtime.evaluate', { expression: typeof shot.at === 'number' ? `scrollTo(0, ${shot.at})` : `document.querySelector(${JSON.stringify(shot.at)}).scrollIntoView({ block: 'start', behavior: 'instant' })` });
    await sleep(shot.wait ?? 1500);
    if (shot.photo === false) continue;
    let how = { format: 'png' };
    if (shot.full) { const m = await s('Page.getLayoutMetrics'); how = { format: 'png', captureBeyondViewport: true, clip: { x: 0, y: 0, width: w, height: Math.ceil((m.cssContentSize || m.contentSize).height), scale: 1 } }; }
    const { data } = await s('Page.captureScreenshot', how), path = join(out, `${opt.name}-${shot.name}-${w}-${theme}.png`); writeFileSync(path, Buffer.from(data, 'base64')); console.log(path);
  }
}
ws.close(); chrome.kill(); await sleep(300); try { rmSync(profile, { recursive: true, force: true }); } catch {}
process.exit(errors ? 1 : 0);
