# The window's parts, by name

One name per part of the window, so "the by-line in `rail.docs.row` is too
loud" is a place on the screen and a line in the code at once.

**To see them:** the palette (`Ctrl K`), then `> Show section names`. Every
named part is outlined, with its name at its top right, until the same
command hides them again.

**In the code:** a part wears its name as `data-part="…"`. Grep for it; style
by class as before. The names are stable, and a class may change under them.
The rows inside a part are named here but not tagged: a list of forty rows
each wearing a label would be noise.

## The window

| Name | What it is | Where |
|---|---|---|
| `side` | the sidebar, left | `#side` · `ui/index.html` |
| `side.head` | the mark, live dot, update, search, hide | `.side-head` |
| `side.tree` | Inbox, desks, projects, folders; a desk's row shows its folder button and ✕ on hover (1.57) | `#trees` · `renderTree()` in `app.js` · `[data-deskdir]` |
| `side.foot` | theme, accent, font, width, wrap, keys, game | `.side-foot` |
| `main` | the page | `#main` |
| `main.head` | the page's bar: back, title, its tools | `#chrome` |
| `main.page` | what the page shows: a document, Home, a desk's panels | `#doc` |
| `rail` | the right-hand column | `#rail` |
| `rail.list` | the rail's scrolling part: a document's contents, or a desk's lists | `#toc` |
| `rail.foot` | the rail's foot, under a rule: a document's facts and actions, or the focused panel's line | `#meta` · `meta()` in `desk.js` |

## The rail on a desk

`rail.list` holds these, one under the other, 16 px apart (`.dk-rail > * + *`).

| Name | What it is | Where |
|---|---|---|
| `rail.panels` | Panels: a row each, then `+ New panel` / `Start all`; on a desk with tabs, the shown tab's panels and one folded line for each other tab (`.dk-tabline`, 1.57) | `rail()` · `paneRow` · `tabLines()` |
| `rail.points` | Points kept from documents, per panel (only while there are some) | `pointSec()` |
| `rail.docs` | Documents the desk's panels sent, newest first | `rail()` · `docRow()` |
| `rail.docs.row` | one document: icon, `.title` (one line; two on the open one), `.by` (panel · age), `.dk-tools` (copy path, back, ✕) | `.dk-doc` |
| `rail.docs.more` | "N more" past thirty | `.dk-more` |
| `rail.docs.removed` | "N removed · Show", and the list it opens with an Undo each | `.dk-offs-line`, `.dk-offs` |
| `rail.notes` | Notes: the reader's own list for the desk | `noteSec()` |
| `rail.notes.head` | "Notes · N open", and beside it Remove done notes and `+` | `summary` + `.dk-sec-acts` |
| `rail.notes.row` | one line: circle, text, ✕, who ticked it (`.dk-by`), its pictures (`.dk-imgs`) | `noteRow()` · `.dk-note` |
| `rail.notes.field` | the new line's field, at the end of the list, and its waiting pictures (`.dk-pend`) | `.dk-note.new` |
| `rail.notes.picture` | a picture whole, over the page | `openLightbox()` · `.dk-lb` |
| `rail.gallery` | Gallery (1.79): what an agent made for the desk with an image or video model, newest tiles first, only once there is one; a tile or the head's button opens the viewer | `gallerySec()` · `.gal` · `ui/gallery.js` |

The Documents list is a box of its own height (`min(360px, 45vh)`) and
scrolls inside the rail, so a long day of sends never pushes Notes out of
reach.

## The desk

| Name | What it is | Where |
|---|---|---|
| `desk.groups` | the desk's named tabs, after its name in the head, the shown one underlined, a `!` on one whose panel needs you, a ✕ on each (on hover, and on the shown one), and `+` for a new one (1.57); the `+` alone on a desk with no tabs, or one | `.dk-groups` · `groupsHead()` in `desk.js` |
| `desk.back` | the one chip for the panels in the back, and its list, after the grid's tabs in the desk's head (1.49, 1.69) | `.dk-back` · `backChips()` in `desk.js` |
| `desk.drawer` | the drawer over the bottom of the grid, open on one panel in the back; laid out always, seen only open | `.dk-drawer` · `backLayout()` |

## Today and the Library (2.0)

Home and its named widgets were retired in 2.0 (plan bc3cece875). Today
(`ui/today.js`, part `ui/app/04b-today.js`) and the list of documents
(`ui/library.js`, part `ui/app/04a-library.js`) are drawn on the kit
(`ui/kit.js`) from one store each and carry no `data-part` names; the
shell around them is Nav · Stage · Side (`ui/index.html`, `ui/app/02a-nav.js`).
