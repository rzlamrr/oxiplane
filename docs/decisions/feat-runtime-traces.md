# Runtime traces (P02)

How to use them: `docs/performance.md`.

## Choices

- **Launches run the real app** against a stand-in for `libtdjson`, not a demo:
  sign-in, the receive thread, the chat list and the link handler are the ones
  users get. A demo skips most of what a launch does.
- **`conversation_presented` needs a painted row**, not an opened chat. An empty
  or loading chat is not usable.
- **Outside macOS "presented" is the handover to the graphics API** through a
  hook in `Window::present`. Reading the display's own time needs a different
  API per compositor. It costs one atomic load when no trace is asked for.
- **In-app scenarios are `frame-profiler` only.** They would add size to
  releases for nothing. (Releases have since dropped the other screenshot
  demos too: `app-code-size.md`.)
- **Input goes through `Window::dispatch_event`**, so a run does not depend on
  the window manager or the pointer. The system's own input delay is not in the
  numbers.
- **A chat left scrolled up opens at its latest messages again**, which is what
  the app does when a chat is chosen from the list
  (`sweep-scroll-restore.md`). The navigation scenario checks that.
- **`OXI_DATA_ROOT` also works in `frame-profiler` builds**, because Windows and
  macOS give no other way to keep a launch away from the real profile. The
  harness refuses a build that lacks it there.

- **Filtering, bursts and kept messages run without a window**, as an example
  of the core library. Examples are in no package, and the steps of the kept
  message file are only reachable with `test-support`, which no app build has.

## Not covered

- Input delay during a burst with real drawing, and GPU use.
- Starting and stopping TDLib clients in the soak.
- The cost of real TDLib, which the stand-in leaves out.
- A cold file cache: the harness does not clear the system's caches.
