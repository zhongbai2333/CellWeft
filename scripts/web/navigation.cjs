const assert = require('node:assert/strict');
const {audit, pageFor, targets} = require('./harness.cjs');

async function pageHistory(browser, url) {
  const {open, end, page, op, field, focus, state, key, scope} = await pageFor(browser, url);
  try {
    await open('/flow/');
    const at = name => page.locator('#terminal[data-page="' + name + '"][data-scope="main"]').waitFor();
    const position = n => page.waitForFunction(index => history.state?.index === index, n);
    await at('dock');
    assert.deepEqual((await state()).form.nodes.map(node => node.id), ['open']);
    assert.equal(await op('save').count(), 0);
    await audit(page, 'flow start');
    await field('open').click();
    await at('report');
    await position(1);
    assert.equal(await field('advanced').getAttribute('aria-expanded'), 'false');
    assert.equal(await field('hours').count(), 0);
    await field('advanced').click();
    await field('hours').click();
    await scope('edit');
    await op('edit').fill('11');
    // Browser Back dismisses the editor, then its disclosure, then the page.
    // No draft is submitted and no extra history entry is inserted.
    const entries = await page.evaluate(() => history.length);
    await page.goBack();
    await at('report');
    await position(1);
    assert.match(await field('export').getAttribute('aria-label'), /6 小时/);
    assert.equal(await focus(), 'field:hours');
    await page.goBack();
    await position(1);
    assert.equal(await field('advanced').getAttribute('aria-expanded'), 'false');
    assert.equal(await page.evaluate(() => history.length), entries);
    await page.goBack();
    await at('dock');
    assert.equal(await focus(), 'field:open');
    await page.goForward();
    await at('report');
    assert.equal(await focus(), 'field:advanced');
    await field('advanced').click();
    await op('inc:hours').click();
    await key('Escape');
    await op('back').click();
    await at('dock');
    await position(0);
    await field('open').click();
    await at('report');
    assert.match(await field('export').getAttribute('aria-label'), /7 小时/);
    assert.equal((await state()).dirty, false);
    assert.equal(await op('stop').count(), 0);
    await audit(page, 'flow report');
  } finally { await end(); }
}

async function independentWork(browser, url) {
  const {open, end, page, op, field, scope, state} =
    await pageFor(browser, url, {hasTouch:true, viewport:{width:360,height:720}});
  try {
    await open('/flow/');
    // Embedded integrations may already own history. Do not overwrite it.
    await page.evaluate(() => history.replaceState({otherRouter:true}, ''));
    await field('open').tap();
    assert.deepEqual(await page.evaluate(() => history.state), {otherRouter:true});
    await field('export').tap();
    await field('return').tap();
    assert.equal((await state()).page, 'dock');
    await targets(page, '#terminal');
    await op('tasks').tap();
    await scope('tasks');
    await op('pick:0').tap();
    await scope('task');
    assert.match(await op('pick:0').getAttribute('aria-label'), /保留/);
    await targets(page);
    await op('pick:1').tap();
    await scope('panel');
    await audit(page, 'completed task history');
    await op('back').tap();
    await scope('main');
    assert.equal(await op('stop').count(), 0);
    assert.equal(await field('recent').count(), 1);
    assert.deepEqual(await page.evaluate(() => history.state), {otherRouter:true});
  } finally { await end(); }
}

async function localTransitions(browser, url) {
  const {page,open,end,field,focus,key} = await pageFor(browser,url,
    {viewport:{width:390,height:760},hasTouch:true,reducedMotion:'no-preference'});
  // Existing MediaQueryLists can update a frame after emulateMedia in WebKit.
  const switchMedia = async (query, options) => {
    await page.evaluate(q => {
      window.cwMediaChanged = false;
      matchMedia(q).addEventListener('change', event => {
        window.cwMediaChanged = event.matches;
      }, {once:true});
    },query);
    await page.emulateMedia(options);
    await page.waitForFunction(() => window.cwMediaChanged);
  };
  const hit = () => field('advanced').evaluate(node => {
    const r = node.getBoundingClientRect();
    const target = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return target === node ? 'button' : target?.className;
  });
  const sample = () => page.evaluate(() => {
    const layer = document.querySelector('.cw-transition');
    return layer && {kind:layer.dataset.kind, touch:layer.style.pointerEvents, ink:+layer.firstChild.style.opacity,
      veil:+layer.style.opacity,hidden:layer.ariaHidden, controls:layer.querySelectorAll('[data-op]').length};
  });
  try {
    const epoch = new Date('2026-01-01T12:00:00Z');
    await page.clock.install({time:epoch});
    await open('/flow/');
    await page.clock.pauseAt(new Date(epoch.getTime()+10000));
    assert.equal(await sample(),null);
    await field('open').evaluate(button => button.click());
    assert.equal(await focus(),'field:advanced');
    assert.equal(await field('open').count(),0);
    assert.deepEqual(await sample(), {kind:'page',touch:'auto',ink:1,veil:1,hidden:'true',controls:0});
    assert.equal(await hit(),'cw-transition');
    await page.clock.runFor(68);
    const dim = await sample();
    assert.ok(dim.ink < .7 && dim.ink > .49);
    await key('Escape');
    assert.equal(await focus(),'field:open');
    const reversed = await sample();
    assert.equal(reversed.touch,'none');
    assert.ok(Math.abs(reversed.veil + dim.ink - 1) < .12);
    await page.clock.runFor(90);
    assert.equal(await sample(),null);
    await field('open').evaluate(button => button.click());
    await page.clock.runFor(150);
    assert.equal((await sample()).touch,'none');
    assert.equal((await sample()).ink,0);
    assert.equal(await hit(),'button');
    await page.clock.runFor(160);
    assert.equal(await sample(),null);
    await field('advanced').evaluate(button => button.click());
    assert.equal(await sample(),null, 'disclosure must not fade the page');
    await page.clock.resume();
    await switchMedia('(prefers-reduced-motion: reduce)', {reducedMotion:'reduce'});
    await key('Escape');
    await key('Escape');
    assert.equal(await sample(),null);
    await field('open').evaluate(button => button.click());
    assert.equal(await sample(),null);
    await switchMedia('(forced-colors: active)', {reducedMotion:'no-preference',forcedColors:'active'});
    await key('Escape');
    assert.equal(await sample(),null);
  } finally { await end(); }
}

module.exports = {pageHistory, independentWork, localTransitions};
