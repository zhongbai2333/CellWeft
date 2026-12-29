const assert = require('node:assert/strict');
const {audit, pageFor, targets, atWidth} = require('./harness.cjs');

async function overlays(browser, url, engine) {
  for (const phone of [false,true]) {
    const {page,open,end,op,field,scope,focus,key,state,notify} = await pageFor(browser,url,
      phone ? {viewport:{width:390,height:760},hasTouch:true} : {reducedMotion:'no-preference'});
    const bar = page.locator('.cw-flash');
    const picture = async name => {
      if (process.env.CW_LAYERS_DIR) await page.screenshot({
        path:process.env.CW_LAYERS_DIR+'/'+(phone?'phone-':'desktop-')+name+'.png'});
    };
    try {
      await open('/layers/');
      await scope('splash');
      const start = await page.evaluate(() => history.length);
      assert.equal(await focus(),'back');
      assert.equal(await field('review').count(),0);
      assert.equal(await page.getByRole('dialog').getAttribute('aria-modal'),'true');
      await picture('opening');
      if (phone) {
        await targets(page);
        await op('back').tap();
        await scope('main');
        assert.ok((await state()).task, 'skip keeps the loader alive');
      } else {
        await audit(page, 'opening');
        await scope('main');
      }
      await op('progress').waitFor({state:'detached'});
      assert.equal((await state()).task,null);
      // Inspect both edges in one turn before any animation frame can run.
      // The visible button must already be the real, focusable hit target.
      const edges = await field('review').evaluate(trigger => {
        const edge = () => {
          const layer = document.querySelector('.cw-transition');
          const target = document.activeElement;
          const r = target.getBoundingClientRect();
          return [layer?.dataset.kind ?? null, target.dataset.op,
            document.elementFromPoint(r.left+r.width/2, r.top+r.height/2) === target];
        };
        trigger.click();
        const opened = edge();
        document.querySelector('[data-op="back"]').click();
        return [opened, edge()];
      });
      assert.deepEqual(edges, [[phone ? null : 'open','pick:0',true],
        [phone ? null : 'close','field:review',true]]);
      await field('dock').click();
      await scope('choose');
      assert.equal(await field('review').count(),0);
      await picture('choice');
      await op('pick:1').click();
      await scope('main');
      assert.equal(await focus(),'field:dock');
      await field('review').click();
      await scope('popup');
      assert.equal(await focus(),'pick:0');
      assert.equal(await field('dock').count(),0);
      assert.equal(await page.getByRole('dialog').getAttribute('aria-label'),'确认交接');
      if (phone) await targets(page);
      await picture('popup');
      await audit(page,'modal');
      if (!phone && engine === 'chromium') {
        await page.emulateMedia({forcedColors:'active'});
        await page.waitForFunction(() => matchMedia('(forced-colors:active)').matches);
        await atWidth(page,960,620);
        await picture('contrast');
        assert.equal(await field('review').count(),0);
        assert.equal(await focus(),'pick:0');
        await page.emulateMedia({forcedColors:'none'});
      }
      await key('Shift+Tab');
      assert.equal(await focus(),'back');
      await key('Tab');
      assert.equal(await focus(),'pick:0');
      await key('Escape');
      await scope('main');
      assert.equal(await focus(),'field:review');
      await field('review').click();
      await scope('popup');
      await op('pick:0').click();
      await scope('main');
      assert.equal(await focus(),'field:review');
      await bar.waitFor();
      await notify('交接单已确认');
      assert.equal(await bar.getAttribute('aria-hidden'),'true');
      assert.equal(await bar.evaluate(el=>getComputedStyle(el).pointerEvents),'none');
      assert.ok((await bar.boundingBox()).x<64);
      const label = await op('title').boundingBox();
      const bounds = await bar.boundingBox();
      if (phone && label) assert.ok(bounds.y + bounds.height <= label.y || bounds.y >= label.y + label.height,
        'the free top row should protect the heading');
      await picture('toast');
      await audit(page,'notice');
      // Opening a modal hides the banner. Neither opening nor returning should
      // write the old status or the same event to a live region again.
      const live = await page.evaluateHandle(() => {
        const events = [];
        const observer = new MutationObserver(changes => events.push(...changes));
        for (const id of ['notice','error']) observer.observe(document.getElementById(id),
          {childList:true,subtree:true,characterData:true});
        return {events,observer};
      });
      await field('review').click();
      await scope('popup');
      assert.equal(await bar.count(),0);
      await key('Escape');
      await scope('main');
      assert.equal(await live.evaluate(({events,observer}) => {
        observer.disconnect();
        return events.length;
      }),0);
      await live.dispose();
      await field('ping').click();
      await field('ping').click();
      await notify('提醒已送达');
      assert.equal(await bar.count(),1);
      assert.equal(await focus(),'field:ping');
      await atWidth(page,phone ? 320:960,550);
      await bar.waitFor({state:'detached',timeout:5000});
      assert.equal(await focus(),'field:ping');
      assert.equal(await page.evaluate(()=>history.length),start);
      await field('review').click();
      await atWidth(page,320,190);
      await op('back').click();
      await scope('main');
    } finally {
      await end();
    }
  }
}
module.exports = {overlays};
