import init, {cw_frame_at, cw_animate, cw_state, cw_event, cw_step, Effect} from './cellweft.js';
import {metrics, bands, paint, transitions, flashBar, reconcile, resetFonts, rgb} from './grid.js';

const byId = id => document.getElementById(id);
const app = byId('app'), terminal = byId('terminal');
const ink = byId('ink'), moving = byId('moving'), examples = byId('examples');
const dock = byId('dock'), statusInk = dock.querySelector('.ink');
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const coarse = matchMedia('(any-pointer: coarse)');

async function start() {
  await init();
  const initial = JSON.parse(cw_state(0));
  const fade = transitions(terminal);
  app.style.fontSize = (initial.style?.text_scale ?? 100) + '%';
  document.title = initial.title + ' · ' + initial.brand;
  app.hidden = false;
  byId('boot').remove();
  let scene, body, footer, dimensions, nodes, composing = false, tabbing = false;
  let paintedAt = 0;
  let activeTicket, timer, blink, flash, lastNotice, contact;
  // Scroll positions belong to this host only, never to a persisted document.
  const offsets = new Map();
  const pending = () => scene.scope === 'edit';
  const modal = () => scene.scope !== 'main';
  const focus = (id, reveal=true) => {
    const node = nodes.get(id);
    if (!node) return;
    node.focus({preventScroll:true});
    if (reveal) node.scrollIntoView({block:'nearest'});
  };

  function send(id, extra = {}) {
    if (composing) return;
    const event = {version:scene.version, id, ...extra};
    if (pending() && ['commit','key:enter','key:save'].includes(id)) event.text = nodes.get('edit').value;
    const effect = cw_event(JSON.stringify(event));
    render(id, effect);
  }

  // Only standalone pages that opt in own browser navigation. Store no
  // routes, text, field values or commands in a history entry. Restore by
  // traversing the live session; Forward never replays a button callback.
  let syncHistory = () => {};
  if (document.body.dataset.navigation === 'history' && window.top === window) {
    const owner = performance.timeOrigin;
    const state = index => ({cellweft: owner, index});
    let active = false, index = 0, applying = false, moving = false;
    const reconcileDepth = () => {
      if (applying || moving) return;
      const depth = scene.page_depth;
      if (!active && !depth) return;
      try {
        if (!active) {
          const old = history.state;
          if (old !== null && typeof old.cellweft !== 'number') return;
          history.replaceState(state(0), '');
          history.scrollRestoration = 'manual';
          active = true;
        }
        if (history.state?.cellweft !== owner) return;
        if (depth < index) {
          moving = true;
          history.go(depth-index);
        } else {
          while (index < depth) {
            history.pushState(state(index+1), '');
            ++index;
          }
        }
      } catch {
        // Sandboxed, restricted or externally routed documents still have
        // the visible controls. Do not take ownership of a host router.
        active = moving = false;
        syncHistory = () => {};
      }
    };
    syncHistory = reconcileDepth;
    addEventListener('popstate', e => {
      if (!active || e.state?.cellweft !== owner || !Number.isSafeInteger(e.state.index)) return;
      const previous = index;
      index = e.state.index;
      if (moving) {
        moving = false;
        syncHistory();
        return;
      }
      cancelContact();
      applying = true;
      try {
        // Browser Back must first dismiss a dialog or a nested disclosure.
        // The page remains current in that case. Put its position back
        // without creating another route or submitting an editor.
        if (index < previous) {
          composing = false;
          while (scene.page_depth > index && (scene.can_back || modal())) {
            const depth = scene.page_depth;
            send('key:back');
            if (scene.page_depth >= depth) break;
          }
        } else {
          while (scene.page_depth < index && scene.can_forward && !modal()) {
            const depth = scene.page_depth;
            send('key:forward');
            if (scene.page_depth <= depth) break;
          }
        }
      } finally {
        applying = false;
        if (index < scene.page_depth) {
          moving = true;
          history.go(scene.page_depth-index);
        } else syncHistory();
      }
    });
  }

  function statusVisible() {
    const r = nodes.get('status')?.getBoundingClientRect();
    const top = window.visualViewport?.offsetTop ?? 0;
    return r && r.top >= top && r.bottom <= top + (window.visualViewport?.height || innerHeight);
  }

  function notify(before, op) {
    if (scene.notice.serial === lastNotice) {
      // A job may have finished in a panel without a footer. Once the status
      // is back on screen, hide the floating copy without another announcement.
      if (before?.scope !== scene.scope || op === 'resize') {
        const live = byId(scene.notice.error ? 'error' : 'notice');
        if (!live.classList.contains('quiet') && (before?.scope !== scene.scope || statusVisible())) {
          clearTimeout(flash);
          live.classList.add('quiet');
        }
      }
      // The focused +/- button retains its action name. Report a changed
      // value once, without moving focus or announcing drag/animation frames.
      if (!before || scene.notice.error || !/^(inc|dec):/.test(op)) return;
      const field = 'field:' + op.slice(4);
      const prev = before.nodes.find(n => n.id === field);
      const next = scene.nodes.find(n => n.id === field);
      if (prev && next && prev.value !== next.value) {
        const live = byId('notice');
        live.classList.add('quiet');
        live.textContent = next.label + '，' + next.value;
        clearTimeout(flash);
        flash = setTimeout(() => { live.textContent = ''; }, 2600);
      }
      return;
    }
    lastNotice = scene.notice.serial;
    const live = byId(scene.notice.error ? 'error' : 'notice');
    byId(scene.notice.error ? 'notice' : 'error').textContent = '';
    live.textContent = scene.notice.text;
    const quiet = !!scene.flash || scene.scope === 'splash' || !!statusVisible() || pending() || (before?.scope === 'edit' && !scene.notice.error && (op === 'cancel' || op === 'key:back')) || (scene.task && !!nodes.get('progress') &&
      !scene.notice.error && scene.notice.text.startsWith('已开始')) || scene.notice.text === '就绪'
      || (before && before.page !== scene.page && !scene.notice.error)
      || (scene.task && !scene.notice.error && scene.notice.text.startsWith('进度 '));
    live.classList.toggle('quiet', quiet);
    clearTimeout(flash);
    if (!quiet) flash = setTimeout(() => live.classList.add('quiet'), 2600);
  }

  function schedule() {
    if (activeTicket !== scene.task?.ticket) {
      activeTicket = scene.task?.ticket;
      clearTimeout(timer);
      const ticket = activeTicket;
      if (ticket !== undefined) {
        const step = () => {
          if (ticket !== activeTicket) return;
          cw_step(ticket);
          render('tick');
          if (activeTicket === ticket) timer = setTimeout(step,95);
        };
        timer = setTimeout(step,95);
      }
    }
    schedulePaint();
  }

  // Each animation owns a transparent local tile group. An update never
  // touches the static grid, semantic nodes, IME draft, focus or live regions.
  function layerPaint(layer) {
    let plane = moving.children[layer.id];
    if (!plane) {
      plane = moving.appendChild(document.createElement('div'));
      plane.className = 'ink';
    }
    const {cw,rh} = dimensions;
    Object.assign(plane.style, {
      left: layer.x*cw+'px', top: layer.y*rh+'px',
      width: layer.w*cw+'px', height: layer.h*rh+'px'
    });
    const runs = layer.ink.map(r => ({...r,x:r.x-layer.x,y:r.y-layer.y}));
    paint(plane,{cols:layer.w,rows:layer.h,ink:runs,theme:scene.theme},dimensions);
  }

  function paintAllLayers() {
    const layers = scene.layers || [];
    while (moving.children.length > layers.length) moving.lastChild.remove();
    for (const layer of layers) layerPaint(layer);
  }

  function paintScene() {
    paint(ink,body,dimensions);
    paintAllLayers();
    paint(statusInk,footer,dimensions);
  }

  function schedulePaint() {
    clearTimeout(blink);
    if (document.hidden || reduced.matches || scene.next_ms == null) return;
    const version = scene.version;
    const delay = scene.next_ms - (performance.now() - paintedAt);
    blink = setTimeout(() => {
      if (queued || document.hidden || reduced.matches || scene.version !== version) return;
      paintedAt = performance.now();
      const patch = JSON.parse(cw_animate(version,paintedAt));
      if (!patch || patch.version !== version) { render('resync'); return; }
      for (const layer of patch.layers) {
        scene.layers[layer.id] = layer;
        layerPaint(layer);
      }
      scene.next_ms = patch.next_ms;
      schedulePaint();
    }, Math.max(1, Math.min(delay, 2147483647)));
  }

  function render(op, effect) {
    const before = scene;
    const previousFocus = terminal.contains(document.activeElement) && document.activeElement.dataset.op;
    const previousY = scrollY;
    const previousHeight = dimensions?.rh || 1;
    dimensions = metrics(app);
    const {cw, rh, cols, rows, minW, minH} = dimensions;
    paintedAt = performance.now();
    scene = JSON.parse(cw_frame_at(cols,rows,minW,minH,paintedAt,reduced.matches,
      before?.scope === 'main' ? Math.round(previousY / previousHeight) : undefined));
    const play = fade.capture(before, scene, dimensions);
    if (contact && contact.version !== scene.version) cancelContact();
    [body,footer] = bands(scene);
    const [hover, pressed] = scene.feedback;
    terminal.style.setProperty('--hover',rgb(hover));
    terminal.style.setProperty('--pressed',rgb(pressed));
    for (const [token,role] of Object.entries({bg:'background',ink:'foreground',accent:'accent',
      surface:'surface',muted:'muted',error:'error'})) {
      document.documentElement.style.setProperty('--'+token, rgb(scene.theme[role]));
    }
    terminal.dataset.scope = scene.scope;
    terminal.dataset.page = scene.page;
    if (scene.scope === 'main') document.title = scene.title + ' · ' + initial.brand;
    terminal.dataset.cols = scene.cols;
    terminal.dataset.touch = minW > 1 || minH > 1;
    terminal.style.width = examples.style.width = (scene.cols*cw) + 'px';
    terminal.style.height = (scene.rows*rh) + 'px';
    byId('body-grid').style.height = (body.rows*rh) + 'px';
    dock.hidden = !footer.rows;
    dock.style.height = (footer.rows*rh) + 'px';
    document.documentElement.style.setProperty('--footer',dock.style.height);
    if (modal()) {
      terminal.setAttribute('role','dialog');
      terminal.setAttribute('aria-modal','true');
    } else {
      terminal.removeAttribute('role');
      terminal.removeAttribute('aria-modal');
    }
    terminal.setAttribute('aria-label',scene.title);
    examples.hidden = modal();
    nodes = new Map([...reconcile(byId('controls'),body,dimensions),
      ...reconcile(dock.querySelector('.controls'),footer,dimensions)]);
    const changedPage = before && scene.page !== before.page;
    const entered = before ? (changedPage || scene.scope !== before.scope) : modal();
    if (entered) {
      composing = false;
      if (before?.scope === 'main') offsets.set(before.page, previousY / previousHeight);
      scrollTo(0,modal() ? 0 : (offsets.get(scene.page) || 0) * rh);
      if (pending()) {
        focus('edit');
        nodes.get('edit').select();
      } else if (scene.scope === 'palette') focus('search');
      else if (modal() && scene.focus === 'back') focus('back',false);
      else if (scene.focus) focus(scene.focus);
      else focus('back',false);
    } else if (before) {
      if (effect === Effect.Rejected && pending()) focus('edit');
      else if (op === 'key:back' || (op === 'back' && !modal())
        || (previousFocus && !nodes.has(previousFocus) && !modal()) || op.startsWith('nav:') || ['key:up','key:down','key:left','key:right','key:undo','key:redo','undo','redo'].includes(op)
        || (!scene.flash && scene.status_error && (['save','key:save'].includes(op)
            || (before.notice.serial !== scene.notice.serial && nodes.get(scene.focus)?.getAttribute('aria-invalid') === 'true')))) {
        if (scene.scope === 'palette') nodes.get(scene.focus)?.scrollIntoView({block:'nearest'});
        else focus(scene.focus);
      } else if (op === 'resize' && previousFocus) {
        // A range may have collapsed to a numeric editor, or a segmented
        // choice to a single action. Keep keyboard users at the same field.
        if (terminal.contains(document.activeElement)) {
          document.activeElement.scrollIntoView({block:'nearest'});
        } else {
          focus(nodes.has(previousFocus) ? previousFocus : scene.focus);
        }
      }
      if (before.task && !scene.task && !modal() && document.activeElement === document.body) focus(scene.focus);
    }
    paintScene();
    play?.();
    flashBar(terminal,scene,dimensions);
    notify(before, op);
    syncHistory();
    schedule();
  }

  terminal.addEventListener('compositionstart', () => { composing = true; });
  terminal.addEventListener('compositionend', e => {
    composing = false;
    if (e.target.dataset.op === 'search') send('search',{text:e.target.value});
  });
  terminal.addEventListener('input', e => {
    if (e.target.type === 'range') {
      const el = e.target;
      if (staleRange(el)) return;
      el.setAttribute('aria-valuetext',el.value);
      el.style.background = 'linear-gradient(to right, color-mix(in srgb,var(--ink) 30%,transparent) ' +
        (100*(el.valueAsNumber-Number(el.min))/(Number(el.max)-Number(el.min))) + '%, transparent 0)';
    } else if (e.target.dataset.op === 'search' && !composing && !e.isComposing) {
      send('search',{text:e.target.value});
    }
  });
  terminal.addEventListener('change', e => {
    if (e.target.type === 'range') {
      e.target.style.removeProperty('background');
      if (staleRange(e.target)) return;
      send(e.target.dataset.op,{number:e.target.valueAsNumber});
    }
  });

  // Browser scrolling and pinch-zoom stay native. A scroll, cancellation or
  // reflow between pointerdown and click must not commit the original target.
  function staleRange(el) {
    if (contact?.target !== el || (!contact.cancelled && contact.version === scene.version)) return false;
    const region = scene.nodes.find(n => n.id === el.dataset.op);
    el.style.removeProperty('background');
    if (region?.range) {
      el.value = region.range[1];
      el.setAttribute('aria-valuetext',region.value);
    }
    return true;
  }
  function cancelContact() {
    if (!contact) return;
    contact.cancelled = true;
    delete contact.target.dataset.down;
    if (contact.target.type === 'range') staleRange(contact.target);
  }
  terminal.addEventListener('pointerdown', e => {
    tabbing = false;
    if (contact) cancelContact();
    if (!e.isPrimary || e.button !== 0) return;
    contact = {id:e.pointerId, x:e.clientX, y:e.clientY, target:e.target,
      version:scene.version, cancelled:false};
    if (e.target.matches('button:not([aria-disabled=true]),[type=range]')) {
      e.target.dataset.down = '';
    }
  });
  addEventListener('pointermove', e => {
    if (contact?.id !== e.pointerId || contact.cancelled) return;
    const dx = Math.abs(e.clientX-contact.x), dy = Math.abs(e.clientY-contact.y);
    if (contact.target.type === 'range' ? dy > 10 && dy > dx : Math.hypot(dx,dy) > 10) cancelContact();
  });
  addEventListener('pointercancel', cancelContact);
  addEventListener('blur', cancelContact);
  addEventListener('pointerup', e => {
    if (contact?.id !== e.pointerId) return;
    const el = contact.target;
    delete el.dataset.down;
    const box = el.getBoundingClientRect();
    if (e.clientX < box.left || e.clientX >= box.right ||
        e.clientY < box.top || e.clientY >= box.bottom) cancelContact();
  },true);
  terminal.addEventListener('click', e => {
    const el = e.target;
    const g = contact;
    if (g) delete g.target.dataset.down;
    contact = undefined;
    if (e.detail && g && (g.cancelled || g.target !== el || g.version !== scene.version)) return;
    if (!el.dataset.op || ['input','textarea'].includes(el.localName) || el.getAttribute('aria-disabled') === 'true') return;
    send(el.dataset.op);
  });
  terminal.addEventListener('focusin', e => {
    const id = e.target.dataset.op;
    if (tabbing && !modal() && /^(field|dec|inc|range|option|widget):/.test(id) && e.target.getAttribute('aria-disabled') !== 'true') {
      tabbing = false;
      send('key:focus',{text:id});
    }
  });

  document.addEventListener('keydown', e => {
    if (composing || e.isComposing || e.keyCode === 229 || e.defaultPrevented || e.altKey) return;
    if (contact) {cancelContact(); contact = undefined;}
    const cmd = e.ctrlKey || e.metaKey;
    const entry = e.target.matches('input:not([type=range]),textarea');
    const key = e.key;
    // Never let a held cancellation key spill into the newly promoted job.
    if (e.repeat && (key === 'Escape' || (!entry && ['Enter',' ','x'].includes(key)))) {
      e.preventDefault(); return;
    }
    tabbing = key === 'Tab';
    if (tabbing && modal()) {
      const list = [...terminal.querySelectorAll('input, textarea, button')].filter(el => el.tabIndex >= 0);
      const end = e.shiftKey ? 0 : list.length-1;
      if (e.target === list[end]) {
        e.preventDefault();
        list[e.shiftKey ? list.length-1 : 0].focus();
      }
      return;
    }
    if (key === 'Escape' && (modal() || scene.can_back)) { e.preventDefault(); send('key:back'); return; }
    if (entry && key === 'Enter' && (cmd || e.target.localName !== 'textarea')) { e.preventDefault(); send('key:enter'); return; }
    if (cmd && key.toLowerCase() === 's' && (!modal() || pending())) {
      e.preventDefault(); send('key:save'); return;
    }
    if (entry && !(scene.scope === 'palette' && ['ArrowUp','ArrowDown'].includes(key))) return;
    if (e.target.type === 'range' && key.startsWith('Arrow')) return;
    if (e.target.closest('button,a') && ['Enter',' '].includes(key)) return;
    let action;
    if (modal()) {
      if (!['palette','choose','tasks','task','quit','discard','popup','splash'].includes(scene.scope)) return;
      action = {ArrowUp:'up',ArrowDown:'down',Enter:'enter'}[key];
    } else if (cmd) {
      action = {k:'find',z:e.shiftKey ? 'redo' : 'undo',y:'redo'}[key.toLowerCase()];
    } else {
      action = {ArrowDown:'down',ArrowUp:'up',ArrowLeft:'left',ArrowRight:'right',
        Enter:'enter',' ':'enter','-':'left','+':'right','/':'find','?':'help',F1:'help',F2:'theme',
        x:scene.task ? 'stop' : null,j:scene.can_manage_tasks ? 'tasks' : null,v:'preview'}[key];
    }
    if (typeof action === 'string') {
      e.preventDefault();
      // Programmatic focus (including assistive technology) need not be
      // preceded by Tab. Sync before a relative command, never on pointerdown
      // where reflow would invalidate the in-flight tap.
      const id = e.target.dataset.op;
      if (!modal() && id !== scene.focus && /^(field|dec|inc|range|option|widget):/.test(id)
          && ['up','down','left','right'].includes(action)
          && e.target.getAttribute('aria-disabled') !== 'true') {
        send('key:focus',{text:id});
      }
      send('key:'+action);
    }
  });
  addEventListener('beforeunload', e => {
    if (scene.dirty || pending() || scene.task) {e.preventDefault(); e.returnValue = '';}
  });
  let queued = false;
  const resize = () => {
    fade.cancel();
    cancelContact();
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {queued=false; render('resize');});
  };
  // System text size can change without a window resize or a visible nav.
  const observer = new ResizeObserver(() => {
    const next = metrics(app);
    if (Object.keys(next).some(k => dimensions[k] !== next[k])) resize();
  });
  observer.observe(app);
  observer.observe(byId('font-unit'));
  // A late fallback font changes the ink without reflowing the grid.
  // Preserve any active press, selection or IME composition.
  document.fonts?.addEventListener('loadingdone', () => {
    resetFonts();
    dimensions.family = getComputedStyle(app).fontFamily;
    paintScene();
  });
  addEventListener('resize',resize);
  visualViewport?.addEventListener('resize',resize);
  coarse.addEventListener('change',resize);
  matchMedia('(forced-colors: active)').addEventListener('change',resize);
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change',resize);
  reduced.addEventListener('change',resize);
  document.addEventListener('visibilitychange',() => {
    if (document.hidden) {cancelContact(); clearTimeout(blink);}
    else resize();
  });
  addEventListener('scroll',() => {
    cancelContact();
    if (!queued && (ink.children.length > 1 || scene.layers?.length)) requestAnimationFrame(() => {
      if (ink.children.length > 1) paint(ink,body,dimensions);
      paintAllLayers();
    });
  },{passive:true});
  render('start');
  document.body.dataset.ready = initial.id;
}

start().catch(error => {
  const boot = byId('boot') || document.body.appendChild(document.createElement('p'));
  boot.setAttribute('role','alert');
  boot.textContent = '字符界面载入失败。请使用本地 HTTP 服务打开。' + String(error);
});
