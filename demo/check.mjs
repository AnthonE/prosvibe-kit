// The demo in a real browser (Playwright's Chromium, WebGL2):
//   node demo/check.mjs shots [dir]   one picture of every effect
//   node demo/check.mjs yard [dir]    the boxes, plain and weathered
//   node demo/check.mjs look [dir] page=field,view=1 …   any addresses, a picture each
//   node demo/check.mjs page [dir]    the page as people get it, desktop and
//                                     phone, its buttons pressed (ONLY=phone)
//   node demo/check.mjs game [dir]    the small game's menus, settings and pause
//   node demo/check.mjs starter [dir] the starter's game, at starter/ beside the page
//   node demo/check.mjs sounds [dir]  the sounds' page, and every file played
//   node demo/check.mjs gaps [ms]     a steady hum through each audio path
//                                     while every frame is late, and how much
//                                     of it was silence (FEATURES=compare)
// Build the page first: demo/build_web.sh. WEB= is another folder of it,
// URL_LIVE= the page where it is hosted.
import { createServer } from 'node:http';
import { readFile, mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { extname, join } from 'node:path';

const { chromium } = createRequire(import.meta.url)('playwright');
const root = process.env.WEB ?? new URL('../target/web/', import.meta.url).pathname;
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const server = createServer(async (q, r) => {
  let path = new URL(q.url, 'http://x').pathname;
  if (path.endsWith('/')) path += 'index.html';
  try {
    const body = await readFile(join(root, path));
    r.writeHead(200, { 'content-type': TYPES[extname(path)] ?? 'application/octet-stream' });
    r.end(body);
  } catch { r.writeHead(404).end(); }
}).listen(0);
const base = process.env.URL_LIVE ?? `http://127.0.0.1:${server.address().port}/`;

// Every sound sent to the speakers also goes to a counter on the audio
// thread: how many 128-frame blocks came, and how many were pure silence.
const TAP = () => {
  const src = `registerProcessor('tap', class extends AudioWorkletProcessor {
    constructor() { super(); this.n = 0; this.quiet = 0; this.run = 0; this.worst = 0; this.on = false;
      this.port.onmessage = () => { this.n = this.quiet = this.run = this.worst = 0; }; }
    process([i]) {
      let top = 0;
      for (const c of i) for (const s of c) top = Math.max(top, Math.abs(s));
      if (top > 1e-5) { this.on = true; this.run = 0; }
      else if (this.on) { this.quiet++; this.worst = Math.max(this.worst, ++this.run); }
      if (this.on && ++this.n % 100 === 0) this.port.postMessage({ n: this.n, quiet: this.quiet, worst: this.worst });
      return true;
    } });`;
  window.taps = [];
  const Real = window.AudioContext;
  const connect = AudioNode.prototype.connect;
  window.AudioContext = class extends Real {
    constructor(...a) {
      super(...a);
      const t = { early: [], node: null, said: null };
      this.tap = t;
      window.taps.push(t);
      this.audioWorklet.addModule(URL.createObjectURL(new Blob([src], { type: 'text/javascript' }))).then(() => {
        t.node = new AudioWorkletNode(this, 'tap', { numberOfOutputs: 0 });
        t.node.port.onmessage = (e) => { t.said = { ...e.data, rate: this.sampleRate }; };
        for (const n of t.early.splice(0)) connect.call(n, t.node);
      });
    }
  };
  AudioNode.prototype.connect = function (to, ...rest) {
    const t = this.context.tap;
    if (t && to === this.context.destination) t.node ? connect.call(this, t.node) : t.early.push(this);
    return connect.call(this, to, ...rest);
  };
};

const browser = await chromium.launch(process.env.URL_LIVE && process.env.HTTPS_PROXY ? { proxy: { server: process.env.HTTPS_PROXY } } : {});
async function open(query, size, tap, from = browser) {
  // A software GPU takes its time over a frame.
  const page = await from.newPage(size ? { viewport: size } : undefined);
  page.on('console', (m) => { if (['error', 'warning'].includes(m.type()) && !/GPU stall|GL Driver/.test(m.text())) console.log(`  [${m.type()}] ${m.text().slice(0, 300)}`); });
  page.on('pageerror', (e) => { if (!String(e).includes('control flow')) { console.log('  [page]', String(e).slice(0, 300)); process.exitCode = 1; } });
  page.setDefaultTimeout(90000);
  if (tap) await page.addInitScript(TAP);
  await page.goto(base + query);
  await page.waitForSelector('body[data-ready]', { timeout: 60000 });
  await page.waitForTimeout(4000);
  return page;
}

async function gaps(query) {
  const page = await open(query, { width: 320, height: 200 }, true);
  await page.mouse.click(160, 120);
  await page.waitForTimeout(3000);
  await page.evaluate(() => { for (const t of window.taps) t.node?.port.postMessage(0); });
  const frames = page.evaluate(() => new Promise((done) => {
    let n = 0; const t0 = performance.now();
    const f = () => { n++; performance.now() - t0 > 8000 ? done((performance.now() - t0) / n) : requestAnimationFrame(f); };
    requestAnimationFrame(f);
  }));
  const ms = await frames;
  const heard = (await page.evaluate(() => window.taps.map((t) => t.said))).filter(Boolean);
  await page.close();
  return heard.map((t) => ({ frame_ms: +ms.toFixed(0), heard_s: +((t.n * 128) / t.rate).toFixed(1), silent_pct: +((100 * t.quiet) / t.n).toFixed(1), worst_gap_ms: +((t.worst * 128000) / t.rate).toFixed(0) }));
}

// How much neighbouring pixels differ in a piece of the page.
const grain = async (page, clip) => page.evaluate(async (png) => {
  const pic = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
  const g = new OffscreenCanvas(pic.width, pic.height).getContext('2d');
  g.drawImage(pic, 0, 0);
  const { data: d, width: w } = g.getImageData(0, 0, pic.width, pic.height);
  let sum = 0;
  // Two apart, past the dither's own step of one.
  for (let i = 0; i < d.length - 8; i += 4) if ((i / 4) % w < w - 2) sum += Math.max(Math.abs(d[i] - d[i + 8]) - 3, 0);
  return sum / (d.length / 4);
}, (await page.screenshot({ clip })).toString('base64'));

const [what = 'shots', dir = new URL('../target/shots', import.meta.url).pathname] = process.argv.slice(2);
if (what === 'gaps') {
  const only = process.argv[3];
  for (const stall of only ? [+only] : [0, 60, 150]) {
    for (const [name, q] of [['bevy_audio', '&bevy_audio=1'], ['bevy_worklet_audio', '']]) {
      console.log(`${stall} ms stall`, name.padEnd(19), JSON.stringify(await gaps(`?bare&stall=${stall}${q}`)));
    }
  }
} else if (what === 'look') {
  await mkdir(dir, { recursive: true });
  for (const q of process.argv.slice(4)) {
    const page = await open(`?bare&${q.replaceAll(',', '&')}`, { width: 1200, height: 675 });
    await page.screenshot({ path: join(dir, `${q.replace(/[^a-z0-9.]+/gi, '-')}.png`) });
    await page.close();
  }
} else if (what === 'page') {
  await mkdir(dir, { recursive: true });
  const ok = (good, what) => { console.log(good ? 'ok  ' : 'FAIL', what); if (!good) process.exitCode = 1; };
  const wait = (page, f) => page.waitForFunction(f, null, { timeout: 20000 }).then(() => true, () => false);
  for (const [name, view] of [['desktop', { viewport: { width: 1200, height: 675 } }], ['phone', { viewport: { width: 390, height: 780 }, hasTouch: true, isMobile: true }]]) {
    if (process.env.ONLY && process.env.ONLY !== name) continue;
    const tab = await browser.newContext(view);
    const page = await open('', null, false, tab);
    const { width, height } = view.viewport;
    const hit = () => (name === 'phone' ? page.touchscreen.tap(width / 2, height * 0.55) : page.mouse.click(width / 2, height * 0.6));
    await page.getByRole('button', { name: 'Magic' }).click();
    const before = await page.evaluate(() => import('./demo.js').then((d) => JSON.parse(d.status()).particles));
    await hit();
    ok(await wait(page, `import('./demo.js').then((d) => JSON.parse(d.status()).particles > ${before} + 15)`), `${name}: a ${name === 'phone' ? 'tap' : 'click'} throws`);
    ok(await wait(page, `import('./demo.js').then((d) => JSON.parse(d.status()).sound)`), `${name}: the sound starts`);
    await page.screenshot({ path: join(dir, `page-pops-${name}.png`) });
    // The tab hidden, as the page sees it: the sound waits with the game.
    const hide = (state) => page.evaluate((state) => {
      Object.defineProperty(document, 'visibilityState', { value: state, configurable: true });
      document.dispatchEvent(new Event('visibilitychange', { bubbles: true }));
    }, state);
    const sound = (on) => wait(page, `import('./demo.js').then((d) => JSON.parse(d.status()).sound === ${on})`);
    await hide('hidden');
    const quiet = await sound(false);
    await hide('visible');
    ok(quiet && await sound(true), `${name}: the sound stops in a hidden tab, and comes back`);
    await page.getByRole('link', { name: 'Grass' }).click();
    await page.waitForSelector('body[data-ready]', { timeout: 60000 });
    await page.waitForTimeout(3000);
    await page.screenshot({ path: join(dir, `page-field-${name}.png`) });
    // The near ground with the grass on it, and taken off it.
    const near = { x: width * 0.1, y: height * (name === 'phone' ? 0.58 : 0.62), width: width * 0.8, height: height * 0.08 };
    const sown = await grain(page, near);
    await page.evaluate(() => import('./demo.js').then((d) => d.set('bare', 1)));
    await page.waitForTimeout(1500);
    const bare = await grain(page, near);
    ok(bare < sown * 0.5, `${name}: grass grows (ground detail ${bare.toFixed(2)} → ${sown.toFixed(2)})`);
    await page.getByRole('link', { name: 'Weathering' }).click();
    await page.waitForSelector('body[data-ready]', { timeout: 60000 });
    await page.waitForTimeout(3000);
    // A piece of the concrete wall, clear of all else.
    const clip = name === 'phone' ? { x: 170, y: 325, width: 120, height: 50 } : { x: 575, y: 200, width: 460, height: 110 };
    await page.screenshot({ path: join(dir, `page-yard-${name}.png`) });
    const on = await grain(page, clip);
    await page.getByRole('button', { name: 'Weathered' }).click();
    await page.waitForTimeout(1200);
    await page.screenshot({ path: join(dir, `page-plain-${name}.png`) });
    const off = await grain(page, clip);
    ok(off < on * 0.6, `${name}: the weather comes off (wall detail ${on.toFixed(2)} → ${off.toFixed(2)})`);
    // The player: taken by a click or a thumb, walked, jumped, let go.
    await page.getByRole('link', { name: 'Player' }).click();
    await page.waitForSelector('body[data-ready]', { timeout: 60000 });
    await page.waitForTimeout(3000);
    await page.screenshot({ path: join(dir, `page-run-${name}.png`) });
    const me = () => page.evaluate(() => import('./demo.js').then((d) => JSON.parse(d.status())));
    const is = (test) => wait(page, `import('./demo.js').then((d) => { const s = JSON.parse(d.status()); return ${test}; })`);
    if (name === 'desktop') {
      await page.keyboard.down('KeyW');
      ok(await is('s.at[2] < 5'), `${name}: W walks`);
      await page.keyboard.up('KeyW');
      await page.mouse.click(width / 2, height * 0.6, { delay: 300 });
      const took = await is('s.locked');
      const eye = (await me()).eye;
      await page.mouse.move(width / 2 + 300, height * 0.6, { steps: 4 });
      const turned = await is(`Math.hypot(s.eye[0] - ${eye[0]}, s.eye[2] - ${eye[2]}) > 0.5`);
      await page.evaluate(() => document.exitPointerLock());
      const left = await is('!s.locked');
      await page.waitForTimeout(1500);
      await page.mouse.click(width / 2, height * 0.6, { delay: 300 });
      ok(took && turned && left && await is('s.locked'), `${name}: a click takes the mouse, Esc gives it back, a click takes it again`);
      await page.keyboard.down('Space');
      ok(await is('s.at[1] > 0.5'), `${name}: Space jumps`);
      await page.keyboard.up('Space');
      await page.evaluate(() => document.exitPointerLock());
    } else {
      const fingers = await tab.newCDPSession(page);
      const touch = (type, ...at) => fingers.send('Input.dispatchTouchEvent', { type, touchPoints: at.map(([x, y, id]) => ({ x, y, id })) });
      const y = height * 0.75;
      await touch('touchStart', [90, y, 1]);
      await touch('touchMove', [90, y - 55, 1]);
      ok(await is('s.at[2] < 5 && s.stick'), `${name}: a thumb walks`);
      await page.screenshot({ path: join(dir, `page-run-thumb-${name}.png`) });
      const eye = (await me()).eye;
      await touch('touchStart', [90, y - 55, 1], [300, y, 2]);
      await touch('touchMove', [90, y - 55, 1], [220, y, 2]);
      const turned = await is(`Math.abs(s.eye[0] - ${eye[0]}) > 0.5`);
      await touch('touchEnd');
      ok(turned && await is('!s.stick && s.speed < 0.1'), `${name}: the other looks round, and both let go`);
      await touch('touchStart', [300, y, 3]);
      await touch('touchEnd');
      ok(await is('!s.grounded'), `${name}: a tap jumps`);
    }
    // Only walked ahead, it ducks through the low tunnel by itself.
    const low = await open('?bare&page=run&z=-1&go=1', null, false, tab);
    const ducked = (test) => low.waitForFunction(`import('./demo.js').then((d) => { const s = JSON.parse(d.status()); return ${test}; })`, null, { timeout: 90000, polling: 50 }).then(() => true, () => false);
    ok(await ducked('s.at[2] < -7.2 && !s.crouched'), `${name}: it ducks through a tunnel by itself`);
    await low.close();
    // The game's own UI: a spell costs mana, and the button wakes with a pick.
    await page.getByRole('link', { name: 'UI', exact: true }).click();
    await page.waitForSelector('body[data-ready]', { timeout: 60000 });
    await page.waitForTimeout(3000);
    await page.screenshot({ path: join(dir, `page-hud-${name}.png`) });
    // Held as long as a finger is, in this machine's frames.
    const touch = await tab.newCDPSession(page);
    const press = async (x, y) => {
      if (name !== 'phone') return page.mouse.click(x, y, { delay: 600 });
      await touch.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
      await page.waitForTimeout(600);
      await touch.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    };
    const hud = () => page.evaluate(() => import('./hud.js').then((d) => JSON.parse(d.status())));
    const at = (key) => page.evaluate((k) => import('./hud.js').then((d) => JSON.parse(d.status()).places[k]), key);
    const boss = (await hud()).boss;
    await press(...(await at('ice')));
    ok(await wait(page, `import('./hud.js').then((d) => JSON.parse(d.status()).boss < ${boss} - 0.1)`), `${name}: a spell lands`);
    const xp = await hud();
    await press(...(await at('take')));
    await page.waitForTimeout(1500);
    const still = await hud();
    await press(...(await at('card')));
    const picked = await wait(page, `import('./hud.js').then((d) => JSON.parse(d.status()).picked === 1)`);
    await page.waitForTimeout(2500);
    await page.screenshot({ path: join(dir, `page-hud-picked-${name}.png`) });
    const held = (await hud()).picked === 1;
    await press(...(await at('take')));
    const taken = await wait(page, `import('./hud.js').then((d) => { const s = JSON.parse(d.status()); return s.picked === -1 && s.level + s.xp > ${xp.level + xp.xp} + 0.3; })`);
    ok(still.level === xp.level && Math.abs(still.xp - xp.xp) < 0.01 && picked && held && taken, `${name}: a card is picked, then taken, and not before`);
    await tab.close();
  }
} else if (what === 'game') {
  await mkdir(dir, { recursive: true });
  const ok = (good, what) => { console.log(good ? 'ok  ' : 'FAIL', what); if (!good) process.exitCode = 1; };
  const wait = (page, f) => page.waitForFunction(f, null, { timeout: 20000 }).then(() => true, () => false);
  for (const [name, view] of [['desktop', { viewport: { width: 1200, height: 675 } }], ['phone', { viewport: { width: 390, height: 780 }, hasTouch: true, isMobile: true }]]) {
    if (process.env.ONLY && process.env.ONLY !== name) continue;
    const tab = await browser.newContext(view);
    const page = await open('?page=menu', null, false, tab);
    const { width } = view.viewport;
    const touch = await tab.newCDPSession(page);
    const press = async (x, y) => {
      if (name !== 'phone') return page.mouse.click(x, y, { delay: 600 });
      await touch.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
      await page.waitForTimeout(600);
      await touch.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    };
    // The small game: its menus by keys and mouse, or by a finger.
    await page.screenshot({ path: join(dir, `page-menu-${name}.png`) });
    const game = () => page.evaluate(() => import('./hud.js').then((d) => JSON.parse(d.status())));
    const holds = (test) => wait(page, `import('./hud.js').then((d) => { const s = JSON.parse(d.status()); return ${test}; })`);
    // A word, pressed, once it is done sliding in.
    const hit = async (word, dx = 0) => {
      const there = await holds(`s.words[${JSON.stringify(word)}]`);
      await page.waitForTimeout(900);
      const [x, y] = there ? (await game()).words[word] : [0, 0];
      await press(x + dx, y);
    };
    await hit('Settings');
    ok(await holds("s.menu === 'settings'"), `${name}: the settings open`);
    const before = (await game()).volume;
    if (name === 'desktop') {
      const key = (k) => page.keyboard.press(k, { delay: 350 });
      await hit('Jump');
      await holds("s.words['Press a key']");
      await page.screenshot({ path: join(dir, `page-menu-settings-${name}.png`) });
      await key('j');
      const changed = await holds("s.jump === 'J'");
      await key('Escape');
      const back = await holds("s.menu === 'title'");
      await page.reload();
      await page.waitForSelector('body[data-ready]', { timeout: 60000 });
      ok(changed && back && await holds("s.jump === 'J'"), `${name}: a key is changed, and kept after a reload`);
      await key('Enter');
      ok(await holds('!s.menu && s.locked'), `${name}: Play gives the game the mouse`);
      await page.keyboard.down('j');
      ok(await holds('!s.grounded'), `${name}: the new key jumps`);
      await page.keyboard.up('j');
      await page.evaluate(() => document.exitPointerLock());
      ok(await holds("s.menu === 'pause'"), `${name}: the browser taking the mouse is a pause`);
      // Longer than a browser counts the last press as the player's asking: now it
      // refuses the mouse, and the game mustn't ask.
      await page.waitForTimeout(6000);
      await key('Escape');
      const on = await holds('!s.menu');
      await page.waitForTimeout(1500);
      await page.mouse.click(600, 400, { delay: 400 });
      ok(on && await holds('s.locked && !s.menu'), `${name}: Esc goes on, and a click takes the mouse again`);
    } else {
      // Down to the volume, with a drag.
      const drag = async (x, from, to) => {
        await touch.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y: from }] });
        for (let i = 1; i <= 4; i++) {
          await page.waitForTimeout(250);
          await touch.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x, y: from + ((to - from) * i) / 4 }] });
        }
        await page.waitForTimeout(250);
        await touch.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      };
      const y0 = (await game()).words.Volume[1];
      await drag(60, 560, 300);
      const went = await holds(`s.words.Volume[1] < ${y0} - 100`);
      ok(went && (await game()).menu === 'settings', `${name}: a finger scrolls, and presses nothing`);
      await page.screenshot({ path: join(dir, `page-menu-settings-${name}.png`) });
      const [, y] = (await game()).words.Volume;
      await press(250, y);
      ok(await holds(`s.volume !== ${before}`), `${name}: and sets a slider`);
      await hit('Back');
      await hit('Play');
      ok(await holds('!s.menu'), `${name}: Play plays`);
      await page.waitForTimeout(1500);
      await page.screenshot({ path: join(dir, `page-menu-play-${name}.png`) });
      await press(width - 34, 34);
      ok(await holds("s.menu === 'pause'"), `${name}: and there is a button to pause`);
    }
    await tab.close();
  }
} else if (what === 'starter') {
  await mkdir(dir, { recursive: true });
  const ok = (good, what) => { console.log(good ? 'ok  ' : 'FAIL', what); if (!good) process.exitCode = 1; };
  for (const [name, view] of [['desktop', { viewport: { width: 720, height: 405 } }], ['phone', { viewport: { width: 390, height: 780 }, hasTouch: true, isMobile: true }]]) {
    if (process.env.ONLY && process.env.ONLY !== name) continue;
    const tab = await browser.newContext(view);
    const found = [];
    tab.on('console', (m) => { const s = m.text().match(/spark \d of \d/); if (s) found.push(s[0]); });
    const page = await open('starter/', null, false, tab);
    await page.screenshot({ path: join(dir, `starter-title-${name}.png`) });
    const fingers = await tab.newCDPSession(page);
    const touch = (type, ...at) => fingers.send('Input.dispatchTouchEvent', { type, touchPoints: at.map(([x, y, id]) => ({ x, y, id })) });
    if (name === 'desktop') {
      await page.keyboard.press('Enter', { delay: 400 });
      await page.waitForTimeout(3500);
      await page.screenshot({ path: join(dir, `starter-play-${name}.png`) });
      await page.keyboard.down('KeyW');
    } else {
      // Play is the first button, a little under the middle.
      await touch('touchStart', [195, 410, 1]);
      await page.waitForTimeout(700);
      await touch('touchEnd');
      await page.waitForTimeout(3500);
      await touch('touchStart', [90, 600, 2]);
      await touch('touchMove', [90, 545, 2]);
      await page.waitForTimeout(1200);
      await page.screenshot({ path: join(dir, `starter-play-${name}.png`) });
    }
    // A machine with no GPU takes seconds over a frame, and a frame is never more than
    // a tenth of a second to the player: some steps can take minutes.
    for (let i = 0; i < 480 && !found.length; i++) await page.waitForTimeout(250);
    ok(found[0] === 'spark 1 of 8', `${name}: Play, and straight ahead is the first spark`);
    await tab.close();
  }
} else if (what === 'sounds') {
  await mkdir(dir, { recursive: true });
  const ok = (good, what) => { console.log(good ? 'ok  ' : 'FAIL', what); if (!good) process.exitCode = 1; };
  for (const [name, view] of [['desktop', { viewport: { width: 1200, height: 800 } }], ['phone', { viewport: { width: 390, height: 780 }, hasTouch: true, isMobile: true }]]) {
    const tab = await browser.newContext(view);
    const page = await open('sounds.html', null, true, tab);
    await page.screenshot({ path: join(dir, `sounds-${name}.png`) });
    ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${name}: it fits across`);
    const press = (n) => page.locator(`[data-name="${n}"]`)[name === 'phone' ? 'tap' : 'click']();
    await press('combat/explosion');
    ok(await page.waitForFunction(() => window.taps[0]?.said || window.taps[0]?.node && window.played, null, { timeout: 20000 }).then(() => true, () => false), `${name}: a press plays it`);
    await press('loop/wind');
    ok(await page.waitForFunction(() => window.taps.some((t) => t.said && t.said.n > t.said.quiet), null, { timeout: 20000 }).then(() => true, () => false), `${name}: and it is heard`);
    await press('loop/wind');
    ok(await page.locator('[data-name="loop/wind"]').getAttribute('aria-pressed') === 'false', `${name}: a loop stops`);
    await page.fill('#find', 'coin');
    const left = await page.locator('button:visible').evaluateAll((b) => b.map((x) => x.dataset.name));
    ok(left.includes('reward/coin') && left.length < 20, `${name}: find narrows it (${left.length})`);
    await tab.close();
  }
  const page = await open('sounds.html', { width: 800, height: 600 });
  const bad = await page.evaluate(async () => {
    const list = await (await fetch('sounds/sounds.json')).json();
    const ctx = new OfflineAudioContext(1, 1, 48000);
    const bad = [];
    const files = list.flatMap((s) => s.files);
    await Promise.all([...Array(8)].map(async () => {
      for (let f; (f = files.pop());) {
        try {
          const b = await ctx.decodeAudioData(await (await fetch(`sounds/mp3/${f}.mp3`)).arrayBuffer());
          if (!(Math.max(...b.getChannelData(0).slice(0, 48000).map(Math.abs)) > 0.02)) bad.push(`${f}: silent`);
        } catch (e) { bad.push(`${f}: ${e}`); }
      }
    }));
    for (const z of ['ogg', 'mp3']) {
      const r = await fetch(`sounds-${z}.zip`, { method: 'HEAD' });
      if (!r.ok) bad.push(`sounds-${z}.zip: ${r.status}`);
    }
    return bad;
  });
  ok(!bad.length, `every file decodes and has sound in it, and the zips are there ${bad.slice(0, 5)}`);
} else if (what === 'yard') {
  await mkdir(dir, { recursive: true });
  for (const q of (process.argv[4] ?? 'plain=1,plain=0,view=1,view=2,snow=1').split(',')) {
    const page = await open(`?bare&page=yard&${q}`, { width: 1200, height: 675 });
    await page.screenshot({ path: join(dir, `yard-${q.replace('=', '')}.png`) });
    await page.close();
  }
} else {
  await mkdir(dir, { recursive: true });
  // Slow motion: a software GPU draws a few frames a second, and a muzzle
  // flash lives for a twentieth of one.
  const page = await open('?bare&speed=0.1', { width: 800, height: 500 });
  const names = ['Sparks', 'Dust', 'Plume', 'Muzzle', 'Explosion', 'Splash', 'Blood', 'Leaves', 'Pickup', 'Magic', 'Fire', 'Smoke'];
  for (const [i, n] of names.entries()) {
    await page.evaluate((i) => import('./demo.js').then((d) => d.set('effect', i)), i);
    await page.waitForTimeout(250);
    await page.mouse.move(400, 320);
    await page.mouse.click(400, 320, { delay: 60 });
    for (const when of ['a', 'b']) {
      await page.waitForTimeout(300);
      await page.screenshot({ path: join(dir, `${n}-${when}.png`) });
    }
    await page.waitForTimeout(2200);
  }
  console.log(`${names.length} pictures in ${dir}`);
}
await browser.close();
server.close();
