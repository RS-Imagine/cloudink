import { $ } from './dom.js';

const conflictMessage = '云端网站信息已更新。当前输入已保留，再次保存时可确认替换。';

export function configureSiteSettings({
  api,
  action,
  feedback,
  confirmAction,
  getSession,
  iconPicker,
  illustrationPicker,
  getAvatars,
  loadAuthorAvatars,
  avatarUpload,
  applySiteAppearance,
  startPublish,
}) {
  const form = $('site-form');
  let etag = null,
    baseline = null,
    conflict = false,
    saving = false;

  const values = () => ({ ...Object.fromEntries(new FormData(form)), authorAvatars: getAvatars() });
  const snapshot = (fields = values()) =>
    JSON.stringify([fields, $('home-illustration-mode').value]);
  const dirty = () => baseline !== null && snapshot() !== baseline;
  function markConflict() {
    conflict = true;
    feedback('site-feedback', conflictMessage, 'error');
  }
  function load({ site, etag: version, siteIconDerivativesReady }) {
    etag = version;
    conflict = false;
    feedback('site-feedback', '');
    iconPicker.load(site, { derivativesReady: siteIconDerivativesReady !== false });
    illustrationPicker.load(site);
    loadAuthorAvatars(site);
    form.elements.themePalette.value = site.themePalette || 'ink';
    form.elements.readingFont.value = site.readingFont || 'serif';
    for (const key of new FormData(form).keys()) {
      if (
        !['themePalette', 'readingFont', 'siteIcon', 'siteIconSize', 'homeIllustration'].includes(
          key,
        )
      )
        form.elements[key].value = site[key] ?? '';
    }
    applySiteAppearance(site);
    baseline = snapshot();
  }
  function receive(data) {
    if (baseline === null) return load(data);
    if (saving) return;
    if (
      dirty() ||
      avatarUpload() ||
      $('upload-site-icon').disabled ||
      $('home-illustration-upload').disabled
    ) {
      if (etag !== data.etag) markConflict();
    } else load(data);
  }
  function reset() {
    etag = baseline = null;
    conflict = false;
    form.reset();
    iconPicker.load(null);
    illustrationPicker.load(null);
    feedback('site-feedback', '');
  }
  async function save() {
    const session = getSession();
    let version = etag;
    if (conflict) {
      const latest = await api('/api/settings');
      if (getSession() !== session) return false;
      if (
        !(await confirmAction('云端设置已有更新。确认后，当前输入将替换云端待发布设置。', {
          title: '保存当前网站设置？',
          accept: '替换待发布设置',
          danger: true,
        }))
      ) {
        if (getSession() === session) markConflict();
        return false;
      }
      version = latest.etag;
    }
    await Promise.all([illustrationPicker.ready(), iconPicker.ready(), avatarUpload()]);
    if (getSession() !== session) return false;
    const site = values();
    const submitted = snapshot(site);
    try {
      const result = await api('/api/settings', { method: 'PUT', body: { site, etag: version } });
      if (getSession() !== session) return false;
      etag = result.etag;
      baseline = submitted;
      conflict = false;
      applySiteAppearance(result.site);
      return true;
    } catch (error) {
      if (error.status === 409 && getSession() === session) {
        conflict = true;
        error.message = conflictMessage;
      }
      throw error;
    }
  }
  async function submit(id, label, work, success) {
    if (saving) return;
    saving = true;
    const button = $(id);
    const hadFocus = document.activeElement === button;
    try {
      const result = await action(id, label, work, success);
      if (
        result === false &&
        hadFocus &&
        document.activeElement === document.body &&
        !button.closest('[hidden]')
      )
        button.focus({ preventScroll: true });
    } finally {
      saving = false;
    }
  }
  form.addEventListener('submit', (event) => {
    event.preventDefault();
    void submit('save-site', '正在保存…', save, '网站信息已保存，点击发布后上线。');
  });
  $('publish-settings').addEventListener('click', () => {
    if (!form.reportValidity()) return;
    void submit('publish-settings', '正在提交发布…', async () => {
      if (!(await save())) return false;
      try {
        await startPublish({ settings: true });
      } catch (error) {
        throw new Error('网站信息已保存，发布未完成。' + error.message);
      }
    });
  });
  return {
    load,
    receive,
    reset,
    dirty,
    get etag() {
      return etag;
    },
  };
}
