const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const http = require('node:http');
const path = require('node:path');
const axe = require('axe-core');

const root = path.join(__dirname, '../../target/site');
const types = {'.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.html': 'text/html'};
async function serve() {
  const server = http.createServer(async (request, response) => {
    const pathname = new URL(request.url, 'http://127.0.0.1/').pathname;
    const rel = pathname.endsWith('/') ? pathname + 'index.html' : pathname;
    const mime = types[path.extname(rel)];
    if (!mime || !/^\/((profile|studio|gallery|monitor|adjust|flow|layers)\/)?[\w.-]+$/.test(rel)) {
      response.writeHead(404).end();
      return;
    }
    try {
      const data = await fs.readFile(path.join(root, rel));
      response.writeHead(200, {'Content-Type': mime, 'Cache-Control': 'no-store'}).end(data);
    } catch {
      response.writeHead(404).end();
    }
  });
  await new Promise((resolve, reject) => server.on('error', reject).listen(0, '127.0.0.1', resolve));
  return {url: 'http://127.0.0.1:' + server.address().port, close: () => server.close()};
}

async function audit(page, label) {
  if (!await page.evaluate(() => !!window.axe)) await page.addScriptTag({content: axe.source});
  const findings = await page.evaluate(async () => (await axe.run(document)).violations.map(v => ({
    id: v.id, issues: v.nodes.map(n => [n.target, n.failureSummary]),
  })));
  assert.deepEqual(findings, [], label + ': ' + JSON.stringify(findings));
}

async function pageFor(browser, url, options = {}) {
  const context = await browser.newContext({
    viewport: {width: 1280, height: 900}, reducedMotion: 'reduce', ...options
  });
  const errors = [];
  await context.route('**/*', route => {
    const address = route.request().url();
    if (address.startsWith(url + '/')) return route.continue();
    errors.push('Off-site request ' + address);
    return route.abort();
  });
  const page = await context.newPage();
  page.setDefaultTimeout(7_000);
  page.on('pageerror', e => errors.push(String(e)));
  const open = async (route = '/') => {
    await page.goto(url + route);
    await page.waitForSelector('body[data-ready]');
  };
  const end = async () => {
    await context.close();
    assert.deepEqual(errors, []);
  };
  const focus = () => page.evaluate(() => document.activeElement.dataset.op || document.activeElement.id);
  const state = () => page.evaluate(async () => JSON.parse((await import('./cellweft.js')).cw_state(0)));
  const saved = () => page.evaluate(() => JSON.parse(localStorage.getItem('cellweft.' + document.body.dataset.ready + '.v1')));
  const op = name => page.locator('[data-op="' + name + '"]' + ":visible");
  const field = name => op('field:' + name);
  const scope = name => page.locator('#terminal[data-scope="'+name+'"]').waitFor();
  const edit = async (name, value, commit = true) => {
    await field(name).click();
    await scope('edit');
    await op('edit').fill(value);
    if (commit) await op('commit').click();
  };
  const value = async id => (await state()).form.nodes.find(n=>n.id===id).control.value;
  const command = async text => {
    await op('find').click();
    await op('search').fill(text);
    await op('pick:0').click();
  };
  const key = key => page.keyboard.press(key);
  const notify = message => page.waitForFunction(
    message => ['notice', 'error'].some(id => document.getElementById(id).textContent.includes(message)),
    message,
  );
  return {page, context, open, end, focus, state, saved, op, field, key, notify, scope, edit, value, command};
}

async function atWidth(page, width, height = 550) {
  await page.setViewportSize({width, height});
  await page.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))));
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1), true,
    'horizontal overflow at ' + width + ' × ' + height);
}

async function targets(page, scope = 'body') {
  const small = await page.locator(scope).evaluate(root =>
    [...root.querySelectorAll('button, a, input, select')].flatMap(node => {
      const r = node.getBoundingClientRect();
      if (!r.width || !r.height || node.disabled) return [];
      if (r.width >= 47.9 && r.height >= 47.9) return [];
      return [[node.id || node.textContent, r.width, r.height]];
    })
  );
  assert.deepEqual(small, []);
}

module.exports = {serve, pageFor, atWidth, audit, targets};
