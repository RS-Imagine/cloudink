import { $, formatBytes as size } from './dom.js';
import { formatMiddleEllipsis, formatImageReferenceLabel } from './admin-text-utils.js';
const kinds = {
  published: '已发布',
  draft: '草稿',
  settings: '网站设置',
  pending: '正在发布',
  backup: '备份任务',
};
export function configureImages({
  imageUploadForm,
  confirmAction,
  api,
  flush,
  notice,
  action,
  open,
  insert,
  canInsert,
  siteUrl,
  beginNavigation,
  rebuild,
}) {
  const previewDialog = $('image-preview-dialog');
  let images = [],
    cursor = null,
    requestVersion = 0,
    loading = false,
    referenceError = '',
    loadError = '',
    loadedAt = 0,
    completeCatalog = false,
    visibleLimit = 24;
  for (const [id, operation] of [
    ['image-library-optimize', 'optimize'],
    ['image-library-republish', 'republish'],
  ])
    $(id).addEventListener('click', () =>
      action(id, '正在处理…', async () => {
        const { maintainImages } = await import('/image-maintenance.js');
        await maintainImages(operation, {
          api,
          flush,
          notice,
          load,
          rebuild,
          imageUploadForm: (file) => imageUploadForm(file, { compact: false }),
          confirmAction,
        });
      }),
    );
  window.addEventListener('cloudink-content-changed', () => {
    loadedAt = 0;
  });
  function status(message) {
    $('image-library-status').textContent = message;
  }
  function render() {
    const grid = $('image-library-grid');
    grid.replaceChildren();
    grid.setAttribute('aria-busy', String(loading));
    const searchInput = $('image-library-search');
    const clearSearch = $('image-library-search-clear');
    if (clearSearch) clearSearch.hidden = !searchInput.value;
    const query = searchInput.value.trim().toLowerCase();
    const unused = $('image-library-unused').checked;
    const visible = images.filter(
      (image) =>
        `${image.name} ${image.key}`.toLowerCase().includes(query) &&
        (!unused || (image.referencesChecked && !image.references.length)),
    );
    if (loading && !images.length) {
      for (let index = 0; index < 6; index++) {
        const card = document.createElement('div');
        card.className = 'image-card image-skeleton';
        card.setAttribute('aria-hidden', 'true');
        card.inert = true;
        const thumbnail = document.createElement('div');
        thumbnail.className = 'image-thumbnail';
        const body = document.createElement('div');
        body.className = 'image-card-body';
        for (let line = 0; line < 3; line++) body.append(document.createElement('span'));
        card.append(thumbnail, body);
        grid.append(card);
      }
    }
    $('image-library-summary').textContent =
      `${images.length} 张已加载 · ${size(images.reduce((total, image) => total + (image.totalSize || image.size), 0))}`;
    for (const image of visible.slice(0, visibleLimit)) {
      const card = document.createElement('article');
      card.className = 'image-card';
      const helpId = 'image-help-' + grid.childElementCount;
      card.dataset.key = image.key;
      const preview = document.createElement('button');
      preview.className = 'image-thumbnail';
      preview.setAttribute('aria-label', `预览 ${image.name}`);
      const thumbnail = document.createElement('img');
      thumbnail.src = `/images/${encodeURI(image.thumbnailKey || image.key)}?version=${encodeURIComponent(image.etag)}`;
      thumbnail.alt = image.name;
      thumbnail.loading = 'lazy';
      thumbnail.decoding = 'async';
      if (image.width > 0 && image.height > 0) {
        thumbnail.width = image.width;
        thumbnail.height = image.height;
      }
      thumbnail.addEventListener('load', () => thumbnail.classList.add('is-ready'), { once: true });
      thumbnail.addEventListener('error', () => preview.classList.add('image-unavailable'), {
        once: true,
      });
      if (thumbnail.complete && thumbnail.naturalWidth) thumbnail.classList.add('is-ready');
      preview.append(thumbnail);
      preview.addEventListener('click', () => {
        preview.focus({ preventScroll: true });
        $('image-preview-title').textContent = image.name;
        $('image-preview-full').src = '/images/' + encodeURI(image.key);
        window.CloudInkMotion.openDialog(previewDialog);
      });
      const body = document.createElement('div');
      body.className = 'image-card-body';
      const name = document.createElement('h3');
      name.textContent = formatMiddleEllipsis(image.name, { maxLength: 28, tailLength: 16 });
      name.title = image.name + '\n' + image.key;
      const metaRow = document.createElement('div');
      metaRow.className = 'image-meta-row';
      const meta = document.createElement('p');
      meta.className = 'muted';
      meta.textContent = `${image.srcset ? '网页 ' + size(image.displaySize) + ' / 原图 ' : ''}${size(image.size)} · ${new Date(image.uploaded).toLocaleDateString()}`;
      const badge = document.createElement('span');
      badge.className =
        'badge' + (image.referencesChecked && !image.references.length ? ' draft' : '');
      badge.textContent = !image.referencesChecked
        ? '引用检查未完成'
        : image.references.length
          ? '正在使用'
          : '未发现引用';
      metaRow.append(meta, badge);
      body.append(name, metaRow);
      if (image.optimization === 'skipped') {
        const skipped = document.createElement('p');
        skipped.className = 'muted';
        skipped.textContent = '已检查：无需转换或当前浏览器无法优化。';
        body.append(skipped);
      }
      if (image.references.length) {
        const details = document.createElement('details');
        const summary = document.createElement('summary');
        summary.className = 'plain-button';
        summary.textContent = `查看 ${image.references.length} 处引用`;
        const list = document.createElement('ul');
        for (const ref of image.references) {
          const item = document.createElement('li');
          item.textContent = formatImageReferenceLabel(ref, kinds);
          list.append(item);
        }
        details.append(summary, list);
        body.append(details);
      }
      const actions = document.createElement('div');
      actions.className = 'image-actions';
      function button(text, work, { confirmFirst = false } = {}) {
        const element = document.createElement('button');
        element.textContent = text;
        element.addEventListener('click', async () => {
          if (element.disabled || element.getAttribute('aria-busy') === 'true') return;
          element.disabled = !confirmFirst;
          element.setAttribute('aria-busy', 'true');
          try {
            await work();
          } catch (error) {
            status(error.message);
            $('image-library-status').dataset.tone = 'error';
            notice(error.message, 'error');
          } finally {
            element.disabled = false;
            element.removeAttribute('aria-busy');
          }
        });
        actions.append(element);
        return element;
      }
      button('复制链接', async () => {
        await navigator.clipboard.writeText(new URL(image.url, siteUrl()).href);
        notice('图片链接已复制。', 'success');
      });
      const use = button('插入当前文章', () => insert(image));
      use.disabled = !canInsert();
      if (use.disabled) use.title = '先打开或新建一篇文章，再从编辑器进入图片库。';
      const remove = button(
        '删除',
        async () => {
          if (
            !(await confirmAction(`“${image.name}”将从存储桶永久移除，无法撤销。`, {
              title: '删除这张图片？',
              accept: '永久删除',
              danger: true,
            }))
          )
            return;
          remove.disabled = true;
          await flush();
          try {
            await api('/api/images', {
              method: 'DELETE',
              body: { key: image.key, etag: image.etag },
            });
          } catch (error) {
            await load().catch(() => {});
            throw error;
          }
          images = images.filter((item) => item.key !== image.key);
          render();
          $('image-library-refresh').focus({ preventScroll: true });
          notice('图片已从存储桶删除。', 'success');
        },
        { confirmFirst: true },
      );
      remove.classList.add('danger');
      remove.disabled =
        loading || !!loadError || !image.referencesChecked || image.references.length > 0;
      remove.title = !image.referencesChecked
        ? '引用检查未完成，暂时不能删除。'
        : image.references.length
          ? '先处理文章或网站设置中的引用。'
          : '永久删除这张图片';
      const help = document.createElement('p');
      help.id = helpId;
      help.className = 'image-protection';
      help.textContent =
        loading || loadError
          ? '请等图片库刷新完成，再检查是否可以删除。'
          : !image.referencesChecked
            ? '引用检查完成前，图片会受到保护。'
            : image.references.length
              ? '这张图片正在使用，删除已受保护。'
              : '删除前会再次检查引用，确认后才永久移除。';
      remove.setAttribute('aria-describedby', helpId);
      body.append(help, actions);
      card.append(preview, body);
      grid.append(card);
    }
    const emptyBox = $('image-library-empty');
    emptyBox.hidden = visible.length > 0 || loading;
    $('image-library-retry').hidden = !loadError || loading;
    emptyBox.replaceChildren();
    const emptyText = document.createElement('p');
    emptyText.textContent = loadError
      ? '图片库暂时无法读取，请重新加载。'
      : images.length
        ? '没有符合筛选条件的图片。'
        : '还没有图片。可以在这里上传，也可以在编辑器中粘贴或拖入图片。';
    emptyBox.append(emptyText);
    if (!loadError && images.length && (query || unused)) {
      const clearBtn = document.createElement('button');
      clearBtn.type = 'button';
      clearBtn.className = 'plain-button image-clear-filters';
      clearBtn.textContent = '清除筛选';
      clearBtn.addEventListener('click', () => {
        $('image-library-search').value = '';
        $('image-library-unused').checked = false;
        render();
        $('image-library-search').focus({ preventScroll: true });
      });
      emptyBox.append(clearBtn);
    }
    $('image-library-more').hidden =
      (completeCatalog ? visible.length <= visibleLimit : !cursor) || loading || !!loadError;
    $('image-library-back').hidden = !canInsert();
    $('image-library-warning').hidden = !referenceError;
    $('image-library-warning').textContent = referenceError
      ? `${referenceError} 仍可预览和使用图片，删除暂不可用。`
      : '';
  }
  async function load(reset = true) {
    if (!reset && completeCatalog) {
      visibleLimit += 24;
      render();
      return;
    }
    if (reset) visibleLimit = 24;
    const version = ++requestVersion;
    loading = true;
    loadError = '';
    $('image-library-status').dataset.tone = 'pending';
    status('正在读取图片库和引用信息…');
    if (!images.length) render();
    else {
      // Retain the last successful cards and thumbnails during a refresh.
      $('image-library-grid').setAttribute('aria-busy', 'true');
      $('image-library-grid')
        .querySelectorAll('.danger')
        .forEach((button) => {
          button.disabled = true;
        });
      $('image-library-more').hidden = true;
      $('image-library-retry').hidden = true;
    }
    try {
      const data = await api(
        '/api/images' + (!reset && cursor ? `?cursor=${encodeURIComponent(cursor)}` : '?catalog=1'),
      );
      if (version !== requestVersion) return;
      const page = data.images.map((image) => ({
        ...image,
        referencesChecked: data.referencesChecked,
      }));
      const combined = new Map((reset ? [] : images).map((image) => [image.key, image]));
      for (const image of page) combined.set(image.key, image);
      images = [...combined.values()];
      $('image-library-reindex').hidden = !data.reindexRequired;
      cursor = data.cursor;
      completeCatalog = data.catalog === true;
      loadedAt = Date.now();
      referenceError = data.referenceError || (reset ? '' : referenceError);
      status(
        cursor || (completeCatalog && images.length > visibleLimit)
          ? '还有更多图片，可继续加载。筛选只作用于已加载图片。'
          : '图片库已加载。',
      );
      $('image-library-status').dataset.tone = 'success';
    } catch (error) {
      if (version === requestVersion) {
        loadError = error.message;
        status(error.message);
        $('image-library-status').dataset.tone = 'error';
      }
      throw error;
    } finally {
      if (version === requestVersion) {
        loading = false;
        render();
      }
    }
  }
  async function show(current = beginNavigation()) {
    await flush();
    if (!current()) return;
    open();
    if (loadedAt && Date.now() - loadedAt < 30_000 && !loadError && !loading) render();
    else await load();
  }
  $('image-library-reindex').addEventListener('click', () =>
    action('image-library-reindex', '正在更新…', async () => {
      let next = {},
        updated = 0;
      do {
        const result = await api('/api/images/reindex', { method: 'POST', body: next });
        updated += result.updated;
        next = result.next;
        status('已更新 ' + updated + ' 份原稿的引用索引…');
      } while (next);
      await load();
      notice('引用索引已更新，原稿内容保持不变。', 'success');
    }),
  );
  $('image-library-refresh').addEventListener('click', () =>
    action('image-library-refresh', '正在刷新…', () => load()),
  );
  $('image-library-retry').addEventListener('click', () =>
    action('image-library-retry', '正在重试…', () => load()),
  );
  $('image-library-more').addEventListener('click', () =>
    action('image-library-more', '正在加载…', () => load(false)),
  );
  $('image-library-search').addEventListener('input', render);
  $('image-library-search-clear')?.addEventListener('click', () => {
    $('image-library-search').value = '';
    render();
    $('image-library-search').focus({ preventScroll: true });
  });
  $('image-library-unused').addEventListener('change', render);
  $('image-library-back').addEventListener('click', () => open(true));
  const closePreview = () => window.CloudInkMotion.closeDialog(previewDialog);
  $('image-preview-close').addEventListener('click', closePreview);
  previewDialog.addEventListener('click', (event) => {
    if (event.target === previewDialog) closePreview();
  });
  previewDialog.addEventListener('close', () => {
    if (!previewDialog.open) $('image-preview-full').removeAttribute('src');
  });
  $('image-library-upload').addEventListener('click', () => $('image-library-files').click());
  $('image-library-files').addEventListener('change', async (event) => {
    const files = [...event.target.files];
    if (!files.length) return;
    try {
      await action('image-library-upload', '正在上传…', async () => {
        await flush();
        let done = 0;
        let failure = '';
        let uncertain = false;
        for (const file of files) {
          let submitted = false;
          try {
            const body = await imageUploadForm(file);
            submitted = true;
            await api('/api/upload', { method: 'POST', body });
          } catch (error) {
            uncertain = submitted && !error.status;
            failure = uncertain
              ? `「${file.name}」的上传结果未确认，请在重试前核对图片库。`
              : `「${file.name}」上传失败：${error.message}`;
            break;
          }
          status(`已上传 ${++done} / ${files.length} 张…`);
        }
        let refreshFailed = false;
        if (done || uncertain) {
          try {
            await load();
          } catch {
            refreshFailed = true;
          }
        }
        if (failure || refreshFailed) {
          const skipped = files.length - done - Number(!!failure);
          throw new Error(
            `已确认上传 ${done} / ${files.length} 张。${failure}` +
              (skipped ? `还有 ${skipped} 张未处理。` : '') +
              (refreshFailed ? '图片列表暂时无法更新，请点击刷新。' : ''),
          );
        }
        status(`已上传 ${done} 张图片，可复制链接或插入文章。`);
      });
    } finally {
      event.target.value = '';
    }
  });
  return { show };
}
