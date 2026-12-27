# Saving and removing kept messages (P10)

Accepted. The saved file is byte for byte what it was, so files move freely
between this version and earlier ones.

## What changed

- **The main thread only lists what to save.** `OxiState` holds kept rows and
  earlier texts behind `Arc`, so a save takes a `Snapshot` of pointers. The
  settings writer thread turns it into lines and seals them
  (`write_made_deferred`). There is no new worker: the writer already keeps one
  write per path, drops a replaced one, tries a failed one again, waits at quit
  and stops for a folder that is being deleted. A save replaced before it
  started is never serialized. A read of a queued save makes its bytes itself.
- **One buffer.** Lines are serialized from borrowed fields into the buffer that
  is then encrypted in place and written. Which lines fit is decided newest
  first and the file is oldest first, so each line is reversed as it is added
  and the buffer once at the end.
- **Restoring moves pointers**, and putting kept rows back into a loaded history
  copies only the rows it shows. Before, every page load copied everything kept
  from the chat.
- **Removing many goes through the queue once** (`Bounded::remove_all`), and
  removing everything does not go through it at all.

Kept rows are never changed in place: a save may be reading them.

In one update that deletes both your own and others' messages, your own now
leave the store before the others join it. With a full store that can spare one
more old copy than before; it never drops more.

## Numbers

`perf_core kept`, medians of 20 alternating pairs on one cloud container
(Linux x64, 4 cores), 5,000 messages and an 8 MB file:

| Step | Thread | Before | After |
|---|---|--:|--:|
| Save, main thread's part | main | 18.1 ms | 0.4 ms |
| Lines and seal | writer | (main) | 14.4 ms |
| Most memory while making the lines | | 23.4 MB | 8.5 MB |
| More memory while sealing | | 16.0 MB | 0 |
| Read, open and parse | worker | 17.4 ms | 18.8 ms |
| Most memory while parsing | | 24.0 MB | 14.6 MB |
| Restore | main | 10.9 ms | 0.65 ms |
| Most memory while restoring | | 25.1 MB | 0.5 MB |
| Remove all, 5,000 | main | 47.8 ms | 1.7 ms |
| Remove all, 2,500 | main | 12.4 ms | 0.6 ms |

Reading the file back is about 1.4 ms slower, off the main thread: its buffer
is new memory where the old code reused some. File size is unchanged.

Not measured: Windows, and a real account. To go back, revert the commit; the
file format does not change.
