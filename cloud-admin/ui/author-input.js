import { $ } from './dom.js';

export function authorsOf(item) {
  return Array.isArray(item?.authors) ? item.authors : item?.author ? [item.author] : [];
}

export function authorInput(id, changed = () => {}) {
  const input = $(id);
  const chips = $(id + '-chips');
  const add = $(id + '-add');
  const placeholder = input.placeholder;
  let names = [];

  function render() {
    chips.replaceChildren(
      ...names.map((name) => {
        const chip = document.createElement('span');
        chip.className = 'byline-chip';
        const label = document.createElement('span');
        label.textContent = name;
        const remove = document.createElement('button');
        remove.type = 'button';
        remove.textContent = '×';
        remove.setAttribute('aria-label', '移除 ' + name);
        remove.disabled = input.readOnly;
        remove.addEventListener('click', () => {
          names = names.filter((value) => value !== name);
          render();
          input.focus();
          changed();
        });
        chip.append(label, remove);
        return chip;
      }),
    );
    chips.hidden = names.length === 0;
    add.disabled = input.readOnly;
    input.placeholder = names.length ? '选择或输入姓名' : placeholder;
  }

  function commit() {
    const name = input.value.trim();
    input.value = '';
    if (name && !names.includes(name)) {
      names.push(name);
      render();
      changed();
    }
  }

  add.addEventListener('click', () => {
    commit();
    input.focus();
  });
  input.addEventListener('change', commit);
  input.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' || event.isComposing) return;
    event.preventDefault();
    commit();
  });

  return {
    commit,
    get({ includePending = true } = {}) {
      const pending = includePending ? input.value.trim() : '';
      return pending && !names.includes(pending) ? [...names, pending] : [...names];
    },
    load(values) {
      names = [...new Set(values)];
      input.value = '';
      render();
    },
    setReadOnly(locked) {
      input.readOnly = locked;
      render();
    },
  };
}
