const assert = require('node:assert/strict');
const {audit,pageFor,atWidth}=require('./harness.cjs');
async function input(browser,url) {
  const {page,open,end,key,field,edit,op,scope,focus,saved,value}=await pageFor(browser,url);
  await open();
  await edit('name','候选 / v ? q',false);
  await op('edit').dispatchEvent('compositionstart');
  await key('Control+s');
  await key('Enter');
  await scope('edit');
  assert.equal(await saved(),null);
  await op('edit').dispatchEvent('compositionend');
  await key('Enter');
  assert.equal(await value('name'),'候选 / v ? q');
  await key('/');
  await op('search').dispatchEvent('compositionstart');
  // Playwright's fill completes its own composition on Firefox. Simulate an
  // uncommitted candidate and keep the IME session open until compositionend.
  await op('search').evaluate(input => {
    input.value = '标题加粗';
    input.dispatchEvent(new InputEvent('input', {
      bubbles: true, data: input.value, inputType: 'insertCompositionText', isComposing: true
    }));
  });
  await key('Enter');
  await scope('palette');
  assert((await op('pick:1').count())>0);
  await op('search').dispatchEvent('compositionend');
  assert.equal(await op('pick:1').count(),0);
  await key('Enter');
  assert.equal(await focus(),'field:bold');
  await key('ArrowUp');
  await key('ArrowRight');
  assert.equal(await value('indent'),3);
  await field('indent').click();
  await op('edit').fill('-');
  await key('Enter');
  assert.equal(await focus(),'edit');
  assert.equal(await op('edit').inputValue(),'-');
  await audit(page,'invalid numeric draft');
  await op('cancel').click();
  assert.equal(await value('indent'),3);
  await atWidth(page,320,480);
  await audit(page,'narrow grid');
  await end();
}

async function persistence(browser,url) {
  const {page,context,open,end,state,saved,op,edit,notify}=await pageFor(browser,url);
  await open();
  const other=await context.newPage();
  await other.goto(url+'/');
  await other.waitForSelector('body[data-ready]');
  await edit('name','另一页');
  await op('save').click();
  await other.click('[data-op="field:name"]');
  await other.fill('[data-op=edit]','本页');
  await other.click('[data-op=commit]');
  await other.click('[data-op=save]');
  await other.waitForFunction(()=>document.querySelector('#error').textContent.includes('其他页面'));
  assert.equal((await saved()).fields.name,'另一页');
  await other.close();
  await page.evaluate(()=>localStorage.setItem('cellweft.settings.v1','broken'));
  await page.reload();
  await notify('保护原内容');
  await edit('name','草稿');
  await op('save').click();
  await notify('保存失败');
  assert.equal((await state()).dirty,true);
  assert.equal(await page.evaluate(()=>localStorage.getItem('cellweft.settings.v1')),'broken');
  await end();
  const blocked=await pageFor(browser,url);
  await blocked.context.addInitScript(()=>{
    Object.defineProperty(window,'localStorage',{get(){throw new Error('denied');}});
  });
  await blocked.open();
  await blocked.notify('浏览器不允许');
  await blocked.edit('name','本次草稿');
  await blocked.op('save').click();
  await blocked.notify('保存失败');
  assert.equal((await blocked.state()).dirty,true);
  await blocked.end();
}
module.exports={input,persistence};
