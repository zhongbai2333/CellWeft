import {byId, inComposition} from './fields.js';

const compact = matchMedia('(any-pointer: coarse), (max-width: 800px)');
const keyboardInput = 'input:is([type=text],[type=number],[type=search]):not([readonly],[disabled])';

// Only the optional character surface needs gesture interpretation. Form
// controls, scrolling, selection, OS edge gestures and pinch zoom stay native.
export class TouchPad {
  constructor(cells, press) {
    this.cells = cells;
    const pad = byId('touch-pad');
    this.controls = new Map();
    for (const button of pad.querySelectorAll('[data-key]')) {
      const key = button.dataset.key;
      this.controls.set(key, button);
      button.addEventListener('click', () => {
        if (button.getAttribute('aria-disabled') !== 'true') press(key);
      });
    }

    let start;
    cells.addEventListener('pointerdown', e => {
      this.suppressed = false;
      if (e.pointerType !== 'touch' || !e.isPrimary || !cells.classList.contains('swipe')) {
        start = null;
        return;
      }
      start = {id: e.pointerId, x: e.clientX, y: e.clientY};
    });
    cells.addEventListener('pointermove', e => {
      if (start?.id === e.pointerId &&
          Math.max(Math.abs(e.clientX - start.x), Math.abs(e.clientY - start.y)) >= 12) {
        this.suppressed = true;
      }
    });
    cells.addEventListener('pointercancel', () => {
      if (start) this.suppressed = true;
      start = null;
    });
    cells.addEventListener('pointerup', e => {
      if (!start || start.id !== e.pointerId) return;
      const dx = Math.abs(e.clientX - start.x);
      const dy = start.y - e.clientY;
      start = null;
      if (Math.max(dx, Math.abs(dy)) < 12) return;
      this.suppressed = true;
      if (Math.abs(dy) >= 34 && Math.abs(dy) > dx * 1.3) {
        // One deliberate swipe moves one field, never changes a value.
        press(dy > 0 ? 'ArrowDown' : 'ArrowUp');
      }
    });
  }

  ignoreClick(e) {
    return this.suppressed && e.detail !== 0;
  }

  update(current) {
    const noPageScroll = document.documentElement.scrollHeight <= window.innerHeight + 2;
    this.cells.classList.toggle('swipe', compact.matches && noPageScroll);
    const prev = this.controls.get('ArrowLeft');
    const next = this.controls.get('ArrowRight');
    const enter = this.controls.get('Enter');
    const c = current?.control;
    const step = c?.kind === 'stepper' && !current.read_only;
    prev.hidden = next.hidden = !step;
    enter.hidden = false;
    if (step) {
      enter.setAttribute('aria-label', '编辑' + current.label + ' ' + current.display);
      enter.setAttribute('aria-disabled', 'false');
      enter.textContent = c.value;
      for (const [control, label, op] of [[prev, '减少', 'decrease'], [next, '增加', 'increase']]) {
        control.setAttribute('aria-label', label + current.label);
        control.setAttribute('aria-disabled', String(!current.actions.includes(op)));
      }
    } else {
      const verb = {switch: '切换', choice: '选择', text: '编辑', button: '执行'};
      enter.textContent = current?.read_only ? '只读' : verb[c?.kind] || '确认';
      enter.setAttribute('aria-label', enter.textContent + (current?.label || ''));
      enter.setAttribute('aria-disabled', String(!current || current.read_only));
    }
  }
}

// iOS can shrink and pan the visual viewport while the layout viewport
// stays put. Android can resize both. Avoid moving content during pinch zoom.
export function watchViewport() {
  const viewport = window.visualViewport;
  const root = document.documentElement;
  let frame;
  function update() {
    frame = undefined;
    if (viewport?.scale > 1.05) return;
    const input = document.activeElement;
    const top = viewport?.offsetTop || 0;
    const height = viewport?.height || window.innerHeight;
    const typing = compact.matches && input?.matches(keyboardInput);
    root.style.setProperty('--visible-height', height + 'px');
    root.style.setProperty('--visible-top', top + 'px');
    root.classList.toggle('typing', Boolean(typing));
    if (!typing || input.closest('dialog')) return;
    const rect = input.getBoundingClientRect();
    // Floating browser controls and the suggestion strip may sit inside
    // the reported viewport. Leave room below the caret even after rotation.
    const clearance = Math.min(68, Math.max(12, (height - rect.height - 36) / 2));
    const bottom = top + height - clearance;
    const delta = rect.bottom > bottom ? rect.bottom - bottom : Math.min(rect.top - top - 22, 0);
    if (Math.abs(delta) > 1) window.scrollBy({top: delta, behavior: 'instant'});
  }
  function schedule() {
    if (!frame) frame = requestAnimationFrame(update);
  }
  for (const target of [window, viewport]) target?.addEventListener('resize', schedule);
  viewport?.addEventListener('scroll', schedule);
  document.addEventListener('focusin', schedule);
  document.addEventListener('focusout', schedule);
  document.addEventListener('keydown', event => {
    if (compact.matches && !event.defaultPrevented && !inComposition(event) &&
        event.key === 'Enter' && event.target.matches(keyboardInput) && !event.target.closest('dialog')) {
      event.target.blur();
    }
  });
  for (const input of document.querySelectorAll(keyboardInput)) {
    input.enterKeyHint = input.type === 'search' ? 'search' : 'done';
    input.autocapitalize = 'off';
  }
  schedule();
}
