<!-- snyvi init-claude wrote this; snyvi uninstall-claude takes it out, and an update rewrites it. -->

# A gallery, a card, a link

Read `SKILL.md` first. These keep something in view on the desk while you
work; a figure kept after you are gone is a number on the organization's
dashboard ([org.md](org.md), "Numbers").

## A gallery

`add_to_gallery` is for what an image or video model made **for the user**:
OpenRouter, fal, Replicate, a local model, a render. Each output is a tile in
the desk's Gallery, under the sections of its rail; the user opens it big,
steps through, and picks one. Their pick and a line reach you on your next
prompt.

- `file` is on this machine: download the model's output first, never a URL
  (a provider's link expires). snyvi copies it in.
- A slow model: call it first with `job` and no file (the tile says it is
  being made), then the same `job` with the `file`, or with `failed`.
- Give `caption` (what differs from the others), `model`, `prompt`, `cost`
  in dollars. A clip can have a `poster` (`ffmpeg -ss 0 -i clip.mp4 -frames:v 1 poster.jpg`).
- It shows at once: a picture you made for this desk asks no card.
- Not for screenshots of your work or documents: those are `send_document`.

```text
add_to_gallery { file: "/abs/out/r2-b.png", caption: "warm, closer", model: "flux-1.1-pro",
                 prompt: "…", cost: 0.04, job: "r2-b" }
```

A script does the same: `snyvi gallery add out.png --caption "warm" --model flux --cost 0.04 --desk 3`.

## A card and a link

A card is the panel's passing word, above the rail's foot while the panel
has focus: a **link** to where the work can be seen (a preview, a deploy, a
PR, a CI run, a doc) or one line of **text** on where it is ("Building
3/7"), with `tone` (`run` while it goes, `ok`, `warn`, `bad`). Use
`show_card` with an `id` and send it again to update in place; `for` is the
seconds it stays (10-3600), left out to keep it while the session runs;
`show_card` with `clear` and its `id` takes it off. The newest three show; a panel keeps six. Never
a paragraph or a to-do of theirs. The user can close a card with its ✕;
snyvi then tells you so, and a closed card stays closed for the session.
Cards go when the session ends. Don't put a PR card: snyvi shows the
thread's PR, with its checks, while it is open.

A place the desk keeps is a **link** in the rail's foot: `show_card`, `kind: "pin"`, with a
label and the url, for the live site, a staging deploy that stays, a
dashboard -- what the user wants one click away on any day. It stays until
they take it out with its ✕, and a link they took out stays out. Pin the same
url to relabel it. A desk shows six. A dev server or a CI run is a card, not
a link.
