// DOM nodes are created once. Selection, native undo and IME pre-edit text
// must survive a progress report, a validation error or a theme change.
export const byId = id => document.getElementById(id);
export const action = (id, type, value) => ({op: 'field', id, action: {type, value}});

export function setText(node, value) {
  if (node.textContent !== value) node.textContent = value;
}

function markDisabled(button, flag) {
  if (button.getAttribute('aria-disabled') !== String(flag)) {
    button.setAttribute('aria-disabled', String(flag));
  }
}

export function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

const composing = new WeakSet();
export const inComposition = event => event.isComposing || event.keyCode === 229 || composing.has(event.target);
export function textInput(input, changed) {
  input.addEventListener('compositionstart', () => composing.add(input));
  input.addEventListener('compositionend', () => {
    composing.delete(input);
    changed(input.value);
  });
  input.addEventListener('input', e => {
    if (!inComposition(e)) changed(input.value);
  });
}

export function detail({control: c, disabled, read_only}) {
  if (disabled) return '已禁用';
  if (read_only) return '只读';
  switch (c.kind) {
    case 'stepper': return c.min + ' – ' + c.max + ' ' + c.unit;
    case 'text': return '上限 ' + c.limit + ' 个字符';
    case 'choice': return '共 ' + c.options.length + ' 个选项';
    case 'switch': return '按空格切换';
    default: return '按回车执行';
  }
}

export class Fields {
  rows = new Map();
  pending = new Map();

  constructor(nodes, send, onDraftChange) {
    this.send = send;
    this.onDraftChange = onDraftChange;
    for (const [i, node] of nodes.entries()) {
      const row = this.create(node, i);
      this.rows.set(node.id, row);
      byId('fields').append(row.container);
    }
    if (!nodes.length) byId('fields').append(element('p', 'empty', '暂无设置'));
  }

  create(node, index) {
    const {control: c, id, label, help, group, read_only, disabled} = node;
    const token = encodeURIComponent(id);
    const container = element('div', 'field');
    container.dataset.field = id;
    const number = element('span', 'index', String(index + 1).padStart(2, '0'));
    number.setAttribute('aria-hidden', 'true');
    const caption = element('div', 'caption');
    const title = element('label', '', label);
    title.htmlFor = 'field-' + token;
    const note = element('span', 'category', group);
    const helpText = element('span', 'help', [help, read_only ? '只读' : '', disabled ? '已禁用' : ''].filter(Boolean).join(' '));
    helpText.id = 'help-' + token;
    const err = element('span', 'validation');
    err.id = 'error-' + token;
    const edited = element('span', 'changed', '已修改');
    edited.id = 'changed-' + token;
    caption.append(title, note, edited, helpText, err);
    const box = element('div', 'control ' + c.kind);
    const row = {container, box, err, edited};
    const dispatch = (type, value) => this.send(action(id, type, value));
    let control;
    if (read_only && c.kind !== 'text' && c.kind !== 'stepper') {
      control = element('input');
      control.type = 'text';
      box.className = 'control text';
    } else if (c.kind === 'choice') {
      control = element('select');
      for (const item of c.options) control.add(new Option(item.label, item.key));
      control.addEventListener('change', () => dispatch('set', control.value));
    } else if (c.kind === 'button') {
      control = element('button', 'run', '执行');
      control.addEventListener('click', () => {
        if (control.getAttribute('aria-disabled') !== 'true') dispatch('activate');
      });
      control.setAttribute('aria-label', label + ' · 执行');
    } else if (c.kind === 'switch') {
      control = element('input');
      control.type = 'checkbox';
      control.setAttribute('role', 'switch');
      row.switchText = element('span', 'switch-state');
      row.switchText.setAttribute('aria-hidden', 'true');
      box.append(row.switchText);
      control.addEventListener('change', () => dispatch('set', control.checked));
    } else {
      control = element('input');
      control.autocomplete = 'off';
      control.type = c.kind === 'stepper' ? 'number' : 'text';
      if (c.kind === 'stepper') {
        control.min = c.min;
        control.max = c.max;
        control.step = 1;
        control.inputMode = c.min >= 0 ? 'numeric' : 'text';
        control.setAttribute('aria-label', label + ' ' + c.unit);
        const step = (name, symbol, type) => {
          const b = element('button', 'step', symbol);
          b.setAttribute('aria-label', name + label);
          b.addEventListener('click', () => {
            if (b.getAttribute('aria-disabled') !== 'true') dispatch(type);
          });
          return b;
        };
        row.prev = step('减少', '−', 'decrease');
        row.next = step('增加', '+', 'increase');
      }
      textInput(control, text => {
        if (read_only || disabled || (text === row.current && !this.pending.has(id))) return;
        if (c.kind === 'stepper' && (!control.validity.valid || !Number.isInteger(control.valueAsNumber))) {
          this.invalid(id, row, '请输入 ' + c.min + ' 到 ' + c.max + ' 的整数');
          return;
        }
        // Keep the user's rejected input intact until it is corrected or reset.
        const correcting = this.pending.get(id);
        this.pending.set(id, '');
        const accepted = dispatch('set', c.kind === 'stepper' ? control.valueAsNumber : text);
        if (accepted) {
          this.pending.delete(id);
          row.restore.hidden = true;
          if (correcting && !this.pending.size && byId('error').textContent.startsWith(correcting)) {
            byId('error').textContent = '';
          }
        } else {
          this.invalid(id, row, byId('error').textContent || '请检查输入内容');
        }
      });
      control.addEventListener('keydown', event => {
        if (!inComposition(event) && event.key === 'Escape' && this.pending.has(id)) {
          event.preventDefault();
          this.reset(id);
        }
      });
    }
    control.id = title.htmlFor;
    control.disabled = disabled;
    control.readOnly = read_only;
    control.setAttribute('aria-describedby', [helpText.id, err.id, edited.id].join(' '));
    row.control = control;
    if (row.prev && !read_only) box.append(row.prev);
    box.append(control);
    if (c.kind === 'stepper') {
      box.append(element('span', 'unit', c.unit));
      if (!read_only) box.append(row.next);
    }
    const restore = element('button', 'restore', '撤回输入');
    restore.hidden = true;
    restore.addEventListener('click', () => this.reset(id));
    row.restore = restore;
    caption.append(restore);
    container.append(number, caption, box);
    container.addEventListener('focusin', () => {
      if (!disabled && !container.classList.contains('current')) dispatch('focus');
    });
    container.addEventListener('click', event => {
      if (disabled || [title, restore, control].includes(event.target)) return;
      if (c.kind === 'switch' && !read_only && window.getSelection()?.isCollapsed) {
        control.focus({preventScroll: true});
        control.click();
      } else if (!box.contains(event.target)) control.focus();
    });
    return row;
  }

  invalid(id, row, message) {
    this.pending.set(id, message);
    setText(row.err, message);
    row.control.setAttribute('aria-invalid', 'true');
    row.restore.hidden = false;
    row.container.classList.add('invalid');
    setText(byId('error'), message);
    this.onDraftChange();
  }

  reset(id) {
    this.pending.delete(id);
    const row = this.rows.get(id);
    row.restore.hidden = true;
    row.control.value = row.current;
    this.send(action(id, 'focus'));
    if (!this.pending.size) byId('error').textContent = '';
    row.control.focus();
  }

  focus(id) {
    const control = this.rows.get(id)?.control;
    if (control && document.activeElement !== control) control.focus();
  }

  update(s) {
    const modified = new Set(s.modified);
    for (const node of s.form.nodes) {
      const {id, control: c} = node;
      const row = this.rows.get(id);
      const {control, container} = row;
      const error = this.pending.get(id) || (Object.hasOwn(s.errors, id) ? s.errors[id] : '');
      container.classList.toggle('current', node.focused);
      container.classList.toggle('invalid', Boolean(error));
      setText(row.err, error);
      if (error && !control.hasAttribute('aria-invalid')) control.setAttribute('aria-invalid', 'true');
      if (!error && control.hasAttribute('aria-invalid')) control.removeAttribute('aria-invalid');
      // Hidden aria-describedby targets may still contribute to the name.
      const changed = modified.has(id);
      if (row.edited.hidden === changed) row.edited.hidden = !changed;
      setText(row.edited, changed ? '已修改' : '');
      const invalid = Boolean(this.pending.get(id));
      if (row.restore.hidden === invalid) row.restore.hidden = !invalid;
      if (node.read_only && c.kind !== 'stepper') {
        if (control.value !== node.display) control.value = node.display;
      } else if (c.kind === 'switch') {
        if (control.checked !== c.value) control.checked = c.value;
        setText(row.switchText, node.display);
      } else if (c.kind === 'button') {
        markDisabled(control, node.disabled || Boolean(s.task));
      } else {
        row.current = String(c.value);
        if (!this.pending.has(id) && !composing.has(control) && control.value !== row.current) {
          control.value = row.current;
        }
      }
      if (row.prev) {
        // Keep buttons focusable at a limit to avoid losing the current tab stop.
        if (row.prev.disabled !== node.disabled) row.prev.disabled = row.next.disabled = node.disabled;
        markDisabled(row.prev, !node.actions.includes('decrease'));
        markDisabled(row.next, !node.actions.includes('increase'));
      }
    }
  }
}
