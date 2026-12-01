import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [wasm, output] = process.argv.slice(2);
const engine = await import(pathToFileURL(join(wasm, 'blog_wasm.js')).href);
await engine.default({ module_or_path: readFileSync(join(wasm, 'blog_wasm_bg.wasm')) });

const files = JSON.parse(
  engine.render_release(
    JSON.stringify({
      schema_version: 1,
      id: 'seed',
      created_at: '',
      site: {
        title: 'CloudInk',
        subtitle: '记录所见，整理所想',
        author: 'CloudInk',
        description: '使用后台设置你的博客，开始第一篇文章。',
      },
      about_markdown: '+++\ntitle = "About"\n+++\n\nWelcome to my blog.',
      markdown_posts: {},
    }),
  ),
);

// The live release marker comes from the published R2 snapshot.
delete files['_release.json'];
for (const [file, content] of Object.entries(files)) {
  const destination = join(output, file);
  mkdirSync(dirname(destination), { recursive: true });
  writeFileSync(destination, content);
}
