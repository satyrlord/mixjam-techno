// Supply the heading text and real HTML tokens for the Markdown link check.
import { readFileSync } from 'node:fs';
import MarkdownIt from 'markdown-it';

const markdown = new MarkdownIt({ html: true });

function documentAnchors(text) {
  const headings = [];
  const html = [];
  const tokens = markdown.parse(text, {});
  for (const [index, token] of tokens.entries()) {
    if (token.type === 'heading_open') {
      const heading = tokens[index + 1].children
        .filter(({ type }) => type === 'text' || type === 'code_inline')
        .map(({ content }) => content).join('');
      headings.push(heading);
    }
    if (token.type === 'html_block') {
      html.push(token.content);
    }
    for (const child of token.children ?? []) {
      if (child.type === 'html_inline') {
        html.push(child.content);
      }
    }
  }
  return { headings, html };
}

const documents = JSON.parse(readFileSync(0, 'utf8'));
const results = Object.fromEntries(Object.entries(documents)
  .map(([name, text]) => [name, documentAnchors(text)]));
process.stdout.write(JSON.stringify(results));
