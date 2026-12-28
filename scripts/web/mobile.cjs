const assert = require('node:assert/strict');
const {audit,atWidth,pageFor,targets}=require('./harness.cjs');

async function touch(browser,url) {
  const {page,open,end,value,op,field,scope,saved}=await pageFor(browser,url,{hasTouch:true,viewport:{width:390,height:844}});
  await open();
  assert.equal(await page.locator('#terminal').getAttribute('data-touch'),'true');
  for (const w of [280,320,360,390,412,550,844,1024,1440]) {
    await atWidth(page,w);
    await targets(page);
  }
  await atWidth(page,390,844);
  const plus = op('inc:indent');
  const box=await plus.boundingBox();
  assert(box.width>=48 && box.height>=48);
  await page.touchscreen.tap(box.x+3, box.y+box.height-3);
  assert.equal(await value('indent'),3);
  // Simulate a pointer that leaves and returns. A subsequent synthetic click
  // must not change the value, including after a pointer cancellation.
  for (const type of ['pointermove','pointercancel']) {
    const start={isPrimary:true,pointerType:'touch',pointerId:5,clientX:70,clientY:170};
    await plus.dispatchEvent('pointerdown',start);
    await plus.dispatchEvent(type,{...start,clientY:118});
    await plus.dispatchEvent('pointerup',start);
    await plus.dispatchEvent('click',{detail:1});
    assert.equal(await value('indent'),3);
  }
  await field('bold').tap();
  assert.equal(await value('bold'),false);
  await field('font').tap();
  await scope('choose');
  await targets(page);
  await op('pick:2').tap();
  assert.equal(await value('font'),'kai');
  await field('name').tap();
  await op('edit').fill('平板的书房');
  await targets(page);
  await op('commit').tap();
  await op('save').tap();
  assert.equal((await saved()).fields.name,'平板的书房');
  await op('find').tap();
  await targets(page);
  await audit(page,'touch palette');
  await op('back').tap();
  await audit(page,'touch TUI');
  await end();
}

async function staleJob(browser,url) {
  const {page,open,end,op,field,state,notify}=await pageFor(browser,url);
  await open();
  await field('proof').click();
  const old=(await state()).task.ticket;
  await op('stop').click();
  await field('proof').click();
  const fresh=(await state()).task.ticket;
  assert.notEqual(fresh,old);
  await page.evaluate(async ticket=>(await import('./cellweft.js')).cw_step(ticket),old);
  assert.equal((await state()).task.ticket,fresh);
  await notify('检查');
  await op('stop').waitFor({state:'detached'});
  assert.equal((await state()).task,null);
  await end();
}

async function draft(browser,url) {
  const {page,open,end,key,op,edit,focus,value}=await pageFor(browser,url,{hasTouch:true,viewport:{width:360,height:740}});
  await open('/studio/');
  await edit('name','归潮 🌊',false);
  const editor=await op('edit').elementHandle();
  await op('edit').evaluate(el=>el.setSelectionRange(1,2));
  for (const width of [820,320,1024,390]) {
    await atWidth(page,width,410);
    assert(await editor.evaluate(n=>n===document.activeElement && n.selectionStart===1 && n.selectionEnd===2));
    await targets(page);
  }
  await key('Escape');
  assert.equal(await value('name'),'海边来信');
  assert.equal(await focus(),'field:name');
  await end();
}

async function keyboardViewport(browser,url) {
  const {page,open,end,op,scope,focus}=await pageFor(browser,url,{hasTouch:true,viewport:{width:320,height:390}});
  await open('/studio/');
  const bar = page.locator('#dock');
  await bar.waitFor({state:'visible'});
  const footer = await bar.boundingBox();
  assert(footer.y + footer.height <= 390.5);
  await op('find').tap();
  await scope('palette');
  const search = op('search');
  const input = await search.elementHandle();
  await search.fill('i');
  await atWidth(page,320,185);
  await targets(page);
  assert(await input.evaluate(el => el === document.activeElement && el.value === 'i'));
  const back = await op('back').boundingBox();
  const box = await search.boundingBox();
  assert.equal(back.y, box.y);
  assert(back.x >= box.x + box.width && back.y + back.height <= 185);
  await op('back').tap();
  await scope('main');
  assert.equal(await focus(),'find');
  await end();
}

async function adaptiveInput(browser,url) {
  const {page,open,end,op,key,focus,value}=await pageFor(browser,url,{hasTouch:true,viewport:{width:825,height:760}});
  await open('/studio/');
  const slider=op('range:size');
  await slider.waitFor();
  const start={isPrimary:true,pointerType:'touch',pointerId:6,clientX:180,clientY:180};
  for (const cancel of ['vertical','pointercancel','reflow']) {
    await slider.dispatchEvent('pointerdown',start);
    await slider.evaluate(el=>{
      el.value='22';
      el.dispatchEvent(new Event('input',{bubbles:true}));
    });
    if (cancel==='reflow') await atWidth(page,830,750);
    else if (cancel==='vertical') await slider.dispatchEvent('pointermove',{...start,clientY:250});
    else await slider.dispatchEvent('pointercancel',start);
    // Some engines finish a cancelled range interaction with a change event.
    await slider.dispatchEvent('change');
    assert.equal(await value('size'),18,cancel);
    assert.equal(await slider.inputValue(),'18');
    assert.equal(await slider.getAttribute('aria-valuetext'),'18 px');
    assert.equal(await slider.evaluate(el=>el.style.background),'');
  }
  const track=await slider.boundingBox();
  const mid=track.y+track.height/2;
  await page.mouse.move(track.x+track.width*0.3,mid);
  await page.mouse.down();
  await page.mouse.move(track.x+track.width*0.9,mid,{steps:8});
  await page.mouse.up();
  assert((await value('size'))>21);
  await key('Control+z');
  assert.equal(await value('size'),18);
  await page.touchscreen.tap(track.x+track.width*0.8,mid);
  await page.waitForFunction(()=>Number(document.querySelector('[data-op="range:size"]').value)>21);
  assert((await value('size'))>21);
  await key('Control+z');
  assert.equal(await value('size'),18);
  await slider.focus();
  await key('ArrowRight');
  assert.equal(await value('size'),19);
  await atWidth(page,390,740);
  assert.equal(await focus(),'field:size');
  const cols=await page.locator('#terminal').getAttribute('data-cols');
  await page.evaluate(()=>document.documentElement.style.fontSize='175%');
  await page.waitForFunction(prev=>document.querySelector('#terminal').dataset.cols!==prev,cols);
  assert.equal((await op('inc:size').boundingBox()).height,48);
  await targets(page);
  await end();
}
module.exports={touch,staleJob,draft,keyboardViewport,adaptiveInput};
