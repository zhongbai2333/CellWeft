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

module.exports = {pageHistory, independentWork};
