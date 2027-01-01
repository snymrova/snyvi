/* ui/types.js: what a document is, said one way (2.1.0). A mark a row can
 * carry and the word for it, for the desk's rail, Documents and ⌘K, by the
 * type the daemon gives every document (src/store/listing.rs `type_of`):
 * most of a desk is Markdown, and a page, a picture or a film among forty
 * plans looked just like a plan.
 *
 * The mark is the row's own grey, never a colour of its own: on a row the
 * accent already means it waits to be read. Markdown, which is nine in ten,
 * keeps the plain page, so what stands out is what is not that. */
const PAGE = '<path d="M9.5 1.5H4.5a1 1 0 0 0-1 1v11a1 1 0 0 0 1 1h7a1 1 0 0 0 1-1V4.5z"/><path d="M9.5 1.5v3h3"/>';
const BOX = '<rect x="2" y="3" width="12" height="10" rx="1.5"/>';
/** A type's name for one of them, for a filter on all of them, its mark. */
const TYPES = {
  html: ["HTML", "HTML", '<path d="M5 4.5 1.5 8 5 11.5M11 4.5 14.5 8 11 11.5M9 3 7 13"/>'],
  markdown: ["Markdown", "Markdown", PAGE + '<path d="M6 8h4M6 10.5h4"/>'],
  image: ["Picture", "Pictures", BOX + '<circle cx="5.75" cy="6.25" r="1.1"/><path d="M2.5 11.5 6 8l2.5 2.5 2-2 3 3"/>'],
  video: ["Film", "Films", BOX + '<path d="M6.75 5.9v4.2L10 8z"/>'],
  audio: ["Song", "Songs", '<path d="M6 12V3.5l7-1.5v8.5"/><circle cx="4.25" cy="12" r="1.75"/><circle cx="11.25" cy="10.5" r="1.75"/>'],
  pdf: ["PDF", "PDF", PAGE + '<path d="M6 12V7.5h1.5a1.25 1.25 0 0 1 0 2.5H6"/>'],
  diff: ["Diff", "Diffs", PAGE + '<path d="M8 6.5v3M6.5 8h3M6.5 11.5h3"/>'],
  table: ["Table", "Tables", BOX + '<path d="M2 6.5h12M2 9.75h12M6.5 6.5V13"/>'],
  code: ["Code", "Code", BOX + '<path d="m5 6.5 1.75 1.5L5 9.5M8.5 10H11"/>'],
  text: ["Text", "Text", '<path d="M3 4h10M3 7h10M3 10h10M3 13h6"/>'],
  file: ["File", "Files", PAGE],
};
const at = t => TYPES[t] || TYPES.file;
export const one = t => at(t)[0];
export const many = t => at(t)[1];
export const mark = (t, px = 14) => `<svg viewBox="0 0 16 16" width="${px}" height="${px}" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${at(t)[2]}</svg>`;
/** The types there are, the most of them first: what a filter offers. */
export const ranked = types => Object.keys(types || {}).sort((a, b) => types[b] - types[a] || one(a).localeCompare(one(b)));
/** The file's own name, off the path it was sent from. */
export const fileOf = d => (d.source_path || "").split(/[\\/]/).pop();
