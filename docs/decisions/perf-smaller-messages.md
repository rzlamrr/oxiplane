# Loaded messages take less memory (P09)

Accepted. A loaded message was 1,464 bytes before its text, because every row
has room for the largest content. That was a game, 632 bytes, and next a text
with its link preview. Both parts are now behind a pointer, so a row takes
the pointer when it has none.

| `perf_core burst`, two accounts, 2,400 messages | Before | After |
|---|--:|--:|
| Memory held afterwards | 7.07 MB | 5.45 MB (-22.9 %) |
| Taking in 1,000 updates | 4.47 ms | 4.19 ms, within noise |

Ten alternating pairs, 20 same-build pairs for the noise, one cloud machine.
The held memory is the same every run, and so is the end state of both builds.

The same rows are held for open chats, closed chats kept for coming back, the
recent messages of the kept-message feature and the kept messages. None of
those limits changed: no message is dropped sooner.

`a_loaded_message_stays_small` fails when a new content type makes every row
larger again. Box the rare part then.

A profile's details in an update are boxed too: they became the largest update,
and every waiting update has room for the largest.

Left alone: the animated emoji of a text (120 bytes) and the details most
messages lack (`extras`, 224 bytes). They are read while drawing, and boxing
them saves less.
