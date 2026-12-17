# A friend's snyvi

Two people, each running snyvi, hand each other documents. Sunny sends the
plan for the garden; it shows up on Trapti's Home and in her sidebar under
**From Sunny**, and she reads it like any document. Trapti's agent can offer
one back, and Trapti presses Send. Nothing else travels: no typing into a
desk, no messages, no presence. (A desk's page, sent Friends only, went the
same sealed way from 1.59 to 1.78; the page went in 1.79, and a page frame
from an older friend opens and is dropped.) This page writes down how it
works and what each party sees.

## The shape

```mermaid
flowchart LR
  subgraph S["Sunny's snyvi"]
    H[Home · Pair with a friend] -->|a spoken code| P[(peers: Trapti, keys pinned)]
    A[an agent: offer document] --> Q[the question: Send?]
    M[document menu · Send to…] --> Q
    Q -->|Send| E[seal + sign]
  end
  E -->|POST /to/key ciphertext| W[(relay: a mailbox per address, 7 days)]
  W -->|pushed down the daemon's WebSocket, delete on ack| R
  subgraph T["Trapti's snyvi"]
    R[verify, open] --> I[Inbox · From Sunny]
    R --> N[Home · Arrived · a line from Sunny]
  end
```

Both daemons sit behind NAT and one of them is asleep, so they do not talk
to each other: each has a mailbox at `relay.snyvi.com`, one Cloudflare
Worker (`relay/`), and leaves sealed frames in the other's. The relay sees
two public keys, a size and a time, and holds a frame until it is acked or
seven days have passed. A daemon with a friend keeps one WebSocket open to
its own mailbox, and the relay pushes a frame down it the moment it lands;
the mailbox sleeps in between.

## Keys

A daemon has one identity: an Ed25519 signing key and an X25519 box key,
minted the first time anyone pairs and kept where a desk's key values go
(`src/secrets.rs`): the Keychain on macOS, the Credential Manager on
Windows, a 0600 file on Linux, under desk 0 as `SNYVI_PEER_KEY`. The
signing key's public half, base64url, is the daemon's address at the relay.
No panel's environment ever gets this key: `desk::keys` lists names from
the store, and this name is in no row there.

## Pairing

```mermaid
sequenceDiagram
  participant S as Sunny's daemon
  participant W as relay
  participant T as Trapti's daemon
  Note over S: Pair → code "ocean-ladder-fish-kpm", room = blake3(code), 10 min
  S->>W: PUT /room/{room}/spake  (SPAKE2 message)
  S->>W: doorbell, a WebSocket that waits for free
  T->>W: PUT /room/{room}/spake  (SPAKE2 message)
  W-->>T: S's message
  W-->>S: the bell rings for spake, then S reads T's message
  Note over S,T: K = SPAKE2(code). A third side is refused, the room is spent after both hellos.
  S->>W: PUT /room/{room}/hello  box_K(sign key, box key, name)
  T->>W: PUT /room/{room}/hello  box_K(sign key, box key, name)
  Note over S,T: both pin the other's keys and show the same four emoji from the two addresses
```

The code is three words from the EFF short list and three check letters,
spoken or sent however the two like. SPAKE2 means a relay that saw every
byte, or anyone who guessed at the room, learns nothing without the code,
and a wrong code fails the exchange rather than pairing with a stranger.
Both sides then compare four emoji derived from the two public keys; a
mismatch means the room had a third party, and the row is removed.

A word with a hyphen in it (`yo-yo`, the list's only one) is never minted,
since said aloud it is two words; a code with it from before 1.29 still
joins, typed `yo yo` or `yo-yo`. Cancel, Escape, ✕ or a click outside the
sheet withdraws a waiting code (`DELETE /api/peers/pair/{code}`): it stops
counting toward the five that may wait at once, and its side puts no hello
and pins nothing. Make, while a code of its own waits with three minutes
left, gives that code back. Once the other side's SPAKE2 message is in, a
side waits ninety seconds for its hello, never past the code's end, so the
one who typed a code the maker cancelled hears so within a minute and a half.

## A frame

```
version(1) ‖ sender's signing key(32) ‖ nonce(24) ‖ box(payload) ‖ signature(64)
```

The box is XChaCha20-Poly1305 under a key blake3 derives from the X25519
shared secret and both box keys, with the version and sender as associated
data. The signature is Ed25519 over everything before it. The payload is a
JSON header (`kind`, `title`, `lang`, `name`, the sender's document id) and
the document's bytes, or a note's text.

A receiver finds the sender among its pinned keys first. The relay's
listing names the sender, so a frame from a key the daemon has not met is
not even downloaded: it is acked and gone. Then the signature against the
pinned key, then the box. Anything that does not check is dropped and the
relay is told to forget it.

## What arrives

A document goes through `receive::receive` like every document, with
`origin = peer`, the sender's name on it, and a project of its own: root
`peer:<address>`, named **From Trapti**. It is there within a second while
snyvi runs, and already in the Inbox when the window opens after a night. The sidebar gains one project row
per friend and nothing else, sent to the page as `friend` and with no root:
it is no folder, so it has no desk glyph, no New desk here, no Copy path
and no file manager, only Rename and Remove. A friend has one name: the
row is always **From** and it (`Peer::project_name`), renaming the row
renames the friend (a leading `From ` is the row's), and renaming the friend
from Home's ⋯ moves the row, even one labelled by hand before 1.29. The head
says *from Trapti · verified*, by the name they have now, with what can be
done with it in a row of its own under that. A
second send of the same file is a version of the same row. A muted
friend's documents arrive read.

A line for the notes waits on Home, in **Arrived** -- *"water the beans"
from Trapti* -- with **Keep on…**, which puts it on the desk the reader
picks in one click, and ✕. From 1.53.1 it waits in **On you** too (#196),
on every page and desk, counted in amber with an agent's asks, under *From
friends* with the same Keep on ▾, Home and ✕: a reader working on a desk
never saw Home, and asked their friend where the line was. A line new to
the page rises there as a card with those buttons and the chime, the
first time a page opens after it came as well; with no page in front the
desktop is told, *Trapti sent you a line*, once for a burst, a click on it
opening On you (a document: *Trapti sent you a document*, opening it). A
muted friend's lines are counted and never rise or notify. The sender's
row says where it waits: *arrived 3 min ago · in their On you*. The line on the desk keeps who sent it
(`desk_notes.sent_by`): the rail says *from Trapti* under it and the brief
writes `#93 water the beans (from Trapti)`. Ticking it sends nothing back
by itself: from 1.23 a ticked line from a friend shows **Tell Trapti ✓**,
and one press sends it back done, with the tick's commit (`done`, below).
Arrived cannot be hidden, so a line is never out of sight. Nothing received
is typed into a desk or run; a frame is content.

### Pictures

A Markdown page's own pictures travel inside it. On the way out, each
`![…](relative/path)` that is a png, jpeg, gif or webp beside the file and
inside its project becomes a `data:image/…;base64` URL, while the whole
stays under the 8 MB a frame carries. On the way in, the sanitizer keeps a
`data:` URL only on an `<img>` and only for those four types: no SVG, no
page, no `data:` link. A picture that did not travel -- too large, outside
the project, or sent by a snyvi from before 1.19 -- reads *a picture that
stayed with Trapti: shot.png* where it stood, rather than a broken image.

## Keeping what arrives

```mermaid
flowchart TD
  D[a friend's document] --> Q{a desk for this friend?}
  Q -- "yes, open and not parked" --> K[that desk's project and list, still from them]
  Q -- no --> F[From Trapti in the sidebar]
  F -- "Keep on a desk…" --> K
  K -- "Save into the folder" --> S["desk folder / from-trapti / name, never over a file"]
  L[a friend's line] --> Q2{a desk for this friend?}
  Q2 -- "yes, and room for a suggestion" --> G[a suggestion on that desk, from Trapti]
  Q2 -- no --> A[Home · Arrived]
  A -- "Keep on…" --> N[a line on the desk picked, from Trapti]
  G -- Keep --> N
```

A friend may be given a desk, on their line in Home's Friends (`→ Garden`;
`peers.desk_id`, 0 for their own row). From then on their documents land
in that desk's project and on its list, and their lines arrive as
suggestions on it (three may wait, as an agent's; past that, Arrived). A
desk that is closed or parked when something comes counts as none, so
nothing lands out of sight. Changing it moves nothing already here.

**Keep on a desk…**, in a friend's document's head and menu, moves it and
every version of it into a desk's project (`POST /api/docs/{id}/keep`);
**Keep all on a desk…** on their sidebar row does every one. Still *from
Trapti · verified*, now *on Garden*. Nothing is written to disk.

**Save into the folder** is the one step that writes a friend's bytes to
disk (`POST /api/docs/{id}/save`): into the desk's folder as
`from-trapti/<their file name>`, or the title as a name, and never over a
file -- a second save is `-2`. From there the desk's agents and git see it.
Both are the window's, behind the desk's capability.

## What comes back (1.23)

```mermaid
sequenceDiagram
  participant S as Sunny
  participant R as relay
  participant T as Trapti
  S->>R: document (v 2)
  R->>T: document
  T-->>S: receipt arrived
  T-->>S: receipt read (only if she turned it on for Sunny)
  T-->>S: reply, one line under the head of Sunny's copy
  S->>T: a line
  T-->>S: done, when she ticks it and presses Tell Sunny ✓
```

Three kinds answer a frame, each by the frame's id (the relay's id for it,
which both sides know) or the sender's id for a document:

| kind | carries | lands |
|---|---|---|
| `receipt` | `of` (frame id), `state`: arrived / read | the friend's row on Home: *sent → arrived → read* |
| `reply` | `re` (the sender's document id), `text` ≤ 200 | under the head of the sender's document, every version |
| `done` | `of` (a line's frame id), `text`, `commit?` | the line's row: *✓ done · abc1234*, and a toast |

*Arrived* is sent for every document and line kept. *Read* is sent when a
friend's document is opened, only for a friend the reader turned it on for
(**Tell them when read**, under ⋯ in their row; off by default). A reply is
one line, from **Reply to Trapti…** in the head of her document. A done
goes only when the reader presses **Tell Trapti ✓**. An answer to anything
that did not go to that friend is nothing.

Every frame says `v`, the version of what its snyvi reads (2 from 1.23),
and each friend's last `v` is kept (`peers.v`). The new kinds go only to a
friend at 2: a receipt for an older one is dropped, a reply or a done waits
in the outbox saying *their snyvi is older; this goes once they update*,
and goes the moment a frame from them says 2. A 1.22 that is sent one
anyway keeps it unread (`peer_held`) and reads it after its update.

## A promise (1.48)

A promise is a line the sender means to do by a date, sent from **Promise
to Trapti…** on a dated line of theirs. It travels as a `note` with two
more fields, left out when unset:

| field | |
|---|---|
| `due_at` | when it is due, a unix time |
| `promise` | `true`: the sender's to keep, not the reader's to do |

A snyvi from 1.48 keeps it as a row on Home under the friend's name, never
as a line on a desk. From 1.49 the row keeps the date, the mark and the
keeping as fields (`peer_notes.due_at`, `promise`, `kept_at`,
`kept_commit`) and reads *Sunny promised you: post the release note*, a
**by Fri 30 Oct** chip and, once kept, **kept ✓** -- with only ✕, no Keep
(1.48 glued the date and *· kept ✓* onto the words, and offered Keep). When
the sender ticks the line, their snyvi sends the `done` that already
exists, naming the promise's frame. A snyvi before 1.48 reads past both
fields and shows a plain line. On the sender's side the outbox row names
its line in `re` (`note:<id>`) and carries its date in `extra`; the rail
marks the line **→ Trapti**. The relay is unchanged.

## Where it stands, and a friend's page (1.49)

The audit of sending and receiving (6f451571c6) found the plumbing sound
and the telling thin. 1.49 says, everywhere, who sent what and how far it
got:

- **The sender sees where it went.** On the reader's own document, Send to…
  becomes **→ Trapti · arrived 21:28** once it went (later *read*), in the
  same place and on one line, so the head keeps its height; it follows what
  comes back as it comes. A friend's row on Home has, always, one line under
  their name: *you sent Seed list · arrived 3 min ago*.
- **Away is said.** The line tells a daemon when the other side's socket
  comes and goes (`{"friend":{"on":…}}`) and when it keeps a frame for them
  (`{"held":id}`). A held frame is `peer_outbox.held_at`; who is away is
  kept in memory (`Peers::away`) and on `/api/peers`. The sender reads
  *held, they’re away* -- never *arrived* for what has not. A resend
  forgets what came back about the last send (`peer::queue`).
- **Already there.** A document is immutable, so the same id that arrived
  already would put nothing new in front of them: Send to… answers
  *Trapti already has this version*, with **Send again**.
- **A friend's document says who.** It rises in the corner as *Sunny sent
  you* with its title; a line rises as the line itself, its button where it
  is (its desk, or Home).
- **Their words stay theirs.** A friend's line keeps its words as they wrote
  them; a date in them is read beside them (`peer_notes.due_at`, and the
  desk line's `due_at` on Keep or as a suggestion), shown as a chip.
- **Versions follow the document.** A new version lands with its earlier
  ones: with a desk set for the friend, the earlier ones on their row move
  onto it; with none, the new one joins them where the reader kept them
  (`api_friend::follow_versions`).
- **Replies go both ways.** The reader's own replies stay under their copy
  (`peer_replies.mine`), and under the reader's own document the friend's
  reply can be answered: a `reply` with `own: true`, `re` the reader's own id
  for it, which the friend kept as their copy's `peer_ref`. It is read from
  `v` 4 (`OWN_REPLY_V`, `CONTENT_V` is 4); to an older friend it waits in the
  outbox, *their snyvi is older*, and goes once they update.
- **A page per friend.** `/friend/{id}` (`ui/friend.js`) lists everything
  between the reader and one friend, both ways, newest first
  (`GET /api/peers/{id}/talk?before=`, `peer::timeline`), each row with its
  own buttons, and a foot that sends a line or a document found by name.
  From their name on Home, their sidebar row's menu, and Ctrl K.
- **Pairing in the same moment.** The room's PUT read its sides and wrote
  them back with other requests let in between, so two first messages at
  once could drop one side (404 *not a side of this room*); the relay does
  it under `blockConcurrencyWhile` now, and a daemon puts its message in
  again once on that 404 for a relay not yet deployed with it. A daemon
  going stops its pairings first: a doorbell wait on a runtime being torn
  down was a panic.

## What an agent gets

One way, `offer` with `what: document` (`to`, `id`), listed only to a reader with a friend
(`tools/list` asks the daemon, and lists it when the daemon does not say).
The desk brief names the friends. The
daemon writes an offer and the reader sees the question where they are,
with the agent's name on it: Send, or Not now. An offer not answered when
the panel's program ends is answered No. Nothing leaves on an agent's word;
the friend's agent gets the same tool and nothing more. From 1.23 its
sibling `what: line` (`to`, `text`) offers a line the same way: the reader sees
the line, and Send puts it in the outbox as a line from the reader.

## What goes out

A document or a line goes into the outbox (`peer_outbox`; a line is a row
with `text` and no document) and is tried at once. A relay that cannot be
reached keeps it there, and the link sends it when it is back: the sheet
says *Queued for Trapti* rather than failing. A document is one row per
recipient, so a resend replaces the first; a line is its own row each time.
Send to a friend… is in a document's menu and head only once there is a
friend.

## The relay

`relay/src/index.ts`, one Worker, four Durable Object classes: a room for
the minute of pairing, a mailbox per address, a line per friendship
(1.25.0), and the one meter that estimates the day. Routes:

| Route | Who | What |
|---|---|---|
| `PUT /room/{id}/{stage}` | either side | leave a pairing message, get the other's if it is there |
| `GET /room/{id}/ws?side=` + `Upgrade: websocket` | either side | the doorbell: `{"ready":stage}` when the other's lands; the room hibernates while it waits |
| `GET /room/{id}/{stage}?wait=` | either side | the other's message: at once with `wait=0`; up to 25 s for 1.18.0, which has no doorbell, one poll per side |
| `POST /to/{address}` | the sender's key (1.18.0: anyone) | leave a frame under `x-snyvi-id`; the same id from the same sender replaces; pushed to the link if one is open; 404 when nobody has signed in as the address |
| `GET /inbox/{address}` + `Upgrade: websocket` | the address's key | the link: every waiting frame, then each as it lands, as `{"frame":{id,sender,size,at}}` and, under 128 KB, its bytes; `{"ack":id}` back |
| `GET /inbox/{address}` | the address's key | what is waiting (id, sender, size), at once |
| `GET /inbox/{address}/{id}` | the address's key | the frame |
| `DELETE /inbox/{address}/{id}` | the address's key | ack |
| `GET /line/{me}/{them}` + `Upgrade: websocket` | `me`'s key | the line: frames as binary chunks both ways, the other side's ack as `{"arrived":id}`, `{"friend":{"on":…}}` as the other side comes and goes |

Reads of a mailbox carry `x-snyvi-auth: <seconds>.<sig>`, an Ed25519
signature over the method, path and time, good for ninety seconds; the
upgrade may carry the same as `?auth=` instead, for a client that cannot
set a header. A deposit carries the same, by the sender's key, with the
sender named in `x-snyvi-from` -- the sender the frame names, or it is
refused. 1.18.0 daemons cannot sign, so an unsigned deposit is taken until
the relay's `REQUIRE_SIGNED` is turned on, about two weeks after 1.19.0;
it never replaces a signed one.

A mailbox takes nothing until its owner has signed in (the link, or a
listing; pairing signs in at its end), so an address made up costs the
relay nothing. Twenty frames may wait in it, five from any one sender, and
40 MB in all; past that the sender is told to try later and the frame
waits in its outbox, which does not count the wait as a failed try. The
frames' tables go with the last frame, and a mailbox with nothing waiting
whose owner has not been here for ninety days goes whole. A room takes two
sides and dies after ten minutes. Rooms and mailboxes hold their sockets
through hibernation, so a daemon's link costs nothing while nothing moves,
and "ping" is answered by the runtime without waking it.

Limits are counted by who is asking -- the signed address, the signed
sender, the room -- and by IP only where nothing else is: the first
sign-in of a mailbox and the first message of a room (once per install,
once per pairing), unsigned deposits, and a backstop of 600 calls a minute.
Many people can share an IP; what a limit refuses waits and goes again.
Every 429 and 503 says in `retry-after` when to, and the daemon writes
that into the frame's `next_at`.
Workers Logs are off. `relay/README.md` has the deploy and the numbers.

### The line

Two daemons that both speak 1.25.0 (`v` 3) stop using each other's
mailbox and meet on a line instead: one Durable Object named by their two
addresses sorted, one socket from each side, signed on the upgrade by the
side opening it. Everything is a message on it. A frame goes as binary
chunks of up to 1 MiB, each with a 40-byte header (the frame's id, this
chunk's index, the count), and the line forwards each chunk to the other
side's socket as it comes when that side is there, writing nothing. The
receiver's `{"ack":id}` becomes `{"arrived":id}` for the sender, so the
ack is the arrived receipt and no second frame is sent for it. When the
other side is away the chunks go into rows, the sender hears
`{"held":id}` (its Sent, as a mailbox deposit was), and the frame is
replayed in order at the other side's next connect; an ack that finds the
sender away is kept as a pending word for the sender's next connect. A
frame the line cannot complete, because the receiver left part way, is
asked for again from the top with `{"resend":id}`; a line holding twenty
frames or two full ones answers `{"full":id}` and the sender waits as for
a full mailbox. A message on an open socket costs a twentieth of a request
and never enters the Worker, so a document to a friend who is there is a
tenth of a request where it was eight.

```mermaid
sequenceDiagram
  participant S as Sunny's daemon
  participant L as line (Sunny, Trapti)
  participant T as Trapti's daemon
  S->>L: socket, signed by Sunny
  L-->>S: friend on false
  S->>L: chunks of a frame (a twentieth of a request each)
  L-->>S: held, stored in rows for Trapti
  T->>L: socket, signed by Trapti
  L-->>T: friend on true, then the stored chunks (free)
  L-->>S: friend on true
  T->>L: ack
  L-->>S: arrived (free, or kept until Sunny is next here)
  S->>L: chunks of the next frame
  L-->>T: the same chunks, forwarded as they come, nothing written
```

A daemon keeps its mailbox link only while it has a friend whose snyvi is
older than 1.25.0; a friend's socket arriving on the line is how it learns
their `v` is 3 when no frame has said so yet. The mailbox and its HTTP
routes stay for those friends, and retire two releases after the line.

### What one daemon may spend

Two things keep one daemon from spending the day's requests for everyone.
Each address may open a socket to a given object -- a line, or its mailbox
-- a hundred times in a UTC day; the hundred and first is accepted and
closed at once with code 4429 and the reason `until:<ms>`, the next
midnight, and the daemon sleeps to then. One daemon in a reconnect loop
then costs the relay about two hundred requests a day instead of its
whole budget. And a meter, one Durable Object ticked by one Worker
request in fifty, estimates the day's count: past 70% every new socket is
told `{"quiet":{"until":<ms>}}` and the daemons stop sending read
receipts and hold their reconnects a minute apart; past 85% a mailbox
deposit over 1 MB is a 503 with `retry-after` to midnight, while sockets
and the messages on them go on. Without it the day ends for everyone at
once.

## The threat model, in seven lines

- The relay is honest-but-curious at worst: it holds ciphertext, two
  public keys per frame, sizes and times. It cannot read, forge or replay
  a frame into a daemon (the signature is the sender's, the box is the
  recipient's, an id is one document's).
- A stranger who knows an address can leave five frames in its mailbox;
  the link acks them unread. They cannot read it (reads are signed), nor
  replace a friend's frame (the same id from another sender is kept out).
  An address nobody has signed in as takes nothing at all.
- A wrong or guessed code fails SPAKE2; a room is two sides and ten minutes.
- A stolen `SNYVI_PEER_KEY` is the identity: remove the friend row on the
  other side and pair again. Nothing else is derived from it.
- Nothing received runs: a document is rendered, a line waits for a hand.
- No account, no directory, no presence: two people who have met once.
- Someone with many IPs can still mint keys and fill mailboxes of their
  own, slowly; on the free plan a full relay refuses writes, it never bills.

## Where it lives

`src/peer.rs` (keys, code, frame, relay client, the link's pieces, the
tables), `src/peer/timeline.rs` (a friend's page's list), `src/server/api_peer.rs`
(routes, pairing tasks, what to do with a frame), `src/server/api_friend.rs`
(the page per friend, versions following), `src/server/peer_link.rs` (the
socket to the relay), `src/store/friends.rs` (the store's side),
`ui/peer.js` (the sheets), `ui/friend.js` (a friend's page), `ui/friends.js`
(Settings, Friends), `ui/today.js` (a friend's lines in Needs you), `relay/` (the Worker).
`SNYVI_RELAY` points a daemon at another relay.
