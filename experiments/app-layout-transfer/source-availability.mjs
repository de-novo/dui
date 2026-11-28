// Inspect the anonymous initial document independently of hydration.
import {createHash} from 'node:crypto';
import {writeFile} from 'node:fs/promises';
import {parseDocument} from 'htmlparser2';
import {selectOne} from 'css-select';

const routes = {
  shadcn: 'https://shadcn-admin.netlify.app/403',
  obora: 'https://app.obora.me/login',
  demo: 'https://dui.sh/demo/',
};
const rows = [];
for (const [name, url] of Object.entries(routes)) {
  const response = await fetch(url);
  if (!response.ok) throw Error(name+' HTTP '+response.status);
  const html = await response.text();
  const body = selectOne('body', parseDocument(html));
  let elements = 0;
  const fragments = [];
  function visit(node) {
    if (['script','style','template','noscript'].includes(node.name)) return;
    if (node.type === 'text') fragments.push(node.data);
    if (node.type === 'tag') elements++;
    for (const child of node.children ?? []) visit(child);
  }
  visit(body);
  rows.push({name, url:response.url, sha256:createHash('sha256').update(html).digest('hex'),
    elements, textCharacters:fragments.join(' ').trim().replace(/\s+/g, ' ').length});
}
await writeFile(process.argv[2], JSON.stringify(rows, null, 2)+'\n');
