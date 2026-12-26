import init, {Effect, cw_state, cw_send, cw_art, cw_step} from './cellweft.js';
import {byId, detail, Fields, inComposition, setText} from './fields.js';
import {Dialogs} from './dialogs.js';
import {Grid} from './grid.js';
import {watchViewport} from './touch.js';

const button = name => document.querySelector('[data-op="' + name + '"]');
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const narrow = matchMedia('(max-width: 800px)');

function paintTheme(theme) {
  const style = document.documentElement.style;
  for (const [name, value] of Object.entries(theme)) {
    if (typeof value === 'number') style.setProperty('--' + name, '#' + value.toString(16).padStart(6, '0'));
  }
  document.documentElement.style.colorScheme = (theme.background & 255) > 158 ? 'light' : 'dark';
  byId('theme').textContent = theme.name + '  ↻';
}

function start() {
  let phase = 0;
  let s = JSON.parse(cw_state(phase));
  let drawing = false;
  let announced = -1;
  let timer, ticket, artTimer;
  let activeTheme;
  const fields = new Fields(s.form.nodes, send, updateDirty, s.layout);
  const dialogs = new Dialogs(send);
  const grid = new Grid(apply, toggle, render);
  document.title = s.title + ' · ' + s.brand;
  byId('brand').textContent = s.brand;
  byId('title').textContent = s.title;
  byId('grid-title').textContent = s.title + ' · 字符视图';
  byId('subtitle').textContent = s.subtitle;
  if (s.panel_title) {
    for (const b of document.querySelectorAll('[data-op="panel"]')) b.hidden = false;
    button('panel').textContent = s.panel_title;
  }
  byId('count').textContent = String(s.form.nodes.length).padStart(2, '0');
  byId('boot').hidden = true;
  for (const id of ['main', 'header', 'footer']) byId(id).hidden = false;

  function invalidDraft() {
    const [invalid] = fields.pending.keys();
    if (invalid === undefined) return false;
    fields.focus(invalid);
    byId('error').textContent = fields.pending.get(invalid) + '。请更正或撤回输入。';
    return true;
  }

  function toggle() {
    if (invalidDraft()) return;
    grid.toggle(!grid.active);
    render();
    const url = new URL(location.href);
    if (grid.active) url.searchParams.set('view', 'grid');
    else url.searchParams.delete('view');
    history.replaceState(history.state, '', url);
    if (!grid.active) fields.focus(s.form.focus);
  }

  function send(intent) {
    if (drawing) return false;
    if (!['focus', 'set'].includes(intent.action?.type) && !s.dialog && invalidDraft()) return false;
    return apply(cw_send(JSON.stringify(intent)), intent);
  }

  function apply(result, intent = {}) {
    const previous = s;
    s = JSON.parse(cw_state(phase));
    const picked = previous.dialog && !s.dialog && intent.op !== 'back';
    render();
    if (result === Effect.Edit) {
      dialogs.edit(s.form.nodes.find(n => n.focused));
      schedule();
    }
    if (!grid.active && !s.dialog && !dialogs.editor.open) {
      const failed = intent.op === 'save' && Object.keys(s.errors).length;
      if ((picked && ['palette', 'choose'].includes(previous.dialog.kind)) || failed || ['undo', 'redo'].includes(intent.op)) fields.focus(s.form.focus);
      if (intent.op === 'cancel_task' || intent.op === 'retry') fields.focus(s.form.focus);
    }
    return result !== Effect.Rejected;
  }

  function schedule() {
    if (ticket !== s.task?.ticket) {
      clearTimeout(timer);
      ticket = s.task?.ticket;
      if (ticket !== undefined) {
        const active = ticket;
        const step = () => {
          if (active !== ticket) return;
          cw_step(active);
          apply(Effect.Updated);
          if (active === ticket) timer = setTimeout(step, 95);
        };
        timer = setTimeout(step, 95);
      }
    }
    const show = Boolean(s.art) && !s.dialog && !dialogs.editor.open && !document.hidden
      && (grid.active || !narrow.matches);
    const animate = show && s.preferences.motion && !reduced.matches;
    if (!animate) {
      clearInterval(artTimer);
      artTimer = undefined;
      phase = 0;
    } else if (!artTimer && cw_art(0) !== cw_art(1)) {
      artTimer = setInterval(() => {
        phase = (phase + 1) >>> 0;
        if (grid.active) paintGrid();
        else setText(byId('art'), cw_art(phase));
      }, 1600);
    }
    byId('illustration').hidden = !s.art;
    if (show && !grid.active) setText(byId('art'), cw_art(phase));
  }

  function paintGrid() {
    try {
      grid.paint(phase, s.form.nodes.find(n => n.focused));
    } catch (error) {
      grid.toggle(false);
      byId('error').textContent = '已返回表单。' + String(error);
      byId('view').focus();
    }
  }

  function updateDirty() {
    const dirty = s.dirty || [...fields.pending.values()].some(Boolean);
    const mark = byId('dirty');
    setText(mark, dirty ? '● 未保存' : '✓ 无未保存修改');
    mark.classList.toggle('unsaved', dirty);
  }

  function feedback() {
    updateDirty();
    if (s.notice.serial !== announced) {
      announced = s.notice.serial;
      const live = byId(s.notice.error ? 'error' : 'notice');
      byId(s.notice.error ? 'notice' : 'error').textContent = '';
      live.textContent = s.notice.text;
    } else if (fields.pending.size === 0 && !s.notice.error) {
      byId('error').textContent = '';
    }
    const owned = [button('cancel_task'), button('retry')].includes(document.activeElement);
    byId('progress').hidden = !s.task;
    button('retry').hidden = !s.can_retry;
    if (s.task) {
      setText(byId('job'), s.task.name + ' ' + s.task.percent + '%');
      byId('meter').value = s.task.percent;
    }
    if (owned && !s.task && !s.dialog) {
      if (s.can_retry) button('retry').focus();
      else if (grid.active) grid.area.focus();
      else fields.focus(s.form.focus);
    }
  }

  function render() {
    if (drawing) return;
    drawing = true;
    try {
      if (activeTheme !== s.preferences.theme) {
        activeTheme = s.preferences.theme;
        paintTheme(s.theme);
      }
      fields.update(s);
      for (const op of ['art', 'motion']) {
        const enabled = s.preferences[op];
        button(op).setAttribute('aria-pressed', String(enabled));
        setText(button(op).querySelector('span'), enabled ? '开启' : '关闭');
      }
      byId('reduced').hidden = !reduced.matches;
      for (const op of ['undo', 'redo']) button(op).setAttribute('aria-disabled', String(!s['can_' + op]));
      const current = s.form.nodes.find(n => n.focused);
      byId('inspector').hidden = !current;
      if (current) {
        setText(byId('category'), current.group || '当前项');
        setText(byId('position'), String(s.form.nodes.indexOf(current) + 1).padStart(2, '0') + ' / ' + byId('count').textContent);
        setText(byId('current'), current.label);
        setText(byId('hint'), current.help);
        setText(byId('detail'), detail(current));
      }
      feedback();
      dialogs.update(s.dialog);
      schedule();
      if (grid.active && !s.dialog) paintGrid();
    } finally {
      drawing = false;
    }
  }

  for (const control of document.querySelectorAll('[data-op]')) {
    control.addEventListener('click', () => {
      if (control.getAttribute('aria-disabled') !== 'true') send({op: control.dataset.op});
    });
  }
  document.addEventListener('keydown', e => {
    if (inComposition(e) || e.defaultPrevented || e.altKey || s.dialog || dialogs.editor.open) return;
    const text = e.target.matches('input:not([type=checkbox],[type=radio],[type=range]),select,textarea,[contenteditable]');
    let op;
    if (e.ctrlKey || e.metaKey) {
      switch (e.key.toLowerCase()) {
        case 's': if (!e.shiftKey) op = 'save'; break;
        case 'z': if (!text) op = e.shiftKey ? 'redo' : 'undo'; break;
        case 'y': if (!text) op = 'redo'; break;
      }
    } else if (!text) {
      if (e.key === '/') op = 'palette';
      if (e.key === '?') op = 'help';
      if (e.key === 'F2') op = 'cycle_theme';
    }
    if (op) {
      e.preventDefault();
      send({op});
    }
  });
  window.addEventListener('beforeunload', e => {
    if (s.dirty || s.task || fields.pending.size || dialogs.editor.open) {
      e.preventDefault();
      e.returnValue = true;
    }
  });
  dialogs.editor.addEventListener('close', render);
  document.addEventListener('visibilitychange', render);
  for (const media of [reduced, narrow]) media.addEventListener('change', render);
  watchViewport();
  render();
  if (new URL(location.href).searchParams.get('view') === 'grid') toggle();
  document.body.dataset.ready = s.id;
}

try {
  await init();
  start();
} catch (error) {
  byId('boot').hidden = false;
  byId('boot').textContent = '界面载入失败。请通过本地 HTTP 服务打开并检查 WebAssembly。' + String(error);
  throw error;
}
