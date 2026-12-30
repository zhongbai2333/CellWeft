// Draw independent tiles to avoid both canvas dimension limits and a
// screen reader interpreting the decorative characters as ordinary text.
export const rgb = n => '#' + n.toString(16).padStart(6, '0');
const forced = matchMedia('(forced-colors: active)');

export function metrics(app) {
  const style = getComputedStyle(app);
  const font = parseFloat(style.fontSize) || 16;
  const width = app.clientWidth;
  const cw = Math.min(Math.max(8,Math.ceil(font * 0.55)), Math.max(1, width / 12));
  const coarse = matchMedia('(any-pointer: coarse)').matches || width <= 640;
  const line = Math.max(24, Math.ceil(font * 1.5));
  const rh = coarse && line >= 40 ? Math.max(48, line) : line;
  const view = window.visualViewport;
  const viewport = view && view.scale === 1 ? Math.min(innerHeight, view.height) : innerHeight;
  const body = getComputedStyle(document.body);
  const height = viewport - parseFloat(body.paddingTop) - parseFloat(body.paddingBottom);
  return {
    cw, rh, font:Math.min(font, cw * 2), family:style.fontFamily,
    // The ABI uses two unsigned 16-bit dimensions.
    cols: Math.max(12, Math.min(0xffff, Math.floor(width / cw))),
    rows: Math.max(6, Math.min(0xffff, Math.floor(height / rh))),
    minW:coarse ? Math.ceil(48 / cw) : 1,
    minH:coarse ? Math.ceil(48 / rh) : 1,
  };
}

// A pinned suffix stays in document reading order. Layout and hit targets
// share the same origin even with a safe area or a browser zoom change.
export function bands(scene) {
  const start = scene.rows - scene.footer;
  const inside = r => r.y < start;
  const tail = list => list.filter(r => !inside(r)).map(r => ({...r, y:r.y-start}));
  return scene.footer
    ? [{...scene, rows:start, ink:scene.ink.filter(inside), nodes:scene.nodes.filter(inside)},
       {...scene, rows:scene.footer, ink:tail(scene.ink), nodes:tail(scene.nodes)}]
    : [scene, {...scene, rows:0, ink:[], nodes:[]}];
}

// One font pair for the visible tiles, footer and animation planes. Changing
// a web font can change its ink even if the computed CSS stays identical.
let profile;
export function resetFonts() { profile = undefined; }

// The grid supplies either an ASCII span or an entire grapheme. Move Han
// punctuation with the ideographs, never center each glyph independently.
const han = /^[\u2e80-\u2fdf\u3000-\u303f\u31c0-\u31ef\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\ufe10-\ufe19\ufe30-\ufe6f\uff01-\uff60\u{20000}-\u{2fa1f}\u{30000}-\u{3347f}]/u;

function opticalShift(context, font, dpr) {
  const center = sample => {
    const m = context.measureText(sample);
    const top = -m.actualBoundingBoxAscent, bottom = m.actualBoundingBoxDescent;
    return bottom > top ? (top + bottom) / 2 : NaN;
  };
  const dy = (center('H08') - center('国中')) * dpr;
  if (!Number.isFinite(dy)) return 0;
  const cap = Math.floor(font * dpr / 4);
  return Math.sign(dy) * Math.min(cap, Math.round(Math.abs(dy))) / dpr;
}

export function paint(container, scene, {cw, rh, font, family = 'ui-monospace, Menlo, Consolas, monospace'}) {
  const dpr = window.devicePixelRatio || 1;
  if (!profile || profile.font !== font || profile.family !== family || profile.dpr !== dpr)
    profile = {font, family, dpr, offsets:[]};
  const colCount = Math.max(1, Math.floor(3072 / (cw * dpr)));
  const rowCount = Math.max(1, Math.min(48, Math.floor(3072 / (rh * dpr))));
  const colors = scene.theme;
  // In WebKit a canvas can resolve system color keywords in a different
  // scheme from the page. Resolve both colors using the actual document.
  const system = forced.matches && getComputedStyle(document.documentElement);
  const paper = system && system.backgroundColor;
  const ink = system && system.color;
  const across = Math.ceil(scene.cols / colCount);
  const pieces = Array.from({length:across * Math.ceil(scene.rows / rowCount)}, () => []);
  // A tinted, inactive backdrop has no reliable forced-colors equivalent.
  // In that mode draw only the active panel and its outline.
  let behind = system && scene.overlay;
  for (const run of scene.ink) {
    if (behind) {
      if (run.text || run.x !== behind.x || run.y !== behind.y ||
          run.w !== behind.w || run.h !== behind.h) continue;
      behind = false;
    }
    const first = Math.floor(run.y / rowCount);
    const last = Math.floor((run.y + run.h - 1) / rowCount);
    const left = Math.floor(run.x / colCount);
    const right = Math.floor((run.x + run.w - 1) / colCount);
    for (let row = first; row <= last; row++)
      for (let col = left; col <= right; col++) pieces[row*across+col].push(run);
  }
  // Round the shared edges once in device pixels to avoid narrow seams at
  // fractional zoom. A glyph crossing a tile boundary is clipped on both sides.
  const bounds = container.getBoundingClientRect();
  const edge = (i, count, limit, unit) => Math.round(Math.min(i*count, limit)*unit*dpr);
  while (container.children.length > pieces.length) {
    const unused = container.lastChild;
    unused.width = unused.height = 0;
    unused.remove();
  }
  for (let i = 0; i < pieces.length; ++i) {
    let canvas = container.children[i];
    if (!canvas) canvas = container.appendChild(document.createElement('canvas'));
    const col = i % across, row = Math.floor(i / across);
    const x0 = edge(col, colCount, scene.cols, cw);
    const y0 = edge(row, rowCount, scene.rows, rh);
    const width = edge(col+1, colCount, scene.cols, cw)-x0;
    const height = edge(row+1, rowCount, scene.rows, rh)-y0;
    canvas.style.left = (x0/dpr) + 'px';
    canvas.style.top = (y0/dpr) + 'px';
    canvas.style.width = (width/dpr) + 'px';
    canvas.style.height = (height/dpr) + 'px';
    if (bounds.top + y0/dpr > 2 * innerHeight || bounds.top + (y0+height)/dpr < -innerHeight) {
      canvas.width = canvas.height = 0;
      continue;
    }
    if (canvas.width !== width) canvas.width = width;
    if (canvas.height !== height) canvas.height = height;
    const context = canvas.getContext('2d');
    context.setTransform(1, 0, 0, 1, 0, 0);
    context.clearRect(0, 0, width, height);
    context.setTransform(dpr, 0, 0, dpr, -x0, -y0);
    context.textAlign = 'center';
    context.textBaseline = 'middle';
    for (const {x,y,w,h,text,color,bold,strokes} of pieces[i]) {
      const reverse = color === colors.background || color === colors.surface;
      context.fillStyle = system ? (reverse ? paper : ink) : rgb(color);
      if (!text) {
        context.fillRect(x*cw, y*rh, w*cw, h*rh);
        continue;
      }
      // Common control marks must not depend on fallback glyph coverage.
      const cx = (x+w/2)*cw, cy = (y+h/2)*rh;
      // Block elements occupy precise fractions of a cell. Snap shared
      // edges to the same device pixel on both sides of a canvas tile.
      const block = text.codePointAt(0);
      if (block >= 0x2580 && block <= 0x2590 && text.length === 1) {
        const snap = v => Math.round(v*dpr)/dpr;
        const x1 = snap((x + (block === 0x2590 ? .5 : 0))*cw);
        const x2 = snap((x + (block > 0x2588 && block < 0x2590 ? (0x2590-block)/8 : 1))*cw);
        const y1 = snap((y + (block > 0x2580 && block < 0x2588 ? (0x2588-block)/8 : 0))*rh);
        const y2 = snap((y + (block === 0x2580 ? .5 : 1))*rh);
        context.fillRect(x1,y1,x2-x1,y2-y1);
        continue;
      }
      if (text.startsWith('■') || text.startsWith('▪')) {
        const filled = text.startsWith('■');
        const width = cw*(filled ? .76 : .42), height = filled ? Math.min(rh*.55,cw*1.4) : width;
        for (let j=0;j<w;j++) context.fillRect((x+j+.5)*cw-width/2,cy-height/2,width,height);
        continue;
      }
      if (text === '○' || text === '◉') {
        context.lineWidth = Math.max(1,cw*.12);
        context.strokeStyle = context.fillStyle;
        context.beginPath(); context.arc(cx,cy,cw*.41,0,2*Math.PI); context.stroke();
        if (text === '◉') {
          context.beginPath(); context.arc(cx,cy,cw*.21,0,2*Math.PI); context.fill();
        }
        continue;
      }
      if (text === '◆') {
        context.beginPath();
        context.moveTo(cx,cy-cw*.7); context.lineTo(cx+cw*.5,cy);
        context.lineTo(cx,cy+cw*.7); context.lineTo(cx-cw*.5,cy); context.fill();
        continue;
      }
      if (strokes) {
        context.strokeStyle = context.fillStyle;
        context.lineWidth = Math.max(1, font / 16) * (text.startsWith('━') ? 2 : 1);
        context.lineCap = 'square';
        context.beginPath();
        for (const [a,b,c,d] of strokes) {
          context.moveTo((x+w*a/12)*cw, (y+h*b/12)*rh);
          context.lineTo((x+w*c/12)*cw, (y+h*d/12)*rh);
        }
        context.stroke();
        continue;
      }
      context.font = (bold ? 'bold ' : '') + font + 'px ' + family;
      const dy = han.test(text) && !text.includes('\ufe0f')
        ? (profile.offsets[bold ? 1 : 0] ??= opticalShift(context, font, dpr)) : 0;
      context.fillText(text, cx, cy + .5 + dy, w*cw);
    }
  }
}

// Keep each input and button in the tree across ordinary repaints. Replacing
// an input even with an identical one loses IME candidates and selection.
export function reconcile(container, scene, {cw, rh}) {
  const previous = new Map(Array.from(container.children, el => [el.dataset.op, el]));
  const nodes = new Map();
  let cursor = container.firstElementChild;
  for (const r of scene.nodes) {
    const entry = ['input','number','textarea'].includes(r.role);
    const staticText = ['heading','status','read','label'].includes(r.role);
    const level = r.level >= 1 && r.level <= 6 && Number.isInteger(r.level)
      ? r.level : (r.id === 'title' ? 1 : 2);
    const tag = r.role === 'textarea' ? 'textarea' : entry || r.range ? 'input' :
      r.role === 'heading' ? 'h' + level : staticText ? 'div' : 'button';
    let el = previous.get(r.id);
    const fresh = !el || el.localName !== tag || el.dataset.role !== r.role;
    if (fresh) el = document.createElement(tag);
    else previous.delete(r.id);
    nodes.set(r.id, el);
    el.dataset.role = r.role;
    el.dataset.op = r.id;
    el.id = 'cw-' + r.id;
    const style = el.style;
    style.left = (r.x*cw) + 'px';
    style.top = (r.y*rh) + 'px';
    style.width = (r.w*cw) + 'px';
    style.height = (r.h*rh) + 'px';
    if (entry) {
      if (fresh) {
        if (tag !== 'textarea') el.type = 'text';
        el.inputMode = r.role === 'number' ? 'decimal' : 'text';
        el.autocomplete = 'off';
        el.enterKeyHint = tag === 'textarea' ? 'enter' : r.id === 'edit' ? 'done' : 'search';
        el.value = r.value;
      }
      el.setAttribute('aria-label', r.label);
    } else if (r.range) {
      const [min, value, max] = r.range;
      el.type = 'range';
      style.setProperty('--thumb-width',cw+'px');
      el.min = min; el.max = max; el.step = 1;
      if (!el.matches(':active')) el.value = value;
      el.setAttribute('aria-label', r.label);
      el.setAttribute('aria-valuetext', r.value);
    } else if (staticText) {
      if (r.role === 'read' && r.id.startsWith('field:')) el.tabIndex = -1;
      if (r.role === 'label') el.setAttribute('aria-hidden','true');
      else {
        const text = r.role === 'heading' ? r.label : [r.label, r.value, r.help].filter(Boolean).join('，');
        if (r.role === 'heading') el.setAttribute('aria-description', [r.value,r.help].filter(Boolean).join('，'));
        if (el.textContent !== text) el.textContent = text;
        // The drawing underneath is the visible text.
        el.style.clipPath = 'inset(50%)';
        el.style.overflow = 'hidden';
      }
    } else {
      el.type = 'button';
      const value = r.checked === null && !['button','option'].includes(r.role) && r.value;
      // A segmented field can expose both the picker and its active option.
      // Keep their visible label first, then distinguish opening vs choosing.
      const name = r.role === 'combobox' ? r.label + '，打开选项' : r.label;
      el.setAttribute('aria-label', value ? name + '，' + value : name);
      if (r.role === 'switch') {
        el.setAttribute('role','switch');
        el.setAttribute('aria-checked',String(r.checked));
      } else if (r.checked !== null) el.setAttribute('aria-pressed',String(r.checked));
      if (typeof r.expanded === 'boolean') el.setAttribute('aria-expanded',String(r.expanded));
      else el.removeAttribute('aria-expanded');
      if (r.role === 'combobox' || r.opens_dialog) el.setAttribute('aria-haspopup','dialog');
      else el.removeAttribute('aria-haspopup');
      el.setAttribute('aria-disabled',String(r.disabled));
      // Keep every button in the accessibility tree. Only the current
      // member of an arrow-navigable group participates in sequential Tab.
      el.tabIndex = r.disabled || r.tab_stop === false ? -1 : 0;
    }
    if (!staticText) {
      el.setAttribute('aria-invalid',String(r.invalid));
      const hint = r.tab_stop === true ? [r.help, '用左右方向键切换，Tab 离开本组。'].filter(Boolean).join(' ') : r.help;
      if (hint) el.setAttribute('aria-description',hint);
      else el.removeAttribute('aria-description');
    }
    if (el !== cursor) container.insertBefore(el, cursor);
    cursor = el.nextElementSibling;
  }
  for (const el of previous.values()) el.remove();
  return nodes;
}

// Decorative only. The existing live region announces the full, unclipped
// message. Its lifetime is independent of scrolling and animation frames.
const bars = new WeakMap();
export function flashBar(terminal, scene, unit) {
  const f = scene.flash;
  let bar = bars.get(terminal);
  if (bar && (!f || bar.serial !== f.serial)) {
    bar.dismiss();
    bar = null;
  }
  if (!f) return;
  if (!bar) {
    const node = document.createElement('div');
    node.className = 'ink cw-flash';
    node.setAttribute('aria-hidden','true');
    terminal.appendChild(node);
    const place = () => {
      const {left, top, w, h, bottom} = bar;
      const active = document.activeElement;
      const rect = terminal.contains(active) && active !== terminal && active.getBoundingClientRect();
      const hits = y => rect && rect.left < left+w && rect.right > left &&
        rect.top < y+h && rect.bottom > y;
      const y = hits(top) ? bottom : top;
      node.hidden = !!hits(y);
      node.style.top = y + 'px';
    };
    let timer;
    const dismiss = () => {
      clearTimeout(timer);
      node.remove();
      bars.delete(terminal);
      terminal.removeEventListener('focusin', place);
      removeEventListener('scroll', place);
    };
    bar = {serial:f.serial,node,place,dismiss};
    bars.set(terminal,bar);
    terminal.addEventListener('focusin',place);
    addEventListener('scroll',place,{passive:true});
    if (f.remaining_ms) timer = setTimeout(dismiss,f.remaining_ms);
  }
  const {cw,rh} = unit;
  const x = terminal.getBoundingClientRect().left + f.x*cw;
  const inset = parseFloat(getComputedStyle(document.body).paddingTop);
  const top = inset + f.y*rh;
  const bottom = inset + (unit.rows-f.y-f.h)*rh;
  Object.assign(bar,{left:x,top,bottom,w:f.w*cw,h:f.h*rh});
  Object.assign(bar.node.style,{left:x+'px',width:bar.w+'px',height:bar.h+'px'});
  bar.place();
  paint(bar.node,{cols:f.w,rows:f.h,ink:f.ink,theme:scene.theme},unit);
}

// Capture only the visible, decorative ink before replacing a page. A host
// calls the returned function after restoring scroll and painting the new ink.
// One local clock, no duplicated controls, focus, live regions or frame RPCs.
export function transitions(terminal, onResize) {
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  // Match the Rust transition samples. The clock itself stays reversible.
  const clamp = t => Math.max(0,Math.min(1,t));
  const accelerate = t => clamp(t) ** 2;
  function settle(t) {
    const x = clamp(t);
    return Math.max(0,1 - (1-x) ** 3 * (1+3*x));
  }
  let running, first = true;
  function cancel() {
    if (!running) return;
    cancelAnimationFrame(running.frame);
    running.input?.abort();
    running.layer.remove();
    running.pixels.width = running.pixels.height = 0;
    running = undefined;
  }
  const disabled = () => document.hidden || reduced.matches || forced.matches ||
    (window.visualViewport && visualViewport.scale !== 1);
  // The page, including focus and hit targets, is live underneath. Copy
  // only the wordmark from the freshly painted tiles, never the whole page.
  function enter(scene, {cw,rh,font,family}) {
    if (disabled() || running) return;
    const {target:p, label, duration_ms:duration} = scene.entrance;
    const bounds = terminal.getBoundingClientRect();
    const x = bounds.left+p.x*cw, y = bounds.top+p.y*rh;
    const width = p.w*cw, height = p.h*rh;
    if (!duration || !width || !height || x<0 || y<0 ||
        x+width>innerWidth || y+height>innerHeight) return;
    const scale = Math.min(devicePixelRatio, 4096/Math.max(width,height),
      Math.sqrt(4194304/(width*height)));
    const pixels = document.createElement('canvas');
    pixels.width = Math.ceil(width*scale);
    pixels.height = Math.ceil(height*scale);
    const ctx = pixels.getContext('2d');
    if (!ctx) return;
    ctx.scale(scale,scale);
    if (label) {
      ctx.fillStyle = rgb(scene.theme.accent);
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.font = 'bold ' + font + 'px ' + family;
      ctx.fillText(label,width/2,height/2,width);
    } else {
      for (const tile of terminal.querySelectorAll('.ink:not(.cw-flash) > canvas')) {
        const r = tile.getBoundingClientRect();
        if (!tile.width || !tile.height || r.right<=x || r.left>=x+width ||
            r.bottom<=y || r.top>=y+height) continue;
        ctx.drawImage(tile,r.left-x,r.top-y,r.width,r.height);
      }
    }
    const layer = document.createElement('div');
    layer.setAttribute('aria-hidden','true');
    layer.className = 'cw-entrance';
    Object.assign(layer.style, {position:'fixed',inset:0,zIndex:4,pointerEvents:'none',
      background:rgb(scene.theme.background)});
    layer.append(pixels);
    terminal.append(layer);
    // Stable scrollbar gutters can offset the fixed layer from the
    // viewport. Anchor against its actual origin, just like the source tile.
    const origin = layer.getBoundingClientRect();
    Object.assign(pixels.style, {position:'absolute',left:(x-origin.left)+'px',top:(y-origin.top)+'px',
      width:width+'px',height:height+'px'});
    const input = new AbortController();
    for (const name of ['keydown','pointerdown','wheel','paste','scroll'])
      addEventListener(name,cancel,{capture:true,passive:true,signal:input.signal});
    running = {layer,pixels,input};
    const start = performance.now();
    function tick() {
      const t = (performance.now()-start)/duration;
      if (t >= 1 || disabled()) { cancel(); return; }
      const light = clamp(4*t);
      const opacity = light*light*(3-2*light);
      const left = 1-settle((12*t-3)/5);
      const dx = ((innerWidth-width)/2-x)*left, dy = ((innerHeight-height)/2-y)*left;
      pixels.style.transform = 'translate('+dx+'px,'+dy+'px)';
      pixels.style.opacity = label ? opacity * (1-accelerate(6*t-3)) : opacity;
      layer.style.opacity = accelerate(3-3*t);
      running.frame = requestAnimationFrame(tick);
    }
    tick();
  }
  function capture(before, scene, unit) {
    const {cw,rh} = unit;
    const initial = first;
    first = false;
    if (disabled()) { cancel(); return; }
    if (initial && !before && scene.entrance) return () => enter(scene,unit);
    if (before?.version === scene.version) return;
    const old = running;
    cancel();
    const cue = scene.transition;
    if (!before || !cue || cue.from_version !== before.version || before.cols !== scene.cols ||
        !cue.duration_ms || before.scope === 'edit' || scene.scope === 'edit') return;
    const page = cue.kind === 'page';
    const bounds = terminal.getBoundingClientRect();
    const width = bounds.width, height = innerHeight;
    if (!width || !height) return;
    // Bound the transient allocation, including on high-DPI and long pages.
    const scale = Math.min(devicePixelRatio, Math.sqrt(4194304 / (width * height)),
      4096 / Math.max(width,height));
    const pixels = document.createElement('canvas');
    pixels.width = Math.ceil(width*scale);
    pixels.height = Math.ceil(height*scale);
    const ctx = pixels.getContext('2d');
    if (!ctx) return;
    ctx.scale(scale,scale);
    const bg = rgb(scene.theme.background);
    ctx.fillStyle = bg;
    ctx.fillRect(0,0,width,height);
    for (const tile of terminal.querySelectorAll('.ink:not(.cw-flash) > canvas')) {
      if (!tile.width || !tile.height) continue;
      const r = tile.getBoundingClientRect();
      if (!r.width || !r.height || r.top >= height || r.bottom <= 0) continue;
      const x = r.left-bounds.left;
      if (tile.closest('#dock')) ctx.fillRect(x,r.top,r.width,r.height);
      ctx.drawImage(tile,x,r.top,r.width,r.height);
    }
    return () => {
      const start = performance.now(), duration = cue.duration_ms;
      let offset = cue.offset_ms;
      const reversing = page
        ? old?.kind === 'page' && old.from === scene.page && old.to === before.page
        : cue.panel && old?.panel && old.kind !== cue.kind && old.to === scene.page &&
          ['x','y','w','h'].every(k => old.panel[k] === cue.panel[k]);
      if (reversing) {
        offset = duration * Math.max(0,1-(start-old.start+old.offset)/old.duration);
      }
      if (cue.panel) {
        // The panel is already at its final, interactive position. Leave a
        // hole in the captured backdrop, including on a scrolled source page.
        const p = cue.panel, top = cue.kind === 'open' ? terminal.getBoundingClientRect().top : bounds.top;
        ctx.clearRect(p.x*cw,top+p.y*rh,p.w*cw,p.h*rh);
        if (cue.kind === 'open') {
          ctx.fillStyle = rgb(scene.theme.line);
          ctx.globalAlpha = 0.16;
          ctx.fillRect(p.x*cw,top+p.y*rh,p.w*cw,p.h*rh);
        }
      }
      const layer = document.createElement('div');
      layer.setAttribute('aria-hidden','true');
      layer.className = 'cw-transition';
      layer.dataset.kind = cue.kind;
      Object.assign(layer.style, {position:'fixed',top:'0',left:bounds.left+'px',
        width:width+'px',height:height+'px',zIndex:2,background:page ? bg : 'transparent'});
      Object.assign(pixels.style, {display:'block',width:'100%',height:'100%',pointerEvents:'none'});
      layer.append(pixels);
      terminal.append(layer);
      running = {layer,pixels,start,duration,offset,from:before.page,to:scene.page,
        kind:cue.kind,panel:cue.panel};
      function tick() {
        const t = (performance.now()-start+offset)/duration;
        if (t >= 1 || disabled()) { cancel(); return; }
        const outgoing = page && t < 0.5;
        // Never activate a destination by clicking through the old page.
        layer.style.pointerEvents = outgoing ? 'auto' : 'none';
        if (page) {
          const shade = .9 * accelerate(2 * Math.min(t,1-t));
          pixels.style.opacity = outgoing ? 1-shade : 0;
          layer.style.opacity = outgoing ? 1 : shade;
        } else {
          layer.style.opacity = cue.kind === 'open' ? accelerate(1-t) : 1-accelerate(t);
        }
        running.frame = requestAnimationFrame(tick);
      }
      tick();
    };
  }
  for (const media of [reduced,forced]) media.addEventListener('change',cancel);
  document.addEventListener('visibilitychange',cancel);
  addEventListener('pagehide',cancel);
  // Mobile browsers can deliver the initial layout and visual viewport
  // notifications after the first paint. Neither one implies a size change.
  const view = window.visualViewport;
  const geometry = () => [innerWidth,innerHeight,devicePixelRatio,
    view?.width,view?.height,view?.scale].join('/');
  let size = geometry();
  function resize() {
    const next = geometry();
    if (next === size) return;
    size = next;
    cancel();
    onResize?.();
  }
  addEventListener('resize',resize);
  view?.addEventListener('resize',resize);
  return {capture,cancel};
}
