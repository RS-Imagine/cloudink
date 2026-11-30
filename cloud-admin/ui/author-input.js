import { $ } from './dom.js';

export function authorsOf(item) {
  return Array.isArray(item?.authors) ? item.authors : item?.author ? [item.author] : [];
}

export function fillAuthorOptions(select, names) {
  const value = select.value;
  const placeholder = select.options[0];
  const options = Array.from(names, (name) => new Option(name, name));
  select.replaceChildren(placeholder, ...options);
  select.value = names.includes(value) ? value : '';
  select.disabled = options.length === 0;
}

export function authorInput(id, changed = () => {}) {
  const input = $(id);
  const select = $(id + '-select');
  const chips = $(id + '-chips');
  const add = $(id + '-add');
  let names = [];

  function syncChoices() {
    const options = [...select.options].slice(1);
    for (const option of options) option.disabled = names.includes(option.value);
    select.disabled = input.readOnly || !options.some((option) => !option.disabled);
  }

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
    syncChoices();
  }

  function addName(name) {
    if (name && !names.includes(name)) {
      names.push(name);
      render();
      changed();
    }
  }
  function commit() {
    const name = input.value.trim();
    input.value = '';
    addName(name);
  }

  select.addEventListener('change', () => {
    const name = select.value;
    select.value = '';
    addName(name);
  });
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
    setOptions(available) {
      fillAuthorOptions(select, available);
      syncChoices();
    },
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
