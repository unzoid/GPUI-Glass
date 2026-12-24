// Captures UiUi's own web gallery frame by frame under a clock stepped by hand.
// usage: node capture.mjs <browser.exe> <profile dir> <out dir> <url> <frames per second> [browser flags...]
// SCRIPT  {"<frame>": ["pointerdown", x, y], ...} in CSS pixels
// FRAMES  how many frames to step, KEEP which of them to save
// SIZE    "1024,768" in CSS pixels, SCALE the device pixel ratio, POINTER "touch" or "mouse"
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import os from 'node:os';

const [width, height] = (process.env.SIZE ?? '1024,768').split(',').map(Number);
const scale = Number(process.env.SCALE ?? 1), kind = process.env.POINTER ?? 'touch';
const [chrome, profile, out, url, fps, ...flags] = process.argv.slice(2);
rmSync(profile, { recursive: true, force: true });
mkdirSync(profile, { recursive: true });
mkdirSync(out, { recursive: true });
const child = spawn(chrome, ['--headless=new', `--user-data-dir=${profile}`, '--remote-debugging-port=0', '--no-first-run', '--disable-extensions', '--mute-audio', `--window-size=${width},${height}`, `--force-device-scale-factor=${scale}`, '--force-color-profile=srgb', ...flags, 'about:blank'], { stdio: 'ignore' });
try { os.setPriority(child.pid, os.constants.priority.PRIORITY_BELOW_NORMAL); } catch {}
const sleep = ms => new Promise(r => setTimeout(r, ms));
const portFile = join(profile, 'DevToolsActivePort');
for (let i = 0; i < 100 && !existsSync(portFile); i++) await sleep(100);
await sleep(200);
const [port, path] = readFileSync(portFile, 'utf8').trim().split('\n');
const socket = new WebSocket(`ws://127.0.0.1:${port}${path}`);
await new Promise((ok, no) => { socket.onopen = ok; socket.onerror = no; });
let next = 0, session;
const waiting = new Map(), log = [];
socket.onmessage = e => {
	const m = JSON.parse(e.data);
	if (m.id) { waiting.get(m.id)?.(m); waiting.delete(m.id); }
	else if (m.method === 'Runtime.consoleAPICalled') log.push(m.params.args.map(a => a.value ?? a.description).join(' '));
	else if (m.method === 'Runtime.exceptionThrown') log.push('EXCEPTION ' + (m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text));
};
const send = (method, params = {}, sessionId = session) => new Promise((ok, no) => {
	const id = ++next;
	waiting.set(id, m => m.error ? no(new Error(method + ': ' + m.error.message)) : ok(m.result));
	socket.send(JSON.stringify({ id, method, params, sessionId }));
});
const run = async expression => {
	const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
	if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
	return r.result.value;
};
const CLOCK = `(() => {
	let now = 1000, id = 0;
	let queue = new Map();
	performance.now = () => now;
	Date.now = () => 1700000000000 + now;
	window.requestAnimationFrame = cb => { queue.set(++id, cb); return id; };
	window.cancelAnimationFrame = i => { queue.delete(i); };
	Object.defineProperty(Event.prototype, 'timeStamp', { get: () => now, configurable: true });
	const getContext = HTMLCanvasElement.prototype.getContext;
	HTMLCanvasElement.prototype.getContext = function(kind, options) { return getContext.call(this, kind, kind.startsWith('webgl') ? { ...options, preserveDrawingBuffer: true } : options); };
	Element.prototype.setPointerCapture = () => {};
	Element.prototype.releasePointerCapture = () => {};
	Element.prototype.hasPointerCapture = () => true;
	window.__clock = {
		step(ms) { now += ms; const run = [...queue.values()]; queue = new Map(); for (const cb of run) cb(now); return queue.size; },
		pointer(type, x, y) {
			const c = document.getElementById('canvas');
			c.dispatchEvent(new PointerEvent(type, { clientX: x, clientY: y, pointerId: 7, pointerType: '${kind}', isPrimary: true, buttons: type === 'pointerup' ? 0 : 1, button: 0, pressure: 0.5, bubbles: true, cancelable: true }));
		},
	};
})();`;
const started = Date.now();
try {
	const { targetId } = await send('Target.createTarget', { url: 'about:blank' }, undefined);
	({ sessionId: session } = await send('Target.attachToTarget', { targetId, flatten: true }, undefined));
	await send('Page.enable'); await send('Runtime.enable');
	await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: scale, mobile: false });
	await send('Page.addScriptToEvaluateOnNewDocument', { source: CLOCK });
	await send('Page.navigate', { url });
	let ready = false;
	for (let i = 0; i < 300 && !ready; i++) {
		await sleep(100);
		ready = await run(`(() => { window.__clock?.step(0); return !!document.getElementById('loading')?.classList.contains('hidden'); })()`);
	}
	console.log(`ready ${ready} after ${((Date.now() - started) / 1000).toFixed(1)} s, failure text: ${JSON.stringify(await run(`document.getElementById('failure').textContent`))}`);
	const script = JSON.parse(process.env.SCRIPT ?? '{}');
	const total = Number(process.env.FRAMES ?? 90), keep = new Set((process.env.KEEP ?? '0,30,89').split(',').map(Number));
	const hashes = [];
	let encoded = 0;
	for (let f = 0; f < total; f++) {
		const act = script[f] ? `window.__clock.pointer(${script[f].map(v => JSON.stringify(v)).join(',')});` : '';
		const data = await run(`(() => { ${act} window.__clock.step(1000 / ${fps}); return document.getElementById('canvas').toDataURL('image/png'); })()`);
		const png = Buffer.from(data.slice(data.indexOf(',') + 1), 'base64');
		encoded += png.length;
		hashes.push(createHash('sha256').update(png).digest('hex').slice(0, 12));
		if (keep.has(f)) writeFileSync(join(out, `frame${String(f).padStart(3, '0')}.png`), png);
	}
	writeFileSync(join(out, 'hashes.txt'), hashes.join('\n') + '\n');
	console.log(`${total} frames, ${new Set(hashes).size} different pictures, ${(encoded / total / 1024).toFixed(0)} KB each, ${((Date.now() - started) / 1000).toFixed(1)} s in total`);
} catch (e) { console.log('FAILED ' + e.message); }
for (const l of log.slice(0, 8)) console.log('  page: ' + String(l).slice(0, 220));
await send('Browser.close', {}, undefined).catch(() => {});
await sleep(300);
child.kill();
process.exit(0);
