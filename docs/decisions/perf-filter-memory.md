# Filter pauses and passing memory (P09)

Accepted. Raw samples: `perf_core filtering turnover`, ten alternating pairs
on one cloud machine (4 cores), base against these commits.

| | Before | After |
|---|--:|--:|
| Block one person, 10,000 chats: time | 10.4 ms | 0.4 ms |
| the same, memory asked for | 54 MB | 0.02 MB |
| Turn rules on, 10,000 chats: memory asked for | 62 MB | 2.2 MB |
| Slowest redraw, 400 messages in use | 8.8 ms | 2.2 ms |
| Slowest redraw, 4,000 in use | 73 ms | 2.7 ms |
| Slowest redraw, 15,000 in use | 266 ms | 5.7 ms |

The memory rows and the count of messages matched again are the same every
run. No same-build noise run was made for `turnover`; its pauses shrink
several times over, and the small gains in its median times are not claimed.

## What changed

- **A preview keeps its filter text whole.** It was put together from its
  parts, a copy, every time a rule was tried.
- **A block judges only who it names**: the sender, the author of a forward or
  the inline bot. It used to judge every chat's last message.
- **A full memory forgets what nobody asked for again**, instead of all 20,000
  answers. The messages on screen were matched again in one frame each time.
  The limit and the memory it takes are the same.

## Tried and dropped: two halves

Two generations of 10,000 answers, dropping the older one, did as well with up
to 4,000 messages in use. With 15,000 the halves pushed each other out: 4.6
million answers matched again instead of 165,000, and 94 s instead of 6 s for
the whole run. One table with a "used" mark has no such edge below 17,500.
Above that it starts over, as before.

## Looked at, left alone

- **Pictures.** `image_budget.rs` already has byte limits, 48 MB while
  scrolling and 8 MB idle, and never drops what is on screen. A soak of 30
  rounds of viewer, stickers, search, chats and accounts held 4 textures after
  every round and 270 to 275 MB from the second on (293 MB peak), software
  rendering included. Nothing there asks for another budget.
- **After logging out** the engine still holds its answers until the rules
  change: hashes and yes or no, never text. It is shared by all accounts.

Not measured: Windows, macOS, a real GPU, a live account.
