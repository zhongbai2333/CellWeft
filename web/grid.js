import {byId, inComposition} from './fields.js';
import {cw_key, cw_paint, cw_detach, cw_click} from './cellweft.js';
import {TouchPad} from './touch.js';

const keys = new Set(['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Enter', ' ', '-', '+', '?', '/', 'x', 'v', 'F2']);

// An opt-in view of the *same* session. Tabs, browser shortcuts and composing
// input stay with the browser. Only the grid's own keys enter the Rust adapter.
export class Grid {
  area = byId('grid');
  cells = byId('cells');
  section = byId('terminal');
  generation = 0;
  size = '';
  pending = 0;

  constructor(apply, toggle, refresh) {
    byId('view').onclick = toggle;
    this.touch = new TouchPad(this.cells, key => apply(cw_key(key)));
    this.area.addEventListener('keydown', e => {
      if (inComposition(e) || e.altKey || e.ctrlKey || e.metaKey) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        toggle();
      } else if (keys.has(e.key)) {
        e.preventDefault();
        e.stopPropagation();
        apply(cw_key(e.key));
      }
    });
    this.cells.addEventListener('click', e => {
      if (this.touch.ignoreClick(e)) return;
      const line = this.cells.querySelector('pre');
      if (!line || !this.generation || this.pending) return;
      const r = line.getBoundingClientRect();
      const col = Math.floor((e.clientX - r.left) / (r.width / line.children.length));
      const row = Math.floor((e.clientY - r.top) / r.height);
      if (col < 0 || row < 0 || col >= line.children.length || row >= line.parentNode.children.length) return;
      this.area.focus({preventScroll: true});
      apply(cw_click(this.generation, col, row));
    });
    const resize = () => {
      if (!this.active || this.pending) return;
      this.pending = requestAnimationFrame(() => {
        this.pending = 0;
        if (this.active) {
          this.detach();
          refresh();
        }
      });
    };
    window.addEventListener('resize', resize);
    new ResizeObserver(resize).observe(this.cells);
  }

  get active() { return !this.section.hidden; }

  toggle(on) {
    this.section.hidden = !on;
    byId('main').hidden = on;
    byId('view').textContent = on ? '返回表单' : '字符视图';
    if (on) this.area.focus({preventScroll: true});
    else this.detach();
    window.scrollTo(0, 0);
  }

  detach() {
    cw_detach();
    this.size = '';
    this.generation = 0;
    this.cells.replaceChildren();
  }

  paint(phase, current) {
    if (!this.active || this.pending) return;
    const {width, height} = this.cells.getBoundingClientRect();
    const size = width + '/' + height;
    if (size !== this.size) {
      this.detach();
      this.size = size;
    }
    if (!width || !height) return;
    this.generation = cw_paint(phase, byId('touch-pad').getClientRects().length > 0);
    this.touch.update(current);
    const line = this.cells.querySelector('pre');
    if (line) {
      // Every physical cell has a span. Double-width glyphs consume two spans.
      line.style.width = line.children.length + 'ch';
    }
    const description = current ? [current.label, current.display, current.help].filter(Boolean).join('，') : '';
    const live = byId('grid-describe');
    if (live.textContent !== description) live.textContent = description;
  }
}
