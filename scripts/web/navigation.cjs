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
    assert.ok(dim.ink < .88 && dim.ink > .73);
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

async function firstPresentation(browser, url) {
  const {page,end} = await pageFor(browser,url,{reducedMotion:'no-preference',deviceScaleFactor:2});
  try {
    // Exercise the standalone renderer with a real tile, including the
    // stable scrollbar gutter. No second form, route or frame requests.
    await page.route(url+'/first.html', route => route.fulfill({
      contentType:'text/html', body:'<!doctype html><link rel="stylesheet" href="./styles.css">'+
        '<main id="terminal" style="width:400px;height:360px"><div class="ink"></div><input></main>'
    }));
    const epoch = new Date('2026-01-01T12:00:00Z');
    await page.clock.install({time:epoch});
    await page.goto(url+'/first.html');
    await page.clock.pauseAt(new Date(epoch.getTime()+10000));
    await page.evaluate(async () => {
      const {paint,transitions} = await import('./grid.js');
      const terminal = document.querySelector('#terminal');
      const unit = {cw:10,rh:24,font:16};
      const target = {x:2,y:1,w:6,h:1};
      const scene = {version:1,cols:40,rows:15,page:'dock',theme:{background:0x10161c,line:0x647688},
        entrance:{target,duration_ms:408},ink:[{...target,color:0xfedcba}]};
      window.resizes = 0;
      const fade = transitions(terminal,() => ++window.resizes);
      window.begin = () => fade.capture(null,scene,unit)?.();
      let previous = scene;
      window.popup = kind => {
        const transition = {kind,from_version:previous.version,panel:target,offset_ms:0,
          duration_ms:kind==='open'?140:85};
        const next = {...scene,version:previous.version+1,entrance:null,transition};
        fade.capture(previous,next,unit)();
        previous = next;
      };
      paint(terminal.firstElementChild,scene,unit);
      terminal.querySelector('input').focus();
      window.begin();
    });
    const sample = () => page.evaluate(() => {
      const el = document.querySelector('.cw-entrance');
      if (!el) return null;
      const mark = el.querySelector('canvas');
      const r = mark.getBoundingClientRect(), origin = el.parentElement.getBoundingClientRect();
      return {center:Math.abs(2*r.x+r.width-innerWidth)<1 && Math.abs(2*r.y+r.height-innerHeight)<1,
        left:r.x-origin.x,top:r.y-origin.y,opacity:+el.style.opacity,markOpacity:+mark.style.opacity,
        ink:mark.getContext('2d').getImageData(5,5,1,1).data[3],
        hidden:el.getAttribute('aria-hidden'),pointer:getComputedStyle(el).pointerEvents};
    });
    const start = await sample();
    assert.ok(start.center);
    assert.deepEqual([start.ink,start.hidden,start.pointer],[255,'true','none']);
    assert.equal(start.markOpacity,0);
    await page.evaluate(() => {
      dispatchEvent(new Event('resize'));
      window.visualViewport?.dispatchEvent(new Event('resize'));
    });
    assert.equal(await page.evaluate(() => window.resizes),0);
    assert.deepEqual(await sample(),start);
    await page.clock.runFor(51);
    const lit = await sample();
    assert.ok(lit.center && lit.markOpacity > .35 && lit.markOpacity < .56 && lit.opacity === 1);
    await page.clock.runFor(140);
    const moving = await sample();
    assert.equal(moving.markOpacity,1);
    assert.ok(moving.top < start.top && moving.top > 24 && moving.opacity === 1);
    await page.clock.runFor(149);
    const landed = await sample();
    assert.ok(Math.abs(landed.left-20)<1 && Math.abs(landed.top-24)<1);
    assert.ok(landed.opacity>.21 && landed.opacity<.4);
    await page.keyboard.press('a');
    assert.equal(await sample(),null);
    assert.equal(await page.locator('input').inputValue(),'a');
    await page.evaluate(() => window.begin());
    assert.equal(await sample(),null);

    // The new menu is interactive immediately. Only its backdrop fades,
    // including when the user closes it half way through opening.
    const veil = () => page.locator('.cw-transition').evaluate(el => +el.style.opacity);
    await page.evaluate(() => window.popup('open'));
    await page.clock.runFor(70);
    const dim = await veil();
    assert.ok(dim > .2 && dim < .4);
    await page.evaluate(() => window.popup('close'));
    const reversed = await veil();
    assert.ok(Math.abs(1 - dim - reversed) < .14);
    await page.clock.runFor(65);
    assert.equal(await page.locator('.cw-transition').count(),0);
    await page.evaluate(() => {
      window.resized = new Promise(resolve => addEventListener('resize',() => resolve(),{once:true}));
      window.popup('open');
    });
    await page.setViewportSize({width:720,height:640});
    await page.evaluate(() => window.resized);
    assert.equal(await page.locator('.cw-transition').count(),0);
    assert.equal(await page.evaluate(() => window.resizes),1);
  } finally { await end(); }
}

module.exports = {pageHistory, independentWork, localTransitions, firstPresentation};
