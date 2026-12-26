import {action, byId, element, inComposition, textInput} from './fields.js';

// All decisions (filtering, option order, confirmation) come from the session.
// The native dialog element provides modality, Tab containment and focus return.
export class Dialogs {
  modal = byId('modal');
  editor = byId('editor');
  query = byId('query');
  entries = byId('entries');
  text = byId('edit-text');
  snapshot = null;

  constructor(send) {
    this.send = send;
    this.modal.addEventListener('cancel', event => {
      event.preventDefault();
      this.send({op: 'back'});
    });
    this.modal.addEventListener('keydown', event => {
      if (inComposition(event) || event.ctrlKey || event.metaKey || event.altKey) return;
      if (event.key === 'Escape') {
        // A search field otherwise consumes the first Escape to clear itself.
        event.preventDefault();
        this.send({op: 'back'});
      } else if (['ArrowDown', 'ArrowUp'].includes(event.key) && this.snapshot.items.length) {
        event.preventDefault();
        this.send(action(null, event.key === 'ArrowDown' ? 'next' : 'previous'));
        if (event.target !== this.query) this.entries.children[this.snapshot.index]?.focus();
      } else if (event.target === this.query && event.key === 'Enter') {
        event.preventDefault();
        if (this.snapshot.items.length) this.send(action(null, 'activate'));
      }
    });
    textInput(this.query, query => {
      if (this.snapshot?.kind === 'palette' && this.snapshot.query !== query) this.send({op: 'filter', query});
    });
    this.editor.addEventListener('cancel', event => {
      event.preventDefault();
      this.editor.close();
    });
    this.text.addEventListener('keydown', event => {
      if (!inComposition(event) && event.key === 'Enter') {
        event.preventDefault();
        this.accept();
      }
    });
    byId('edit-ok').onclick = () => this.accept();
    byId('edit-back').onclick = () => this.editor.close();
  }

  edit(node) {
    this.id = node.id;
    this.text.value = node.control.value;
    byId('edit-title').textContent = node.label;
    byId('edit-hint').textContent = node.help;
    byId('edit-error').textContent = '';
    this.editor.showModal();
    this.text.focus();
    this.text.setSelectionRange(this.text.value.length, this.text.value.length);
  }

  accept() {
    if (this.send(action(this.id, 'set', this.text.value))) this.editor.close();
    else {
      byId('edit-error').textContent = byId('error').textContent;
      this.text.focus();
    }
  }

  update(d) {
    const previous = this.snapshot;
    this.snapshot = d;
    if (!d) {
      if (this.modal.open) this.modal.close();
      return;
    }
    const palette = d.kind === 'palette';
    const fresh = previous?.kind !== d.kind;
    const changed = fresh || previous.query !== d.query;
    if (fresh) {
      this.modal.dataset.kind = d.kind;
      byId('dialog-title').textContent = d.title;
      byId('dialog-body').textContent = d.body + (d.kind === 'help'
        ? ' 在表单中用 Tab 切换控件，空格切换开关，Ctrl 或 ⌘ 加 S 保存。用 Tab 离开字符操作区，按 Esc 返回表单。'
        : '');
      this.query.hidden = !palette;
    }
    if (palette && (fresh || this.query.value !== d.query) && !inComposition({target: this.query})) {
      this.query.value = d.query;
    }
    if (changed) {
      this.entries.replaceChildren();
      for (const [index, item] of d.items.entries()) {
        const button = element('button', 'entry');
        button.append(element('span', '', item.label), element('span', 'hint', item.hint));
        button.onclick = () => this.send({op: 'pick', index});
        this.entries.append(button);
      }
    }
    if (changed || previous?.index !== d.index) {
      const current = this.entries.children[d.index];
      for (const b of this.entries.children) {
        if (b === current) b.setAttribute('aria-current', 'true');
        else b.removeAttribute('aria-current');
      }
      byId('results').textContent = palette
        ? (current ? (d.index + 1) + ' / ' + d.items.length + ' · ' + d.items[d.index].label : '没有匹配项')
        : '';
      if (fresh) {
        if (!this.modal.open) this.modal.showModal();
        if (palette) this.query.focus();
        else current?.focus();
      }
      current?.scrollIntoView({block: 'nearest'});
    }
  }
}
