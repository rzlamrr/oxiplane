# launch-graphics-workers: Linux builds its drawing pipelines on workers

Roadmap task P07, the Linux part.

## Problem
A launch on Linux with an existing profile showed its first frame about 160 ms after the
process started. About 100 ms of that lay between `kit_ready` and `window_open`: opening the
window, nearly all of it graphics setup on the main thread. A samply profile (4 kHz, one launch)
charged the main thread with:

| work | ms |
| --- | ---: |
| nine render pipelines, one after the other | 52 |
| starting OpenGL, the fallback, beside Vulkan | 14 |
| the Vulkan device | 12 |
| two shader modules | 8 |
| reading the installed fonts (119 faces) | 4 |

The app's own steps (settings, sweeps, `OxiApp::new`, layout) were small beside it.

## Decision
- The pipelines are made side by side, each on a scoped thread, and all of that on a worker
  (`third_party/gpui-renderer-wgpu/src/side_by_side.rs`). The main thread goes on to connect the
  account and lay out the first frame, and the first draw waits for whatever is not done.
- Nothing is put off until its first use. Every pipeline is there before the first frame is
  drawn, as before, so no later stall takes the place of this one.
- A worker's panic goes on at the first draw, on the main thread, where it was before. When a
  thread can't be started the pipelines are made in place.
- OpenGL has one context that threads would only queue for, so it keeps the old order. So does
  the browser.
- A changed window transparency and a recovered GPU rebuild their pipelines the same way.

No cache is written, so there is nothing to key by driver or to go stale.

## Tried and dropped
Loading the Vulkan drivers on a worker as soon as the platform is created, before the window.
Opening the window got shorter by as much as the platform's own start got longer. The two
runs' first frame was the same (133.1 ms with and without, 20 pairs).

The same idea on Windows: the Direct3D device and the font settings made on a worker while the
platform starts. On a hosted Windows machine (no real GPU, `launch-returning`, up to 20 launches
each) the first frame came at 159.9 ms before and 157.2 ms after. The base against itself already
differed by 1.3 ms, and single launches ranged from 150 to 490 ms. A few launches were thrown out
because the machine's clock was set during them, so the comparison is not a complete one. A gain
that small does not pay for a second thread that owns the device, and the code was left out.

## Results
Base 249dd941d against this change, `--profile release-symbols` (the release code with names),
`launch-returning`, 20 alternating pairs, 2026-12-27. Noise is the 95th percentile over 20 pairs
of the base against itself. Medians in ms after the process started:

| mark | base | new | median difference | noise |
| --- | ---: | ---: | ---: | ---: |
| `chats_loaded` | 139 | 79 | -44 % | 26 % |
| `first_render` | 141 | 95 | -34 % | 26 % |
| `chat_list_presented` | 189 | 149 | -24 % | 20 % |
| `conversation_presented` | 266 | 227 | -17 % | 19 % |
| `network_ready` | 277 | 271 | -2 % | 7 % |

The conversation's gain is inside the noise. With a new profile (15 pairs, noise not measured)
the chat list was presented at 422 and 397 ms.

Other starts, one each: to the tray, OpenGL only, and pinned to one core all started and quit
normally, and a second launch handed over its link in 8 ms. OpenGL (524 and 512 ms) and one core
(555 and 549 ms) took as long as before. Four offline demos, one with glass, drew the same
picture to the pixel.

## Limits
- Measured in a cloud container: 4 cores, Xvfb, Mesa's software Vulkan. A real driver compiles
  pipelines in its own time and often from its own cache, so the gain on a desktop will differ.
- Not measured: a real GPU, Wayland, a cold file cache, a locked start, several accounts, and the
  first call.
- Starting OpenGL beside Vulkan still costs its 14 ms. Skipping it changes which GPU is picked
  on some machines, so it needs a test on real hardware first.

## Measuring

    python3 scripts/perf/trace.py --runs 20 --build a=<base> --build b=<base> --out /tmp/noise launch-returning
    python3 scripts/perf/trace.py --runs 20 --build base=<base> --build new=<new> --out /tmp/pair launch-returning
    python3 scripts/perf/trace_report.py compare /tmp/pair base new --noise /tmp/noise

To undo it, revert the commit; no saved file depends on it.
