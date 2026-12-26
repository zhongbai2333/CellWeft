const assert = require('node:assert/strict');
const {pageFor, audit, atWidth} = require('./harness.cjs');
const reading = require('../../tests/reading.json');

async function settings(browser, url, engine) {
  const {page, open, end, focus, state, saved, op, field, key, notify} = await pageFor(browser, url);
  await open();
  await audit(page, 'form');
  assert.equal((await state()).form.nodes.length, 7);
  assert.equal(await page.getByRole('switch', {name: '标题加粗'}).isChecked(), true);
  assert.equal(await page.getByRole('combobox', {name: '正文字体'}).inputValue(), 'serif');
  if (engine === 'chromium') {
    const cdp = await page.context().newCDPSession(page);
    const {nodes} = await cdp.send('Accessibility.getFullAXTree');
    const names = nodes.map(n => [n.role.value, n.name?.value, n.description?.value]);
    for (const [role, name] of [['spinbutton','首行缩进'],['switch','标题加粗'],['textbox','方案名称'],['combobox','正文字体']]) {
      const match = names.filter(n => n[0] === role && n[1]?.startsWith(name));
      assert.equal(match.length, 1, role + ' ' + name + ' must occur once');
      assert(!match[0][2]?.includes('已修改'));
    }
    await cdp.detach();
  }
  await field('indent').focus();
  await key('ArrowUp');
  await field('bold').focus();
  await key('Space');
  await field('font').selectOption('kai');
  await page.getByRole('button', {name: '增加文字大小'}).click();
  await field('name').fill('');
  await op('save').click();
  await notify('请填写方案名称');
  assert.equal(await focus(), 'field-name');
  assert.equal(await field('name').getAttribute('aria-invalid'), 'true');
  assert.equal(await saved(), null);
  await audit(page, 'invalid field');
  await field('name').fill(reading.fields.name);
  await key('Control+s');
  assert.deepEqual(await saved(), reading);
  assert.equal((await state()).dirty, false);
  await page.reload();
  await page.waitForSelector('body[data-ready]');
  assert.equal(await field('name').inputValue(), reading.fields.name);
  await op('palette').focus();
  await key('Enter');
  assert.equal(await focus(), 'query');
  await page.fill('#query', '找不到');
  assert.match(await page.textContent('#results'), /没有匹配/);
  await key('Enter');
  assert.equal(await focus(), 'query');
  await page.fill('#query', '标题');
  await audit(page, 'palette');
  await key('Escape');
  assert.equal(await focus(), 'palette');
  await key('/');
  await page.fill('#query', '目录');
  await key('Enter');
  assert.equal(await focus(), 'field-toc');
  await key('Space');
  await op('undo').click();
  assert.equal(await field('toc').isChecked(), true);
  await op('redo').click();
  assert.equal(await field('toc').isChecked(), false);
  await op('discard').focus();
  await key('Enter');
  assert.equal((await state()).dialog.kind, 'discard');
  await key('Escape');
  assert.equal(await focus(), 'discard');
  assert.equal(await field('toc').isChecked(), false);
  await op('discard').click();
  await page.locator('#entries button').last().click();
  assert.equal(await field('toc').isChecked(), true);
  assert.equal((await state()).dirty, false);
  for (const theme of ['深海', '纸墨', '高对比', '暮色']) {
    await op('cycle_theme').click();
    assert.equal((await state()).theme.name, theme);
    await audit(page, theme);
  }
  await op('motion').click();
  await op('art').click();
  assert.equal(await page.locator('#illustration').isVisible(), false);
  await op('discard').click();
  await page.locator('#entries button').last().click();
  assert.equal(await page.locator('#illustration').isVisible(), true);
  await field('size').fill('1');
  await op('save').click();
  assert.equal(await focus(), 'field-size');
  assert.equal(await field('size').getAttribute('aria-invalid'), 'true');
  assert.deepEqual(await saved(), reading);
  await key('Escape');
  assert.equal(await field('size').inputValue(), '19');
  await field('name').fill('夏'.repeat(33));
  await op('save').click();
  assert.equal(await focus(), 'field-name');
  assert.equal(await field('name').inputValue(), '夏'.repeat(33));
  assert.deepEqual(await saved(), reading);
  await field('name').fill('👩‍👩‍👧‍👦'.repeat(32));
  await op('save').click();
  assert.equal((await saved()).fields.name, '👩‍👩‍👧‍👦'.repeat(32));
  await end();
}

async function profile(browser, url, engine) {
  const {page, open, end, focus, state, saved, op, field, key, notify} = await pageFor(browser, url);
  await open('/profile/');
  await audit(page, 'profile');
  await op('save').click();
  assert.equal(await focus(), 'field-name');
  assert.equal(await field('alias').getAttribute('aria-invalid'), 'true');
  assert.equal(await field('source').isEditable(), false);
  assert.equal(await field('sync').isEnabled(), false);
  await field('source').focus();
  // macOS WebKit uses Option+Tab for all controls with default keyboard settings.
  await key(engine === 'webkit' && process.platform === 'darwin' ? 'Alt+Tab' : 'Tab');
  assert.equal(await focus(), 'field-check');
  await field('name').fill('<b>初夏</b>');
  assert.equal(await page.locator('b').count(), 0);
  await field('alias').fill('guest');
  await field('check').click();
  await page.waitForFunction(() => document.querySelector('#meter').value > 0);
  const {task: first} = await state();
  await op('cancel_task').click();
  await notify('任务已取消');
  assert.equal((await state()).task, null);
  await field('check').click();
  assert.notEqual((await state()).task.ticket, first.ticket);
  await field('name').focus();
  await page.evaluate(() => {
    const name = document.querySelector('#field-name');
    name.setSelectionRange(2, 4);
    window.notices = [];
    new MutationObserver(() => window.notices.push(document.querySelector('#notice').textContent))
      .observe(document.querySelector('#notice'), {childList: true});
  });
  await notify('是保留名称');
  assert.equal(await focus(), 'field-name');
  assert.deepEqual(await field('name').evaluate(n => [n.selectionStart, n.selectionEnd]), [2,4]);
  const progress = await page.evaluate(() => window.notices.filter(x => x.startsWith('进度')));
  assert.equal(new Set(progress).size, progress.length);
  assert(progress.length <= 4);
  assert.equal(await op('retry').isVisible(), true);
  await audit(page, 'failed task');
  await field('alias').fill('meadow_2');
  await op('retry').click();
  await notify('不在本地保留列表');
  assert.equal(await op('retry').isVisible(), false);
  await op('save').click();
  assert.equal((await saved()).fields.alias, 'meadow_2');
  await page.reload();
  await page.waitForSelector('body[data-ready]');
  assert.equal(await field('name').inputValue(), '<b>初夏</b>');
  await end();
}

async function grid(browser, url) {
  const {page, open, end, focus, state, saved, field, key, op} = await pageFor(browser, url);
  await open();
  const cells = page.locator('#cells');
  const view = page.locator('#view');
  await view.click();
  await cells.locator('pre').first().waitFor();
  assert.equal(await focus(), 'grid');
  assert.equal(await page.getByRole('textbox', {name: '方案名称'}).count(), 0);
  await audit(page, 'grid');
  await key('ArrowRight');
  await key('ArrowDown');
  await key('Space');
  for (const width of [920, 375, 376, 390, 320, 1024, 1460]) {
    await atWidth(page, width, 590);
    const text = (await cells.innerText()).replace(/\s+/g, '');
    assert(text.includes('首行缩进−3em+'), text.slice(0, 200));
    assert(text.includes('>*标题加粗[]关闭'), text.slice(0, 200));
    assert.equal(await focus(), 'grid');
  }
  const plus = cells.locator('pre').filter({hasText: '首'}).locator('span').filter({hasText: '+'}).first();
  await plus.click();
  assert.equal((await state()).form.nodes[0].control.value, 4);
  await key('ArrowLeft');
  await key('ArrowDown');
  await key('ArrowDown');
  await key('ArrowDown');
  await key('Enter');
  await page.locator('#entries button').last().click();
  await page.locator('#grid').focus();
  await key('ArrowDown');
  await key('ArrowRight');
  await key('ArrowDown');
  await key('Enter');
  assert.equal(await focus(), 'edit-text');
  await page.fill('#edit-text', '撤销这个编辑');
  await key('Escape');
  assert.equal((await state()).form.nodes[5].control.value, '晚风');
  await key('Enter');
  await page.fill('#edit-text', reading.fields.name);
  await key('Enter');
  await op('save').click();
  assert.deepEqual(await saved(), reading);
  await view.click();
  assert.equal(await field('name').inputValue(), reading.fields.name);
  assert.equal(await field('bold').isChecked(), false);
  await view.click();
  await key('Tab');
  assert.notEqual(await focus(), 'grid');
  await page.locator('#grid').focus();
  await key('Escape');
  assert.equal(await focus(), 'field-name');
  await end();
}

module.exports = {settings, profile, grid};
