const assert = require('node:assert/strict');
const {audit,atWidth,pageFor,targets} = require('./harness.cjs');

async function outlineAndScale(browser,url) {
  const {page,open,op,end,focus,key,value} = await pageFor(browser,url,{
    hasTouch:true, viewport:{width:393,height:852}
  });
  await open('/gallery/');
  assert.equal(await page.locator('#examples a[href="../adjust/"]').count(),1);
  await page.locator('#examples a[href="../monitor/"]').tap();
  await page.waitForSelector('body[data-ready="monitor"]');
  const outline = () => page.locator('.controls [data-role=heading]').evaluateAll(nodes =>
    nodes.map(n => [n.localName,n.textContent,n.tabIndex]));
  const expected = [['h1','值守概览',-1],['h2','调节灯光',-1],['h3','信号设置',-1],['h2','潮位曲线',-1]];
  await op('inc:power').focus();
  await page.evaluate(() => { window.initialHeading=document.querySelector('h3'); });
  for (const [width,height,zoom] of [[1440,960,100],[320,625,100],[393,852,200],[844,390,125],[393,852,100]]) {
    await page.evaluate(z=>document.documentElement.style.fontSize=z+'%',zoom);
    await atWidth(page,width,height);
    assert.deepEqual(await outline(),expected);
    assert.equal(await page.evaluate(()=>document.querySelector('h3')===window.initialHeading),true);
    assert.equal(await focus(),'inc:power');
    assert.equal(await page.getByRole('heading',{level:3,name:'信号设置'}).count(),1);
    assert.equal(await page.locator('[data-role="read"]').filter({hasText:/光束强度\s+76%/}).count(),1);
    await targets(page);
  }
  await key('Enter');
  assert.equal(await value('power'),77);
  assert.equal(await focus(),'inc:power');
  await op('field:power').tap();
  assert.equal((await outline()).length,1);
  assert.equal((await outline())[0][0],'h1');
  await op('cancel').tap();
  assert.deepEqual(await outline(),expected);
  await audit(page,'nested headings after editing');
  await end();
}

async function browseAndRead(browser, url) {
  const {page,open,end,op,key,focus} = await pageFor(browser,url);
  await open('/gallery/');
  await op('widget:view:stations').click();
  const summary = page.locator('[data-role="read"]').filter({hasText:/\/\s+灯光/});
  assert.match(await summary.textContent(),/雾角灯塔/);
  await op('widget:coast:row-pier').click();
  assert.match(await summary.textContent(),/西栈桥/);
  for (const size of [2120,322,815]) {
    await atWidth(page,size);
    assert.match(await summary.textContent(),/西栈桥/);
    const row=await op('widget:coast:row-pier').boundingBox();
    const heading=await page.getByRole('heading',{name:'站点详情'}).boundingBox();
    if(size===322)assert(heading.y>row.y);
    if(size===2120)assert(heading.x>=row.x+row.width);
  }
  await op('widget:view:stations').focus();
  await key('ArrowRight');
  assert.equal(await focus(),'widget:view:log');
  assert.equal(await page.getByRole('heading',{name:'站点详情'}).count(),0);
  await audit(page,'log after leaving browse preset');
  await end();
}
async function shortGallery(browser,url) {
  const {page,open,end,op,value}=await pageFor(browser,url,{
    hasTouch:true,viewport:{width:320,height:625}
  });
  await open('/gallery/');
  for(const [width,height] of [[320,625],[320,568],[360,640],[393,852],[690,680],[320,625]]) {
    await atWidth(page,width,height);
    const button=await op('inc:power').boundingBox();
    const limit=await page.locator('#dock').evaluate(n=>n.hidden?innerHeight:n.getBoundingClientRect().top);
    assert(button.y >= 0 && button.y+button.height <= limit, JSON.stringify({width,height,button,limit}));
    assert(button.width>=48 && button.height>=48);
    assert.equal(await page.evaluate(()=>window.scrollY),0);
  }
  // Tap the *visible bottom edge* without Playwright scrolling it into view.
  const rect=await op('inc:power').boundingBox();
  await page.touchscreen.tap(rect.x+rect.width/2,rect.y+rect.height-3);
  assert.equal(await value('power'),77);
  await end();
}

module.exports={outlineAndScale,browseAndRead,shortGallery};
