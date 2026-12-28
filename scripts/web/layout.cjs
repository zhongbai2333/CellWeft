const assert = require('node:assert/strict');
const {audit,atWidth,pageFor,targets}=require('./harness.cjs');
async function studio(browser,url) {
  const {page,open,end,op,key,field,focus,edit,saved,value}=await pageFor(browser,url);
  await open('/studio/');
  await audit(page,'studio');
  const wide=async()=>Math.abs((await field('size').boundingBox()).y-(await field('title_size').boundingBox()).y)<1;
  assert(await wide());
  const slider=op('range:size');
  assert.equal(await slider.inputValue(),'18');
  await slider.press('ArrowRight');
  assert.equal(await value('size'),19);
  await key('Control+z');
  assert.equal(await value('size'),18);
  await op('option:align:2').click();
  assert.equal(await value('align'),'right');
  await op('undo').click();
  assert.equal(await value('align'),'center');
  await edit('size','31');
  await op('save').click();
  assert.equal(await focus(),'field:title_size');
  await edit('title_size','36');
  await atWidth(page,490,620);
  assert(!await wide());
  await atWidth(page,1250,650);
  assert(await wide());
  await edit('name','归潮 🌊');
  await op('save').click();
  assert.equal((await saved()).fields.name,'归潮 🌊');
  await op('preview').click();
  assert.match(await op('description').textContent(),/归潮/);
  await op('back').click();
  for (const part of ['正文段落','章节标题','方案管理']) assert.equal(await page.getByRole('heading',{name:part}).count(),1);
  await end();
  const phone=await pageFor(browser,url,{hasTouch:true,viewport:{width:390,height:844}});
  await phone.open('/studio/');
  for(const width of [280,320,360,393,478,668,834]) {
    await atWidth(phone.page,width);
    await targets(phone.page);
  }
  await atWidth(phone.page,390,844);
  await phone.op('option:align:0').tap();
  await phone.field('bold').tap();
  await phone.op('save').tap();
  assert.equal((await phone.saved()).fields.align,'left');
  assert.equal(await phone.value('bold'),false);
  await phone.page.evaluate(()=>document.documentElement.style.fontSize='200%');
  await atWidth(phone.page,320,640);
  await targets(phone.page);
  await phone.op('inc:indent').tap();
  assert.equal(await phone.value('indent'),3);
  await audit(phone.page,'large-text touch studio');
  await phone.end();
}

// DOM contrast audits cannot see the glyphs on a canvas. Sample opaque
// pixels in the title, where the rest of the first strip is transparent.
async function titleMatchesSystem(page) {
  return page.evaluate(() => {
    const canvas=document.querySelector('#ink canvas');
    const {x,y,width,height}=canvas.getBoundingClientRect();
    const title=document.querySelector('[data-op=title]').getBoundingClientRect();
    const sx=canvas.width/width, sy=canvas.height/height;
    const pixels=canvas.getContext('2d').getImageData(
      (title.x-x)*sx,(title.y-y)*sy,title.width*sx,title.height*sy).data;
    const rgb=getComputedStyle(document.documentElement).color.match(/\d+/g).slice(0,3).map(Number);
    let count=0;
    for (let k=0;k<pixels.length;k+=4) {
      if (pixels[k+3]>240 && rgb.every((c,i)=>Math.abs(c-pixels[k+i])<=8)) count++;
    }
    return count>4;
  });
}

// Check the accessibility tree separately from the visual grid. Some engines
// only emulate the requested color scheme, so log forced-color support.
async function accessibleGrid(browser,url,engine) {
  for (const colorScheme of ['light','dark']) {
    const {page,open,end,op,key,focus,saved}=await pageFor(browser,url,{forcedColors:'active',colorScheme});
    await open('/studio/');
    const active=await page.evaluate(()=>matchMedia('(forced-colors: active)').matches);
    console.log('forced colors',colorScheme,active);
    if (engine==='chromium') assert(active);
    if (active) assert(await titleMatchesSystem(page),'canvas title must use system foreground');
    const tree=()=>page.locator('main').ariaSnapshot();
    assert.match(await tree(),/switch "标题加粗" \[checked\]/);
    assert.doesNotMatch(await tree(),/━━━━|\[x\]/);
    await audit(page,'grid '+colorScheme);
    if (active) {
      await page.emulateMedia({colorScheme:colorScheme==='light'?'dark':'light',forcedColors:'active'});
      await page.evaluate(()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done))));
      assert(await titleMatchesSystem(page),'a scheme change must repaint the title without resizing');
    }
    await key('Control+k');
    await op('search').fill('方案名称');
    assert.match(await tree(),/dialog "查找设置与命令"/);
    assert.doesNotMatch(await tree(),/标题加粗|其他示例/);
    await key('Enter');
    assert.equal(await focus(),'field:name');
    await key('Enter');
    await op('edit').fill('春日小径');
    assert.match(await tree(),/textbox "方案名称": 春日小径/);
    await audit(page,'editing '+colorScheme);
    await key('Enter');
    await key('Control+s');
    assert.equal((await saved()).fields.name,'春日小径');
    assert.equal(await focus(),'field:name');
    await audit(page,'saved '+colorScheme);
    await end();
  }
}

module.exports={studio,accessibleGrid};
