const assert = require('node:assert/strict');
const {pageFor} = require('./harness.cjs');

async function visualBaseline(browser, url) {
  for (const deviceScaleFactor of [1, 1.25, 2]) {
    const {page,open,end,op,focus,value} = await pageFor(browser,url,{deviceScaleFactor});
    await open('/monitor/');
    await op('inc:power').focus();
    const result = await page.evaluate(async () => {
      const {paint,metrics,resetFonts} = await import('./grid.js');
      const plane = document.body.appendChild(document.createElement('div'));
      plane.style.cssText = 'position:fixed;inset:0;pointer-events:none';
      const dpr = devicePixelRatio;
      const draw = (labels,bold=false,size=16) => {
        const ink = labels.map((text,i) => ({text,bold,x:10*i,y:0,w:10,h:1,color:0xffffff}));
        plane.style.fontSize = size+'px';
        const unit = metrics(plane);
        paint(plane,{ink,cols:labels.length*10,rows:1,theme:{}},unit);
        return unit;
      };
      const diff = [];
      for (const size of [16,20,32]) for (const bold of [false,true]) {
        const {cw} = draw(['TIDELINE','值','照','1064'],bold,size);
        const canvas = plane.firstElementChild;
        const {width,height} = canvas;
        const {data} = canvas.getContext('2d').getImageData(0,0,width,height);
        const centers = [0,1,2,3].map(i => {
          let lo = height, hi = -1;
          for (let y=0; y<height; y++)
            for (let x=Math.round(i*10*cw*dpr); x<Math.round((i+1)*10*cw*dpr); x++)
              if (data[(y*width+x)*4+3] > 85) {lo=Math.min(lo,y);hi=Math.max(hi,y);}
          return hi < lo ? NaN : (lo+hi)/(2*dpr);
        });
        diff.push([size,bold,centers[1]-centers[0],centers[2]-centers[3]]);
      }
      // Deliberately inject opposite metrics for the two weights. Fonts on
      // CI machines need not have the same CJK coverage as the developer's.
      resetFonts();
      const ctx = plane.firstElementChild.getContext('2d');
      const rows = [], probes = [];
      ctx.measureText = s => {
        probes.push(s);
        const y = s === 'H08' ? 0 : ctx.font.includes('bold') || ctx.font.includes('700') ? 3 : -3;
        return {actualBoundingBoxAscent:8-y,actualBoundingBoxDescent:8+y};
      };
      ctx.fillText = (s,x,y) => rows.push([s,y]);
      const samples = ['g7','国','。','，','𠀀','７','p9','e\u0301','🌊','〰️'];
      for (const weight of [false,true,false]) draw(samples,weight);
      const cached = probes.length;
      plane.style.fontFamily = 'Courier, monospace';
      draw(['中']);
      const changed = probes.length;
      resetFonts();
      ctx.measureText = () => ({});
      draw(['7','国']);
      const fallback = rows.slice(-2).map(r=>r[1]);
      resetFonts();
      ctx.measureText = s => ({actualBoundingBoxAscent:s==='H08'?10:400,actualBoundingBoxDescent:2});
      draw(['7','国']);
      const limited = rows.at(-1)[1]-rows.at(-2)[1];
      resetFonts();
      plane.remove();
      document.fonts.dispatchEvent(new Event('loadingdone'));
      await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
      return {diff,rows,cached,changed,probes,fallback,limited,dpr};
    });
    for (const [size,bold,a,b] of result.diff)
      assert.ok([a,b].every(d=>Number.isFinite(d) && Math.abs(d)<=1.5),
        JSON.stringify({deviceScaleFactor,size,bold,a,b}));
    for (const [index,sign] of [1,-1,1].entries()) {
      const group = result.rows.slice(index*10,(index+1)*10);
      const shift = sign*Math.round(3*result.dpr)/result.dpr;
      for (let j=0;j<group.length;++j)
        assert.ok(Math.abs(group[j][1]-group[0][1]-(j>=1 && j<=5 ? shift : 0))<.001,
          JSON.stringify({index,shift,group}));
    }
    assert.equal(result.cached,4);
    assert.equal(result.changed,6);
    assert.deepEqual(result.probes,['H08','国中','H08','国中','H08','国中']);
    assert.equal(result.fallback[0],result.fallback[1]);
    assert.ok(result.limited>0 && result.limited<=4);
    assert.equal(await focus(),'inc:power');
    const box = await op('inc:power').boundingBox();
    await page.mouse.move(box.x+box.width/2,box.y+box.height/2);
    await page.mouse.down();
    await page.evaluate(()=>document.fonts.dispatchEvent(new Event('loadingdone')));
    assert.equal(await op('inc:power').getAttribute('data-down'),'');
    await page.mouse.up();
    assert.equal(await value('power'),77);
    await end();
  }
}
module.exports = {visualBaseline};
