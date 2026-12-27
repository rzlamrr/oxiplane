#!/usr/bin/env python3
"""Run Oxiplane's performance scenarios and record raw traces.

    trace.py --out DIR --build base=PATH [--build candidate=PATH] [SCENARIO ...]

Scenarios (all by default): launch-fresh, launch-returning, navigation,
scroll-text, scroll-albums, scroll-emoji, scroll-animated, idle, soak; with --core
also filtering, turnover, burst, kept. DIR must not exist yet. Two builds take turns, and swap who goes first each round. Give the
same file twice, with 20 runs, to measure the noise. docs/performance.md has
the build commands and what each number means.

The launch scenarios work with an ordinary release build. The others need
`--features frame-profiler`. Everything is synthetic: no account, no network.
The exit code is 1 when any run is incomplete.
"""

import argparse
import contextlib
import ctypes
import hashlib
import json
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import trace_fixture  # noqa: E402
import trace_report  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parents[2]
WINDOWS, LINUX = os.name == "nt", sys.platform.startswith("linux")
RUNS = {"launch-fresh": 10, "launch-returning": 10, "idle": 1, "soak": 1, "filtering": 10, "turnover": 10, "burst": 10, "kept": 10}
APP_SCENARIOS = ("launch-fresh", "launch-returning", "navigation", "scroll-text", "scroll-albums",
                 "scroll-emoji", "scroll-animated", "idle", "soak")
SCENARIOS = APP_SCENARIOS + trace_report.CORE
# How far the wall clock may move against the steady one during a run.
CLOCK_STEP_US = 5_000


def command_output(*command):
    try:
        done = subprocess.run(command, capture_output=True, text=True, timeout=30, cwd=REPO)
    except (OSError, subprocess.TimeoutExpired):
        return None
    return done.stdout.strip() if done.returncode == 0 else None


def sha256(path):
    with open(path, "rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def pin(name):
    text = (REPO / "src/pins.rs").read_text()
    return re.search(rf'{name}: &str =\s*"([^"]+)"', text).group(1)


def powershell(script):
    return command_output("powershell", "-NoProfile", "-Command", script)


def cpu_name():
    if LINUX:
        found = re.search(r"model name\s*:\s*(.+)", pathlib.Path("/proc/cpuinfo").read_text())
        return found.group(1) if found else platform.machine()
    if WINDOWS:
        return powershell("(Get-CimInstance Win32_Processor).Name") or platform.processor()
    return platform.processor()


def memory_gb():
    if LINUX:
        return round(os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES") / 2**30)
    if WINDOWS:
        found = powershell("(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory")
        return round(int(found) / 2**30) if found else None
    return None


def gpu_name(software):
    if software:
        return "software (Mesa lavapipe)"
    if WINDOWS:
        return powershell("(Get-CimInstance Win32_VideoController | "
                          "ForEach-Object { $_.Name + ' ' + $_.DriverVersion }) -join ', '")
    listed = command_output("vulkaninfo", "--summary") or ""
    names = re.findall(r"deviceName\s*=\s*(.+)", listed)
    drivers = re.findall(r"driverInfo\s*=\s*(.+)", listed)
    return ", ".join(f"{n} {d}" for n, d in zip(names, drivers)) or "unknown"


def power_mode():
    if LINUX:
        with contextlib.suppress(OSError):
            path = "/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor"
            return pathlib.Path(path).read_text().strip()
    if WINDOWS:
        found = re.search(r"\(([^)]+)\)", command_output("powercfg", "/getactivescheme") or "")
        return found.group(1) if found else "unknown"
    return "unknown"


def os_name():
    if LINUX:
        with contextlib.suppress(OSError):
            return f"{platform.freedesktop_os_release()['PRETTY_NAME']}, Linux {platform.release()}"
    return platform.platform()


def has_video_decoder(args, builds):
    """Whether every build finds the library that plays clips and video stickers."""
    name = "quillvideo.dll" if WINDOWS else "libquillvideo.dylib" if sys.platform == "darwin" else "libquillvideo.so"
    prefix = "vendor/ffmpeg/prefix"
    return bool(args.video_lib) or all(
        any((folder / name).is_file() for folder in (
            path.parent, path.parent / "lib",
            *(up / prefix / part for up in path.parents for part in ("lib", "bin"))))
        for path in builds.values())


def files(builds):
    return {label: {"bytes": path.stat().st_size, "sha256": sha256(path)} for label, path in builds.items()}


def describe(args, builds, cores, runs):
    software = args.software
    return {
        "schema": trace_report.SCHEMA,
        "fixture": trace_fixture.VERSION, "seed": trace_fixture.SEED,
        "scenarios": args.scenarios, "runs": runs, "quick": args.quick,
        "settings": {"scroll_seconds": args.scroll_seconds, "rate": args.rate, "laps": args.laps,
                     "idle_settle": args.idle_settle, "idle_seconds": args.idle_seconds, "cycles": args.cycles},
        "build_flags": args.build_flags,
        "software_rendering": software,
        "video_decoder": has_video_decoder(args, builds),
        "source": {
            "commit": command_output("git", "rev-parse", "HEAD") or "unknown",
            "dirty": bool(command_output("git", "status", "--porcelain")),
            "lock_sha256": sha256(REPO / "Cargo.lock"),
            "rustc": (command_output("rustc", "-V") or "unknown"),
            "tdlib": f"synthetic stand-in for {pin('TDLIB_GIT_COMMIT')[:12]}",
        },
        "machine": {
            "target": re.sub(r"(?s).*host: (\S+).*", r"\1", command_output("rustc", "-vV") or "unknown"),
            "os": os_name(), "cpu": cpu_name(), "cpu_count": os.cpu_count(),
            "memory_gb": memory_gb(), "gpu": gpu_name(software),
            "display": "Xvfb 1400x900" if args.xvfb else "the desktop's own" if builds else "none",
            "display_scale": args.scale, "refresh_hz": args.refresh, "power_mode": power_mode(),
            "file_cache": "warm (not controlled)",
        },
        "builds": files(builds or cores),
        "core_builds": files(cores) if builds else {},
    }


# Reading a process from outside.

def linux_family(pid):
    """`pid` and its descendants."""
    children = {}
    for entry in pathlib.Path("/proc").iterdir():
        if entry.name.isdigit():
            with contextlib.suppress(OSError, ValueError, IndexError):
                stat = (entry / "stat").read_text()
                children.setdefault(int(stat.rpartition(")")[2].split()[1]), []).append(int(entry.name))
    family, waiting = [], [pid]
    while waiting:
        one = waiting.pop()
        family.append(one)
        waiting += children.get(one, [])
    return family


def linux_reading(pid):
    """`threads` is {thread: times it went to sleep}, so far."""
    ticks = pss = 0
    threads = {}
    for member in linux_family(pid):
        root = pathlib.Path("/proc") / str(member)
        try:
            fields = (root / "stat").read_text().rpartition(")")[2].split()
            ticks += int(fields[11]) + int(fields[12])
            pss += int(re.search(r"^Pss:\s+(\d+)", (root / "smaps_rollup").read_text(), re.M).group(1))
            tasks = list((root / "task").iterdir())
        except (OSError, AttributeError):
            if member == pid:
                raise trace_report.Incomplete("the process could not be read") from None
            continue
        for task in tasks:
            # A thread may end while the list is walked.
            with contextlib.suppress(OSError):
                found = re.search(r"^voluntary_ctxt_switches:\s+(\d+)", (task / "status").read_text(), re.M)
                if found:
                    threads[int(task.name)] = int(found.group(1))
    return {"cpu_ms": ticks * 1000 / os.sysconf("SC_CLK_TCK"), "threads": threads,
            "main_thread": pid, "pss_mb": pss / 1024}


def windows_reading(pid):
    kernel, psapi = ctypes.windll.kernel32, ctypes.windll.psapi
    kernel.OpenProcess.restype = ctypes.c_void_p

    class Counters(ctypes.Structure):
        _fields_ = [("size", ctypes.c_uint32), ("faults", ctypes.c_uint32)] + [
            (name, ctypes.c_size_t) for name in
            ("peak_set", "set", "peak_paged", "paged", "peak_nonpaged", "nonpaged",
             "pagefile", "peak_pagefile", "private")]

    handle = ctypes.c_void_p(kernel.OpenProcess(0x1000 | 0x0010, False, pid))
    if not handle:
        raise trace_report.Incomplete("the process could not be opened")
    try:
        counters = Counters(size=ctypes.sizeof(Counters))
        times = [ctypes.c_uint64() for _ in range(4)]
        read = (psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.size)
                and kernel.GetProcessTimes(handle, *(ctypes.byref(one) for one in times)))
    finally:
        kernel.CloseHandle(handle)
    if not read:
        raise trace_report.Incomplete("the process could not be read")
    return {"cpu_ms": (times[2].value + times[3].value) / 10_000, "threads": None,
            "private_mb": counters.private / 2**20}


def reading(pid):
    if LINUX:
        return linux_reading(pid)
    if WINDOWS:
        return windows_reading(pid)
    raise trace_report.Incomplete("idle is only read on Linux and Windows")


def between(first, last, seconds):
    """What a phase cost a second. Threads that ended meanwhile are left out."""
    wakeups = main_wakeups = None
    if last["threads"] is not None:
        gone_to_sleep = {thread: count - first["threads"].get(thread, 0)
                         for thread, count in last["threads"].items()}
        wakeups = sum(gone_to_sleep.values()) / seconds
        main_wakeups = gone_to_sleep.get(last["main_thread"], 0) / seconds
    memory = "pss_mb" if "pss_mb" in last else "private_mb"
    return {"cpu_ms_per_s": (last["cpu_ms"] - first["cpu_ms"]) / seconds,
            "wakeups_per_s": wakeups, "main_wakeups_per_s": main_wakeups, memory: last[memory]}


class Bench:
    """What every run shares: the fake TDLib, the pictures, the environment."""

    def __init__(self, args, work):
        self.args, self.work = args, work
        suffix = "tdjson.dll" if WINDOWS else "libtdjson.dylib" if sys.platform == "darwin" else "libtdjson.so"
        self.tdjson = work / suffix
        subprocess.run(["rustc", "--edition", "2024", "--crate-type", "cdylib", "--crate-name", "tdjson",
                        "-O", str(REPO / "scripts/perf/fake_tdjson.rs"), "-o", str(self.tdjson)],
                       check=True, cwd=REPO)
        self.script = work / "account.txt"
        self.script.write_text(trace_fixture.tdlib_script(), encoding="utf-8")
        self.pictures = work / "pictures"
        self.pictures.mkdir()
        trace_fixture.write_pictures(self.pictures)

    def environment(self, home, **extra):
        env = {key: value for key, value in os.environ.items()
               if not key.startswith(("OXI_", "TELEGRAM_", "XDG_DATA", "XDG_CONFIG"))}
        home.mkdir(parents=True, exist_ok=True)
        if not WINDOWS:
            env["HOME"] = str(home)
            env["XDG_DATA_HOME"] = str(home / "data")
        env["OXI_DATA_ROOT"] = str(home / "data" / "root")
        # The welcome is over in every profile: it would wait for a click.
        # A build without OXI_DATA_ROOT uses the folder of its own name.
        for root in ("root", "oxiplane", "oxiplanedebug"):
            (home / "data" / root).mkdir(parents=True, exist_ok=True)
            (home / "data" / root / "first_run.json").write_text('{"completed": true}')
        if self.args.video_lib:
            env["OXI_VIDEO_LIB"] = str(self.args.video_lib)
        env.update(extra)
        return env

    def start(self, command, env, log):
        return subprocess.Popen([*self.args.wrap, *map(str, command)], env=env, stdout=log, stderr=log,
                                stdin=subprocess.DEVNULL, cwd=self.work)


def check_alive(process):
    if process.poll() is not None:
        raise trace_report.Incomplete(f"the app ended early (exit code {process.returncode})")


def stop(process):
    if process.poll() is None:
        process.kill()
    process.wait()


def ended_well(process, seconds):
    try:
        code = process.wait(seconds)
    except subprocess.TimeoutExpired:
        raise trace_report.Incomplete("the app did not quit") from None
    if code:
        raise trace_report.Incomplete(f"the app failed (exit code {code})")


def launch(bench, binary, home, log):
    """One start of the real app against the synthetic account, to the chat a
    link opened, then a clean quit."""
    # A new file each time: marks of an earlier launch can't be taken for this one's.
    trace = pathlib.Path(tempfile.mkdtemp(dir=bench.work)) / "startup.txt"
    env = bench.environment(
        home, OXI_STARTUP_TRACE=str(trace), OXI_TDJSON_PATH=str(bench.tdjson),
        OXI_FAKE_TD_SCRIPT=str(bench.script), OXI_FAKE_TD_VERSION=pin("TDLIB_CMAKE_VERSION"),
        TELEGRAM_API_ID="1", TELEGRAM_API_HASH="0" * 32)
    if bench.args.request_log:
        env["OXI_FAKE_TD_LOG"] = str(bench.args.request_log)
    wall, steady = time.time_ns(), time.monotonic_ns()
    process = bench.start([binary, trace_fixture.LINK], env, log)
    try:
        deadline = time.monotonic() + bench.args.timeout
        while True:
            check_alive(process)
            text = trace.read_text() if trace.exists() else ""
            seen = {line.split(" ")[0] for line in text.splitlines()}
            missing = [mark for mark in trace_report.LAUNCH_MARKS if mark not in seen]
            if not missing:
                break
            if time.monotonic() > deadline:
                raise trace_report.Incomplete("never reached: " + ", ".join(missing))
            time.sleep(0.05)
        moved = (time.time_ns() - wall) - (time.monotonic_ns() - steady)
        if abs(moved) / 1000 > CLOCK_STEP_US:
            raise trace_report.Incomplete("the system clock was changed during the launch")
        time.sleep(1)
        check_alive(process)
        subprocess.run([str(binary), "--quit"], env=env, stdout=log, stderr=log, timeout=30, check=False)
        ended_well(process, 30)
        return trace_report.launch_sample(trace.read_text(), wall / 1000)
    finally:
        stop(process)


def demo(bench, binary, scenario, home, log, watch=None, **settings):
    """One in-app scenario; `watch` runs beside it. Returns the trace lines."""
    folder = pathlib.Path(tempfile.mkdtemp(dir=bench.work))
    trace = folder / "trace.jsonl"
    env = bench.environment(
        home, OXI_PERF_TRACE=str(trace), OXI_DEMO_LINGER_MS="600000", OXI_ASSUME_ACTIVE="1",
        OXI_DEMO_STRESS_PHOTOS=str(bench.pictures), OXI_DEMO_THEME="dark",
        **{name: str(value) for name, value in settings.items()})
    process = bench.start([binary, "--screenshot-demo", f"perf-{scenario}", folder], env, log)
    try:
        if watch:
            watch(process, trace)
        ended_well(process, bench.args.timeout + 600)
        if not trace.exists():
            raise trace_report.Incomplete("no trace was written: is this a frame-profiler build?")
        return trace_report.read_trace(trace.read_text())
    finally:
        stop(process)


def marks(trace):
    """The names of the marks written so far."""
    if not trace.exists():
        return []
    # What follows the last line break is still being written.
    whole = trace.read_text().split("\n")[:-1]
    return [json.loads(line)["name"] for line in whole if '"mark"' in line]


def watch_idle(bench, process_readings):
    """Reads the process when a phase starts and when it ends."""
    args = bench.args

    def wait_for(process, trace, count):
        deadline = time.monotonic() + args.idle_settle + args.idle_seconds + args.timeout
        while len(marks(trace)) < count:
            check_alive(process)
            if time.monotonic() > deadline:
                raise trace_report.Incomplete("the idle phases did not advance")
            time.sleep(0.1)

    def watch(process, trace):
        for index, phase in enumerate(trace_report.IDLE_PHASES):
            wait_for(process, trace, 2 * index + 1)
            first, started = reading(process.pid), time.monotonic()
            time.sleep(args.idle_seconds)
            check_alive(process)
            last, seconds = reading(process.pid), time.monotonic() - started
            # The next phase starts with work, which must not be counted here.
            if len(marks(trace)) != 2 * index + 1:
                raise trace_report.Incomplete(f"the {phase} phase ended before it was read")
            process_readings[phase] = between(first, last, seconds)

    return watch


def memory(found):
    return found.get("pss_mb", found.get("private_mb"))


def watch_soak(bench, process_readings):
    """Reads the memory after every cycle, and in between for its peak."""
    cycles = bench.args.cycles

    def watch(process, trace):
        after, peak, threads = [], 0.0, []
        deadline = time.monotonic() + 30 * cycles + bench.args.timeout
        while len(after) < cycles:
            check_alive(process)
            if time.monotonic() > deadline:
                raise trace_report.Incomplete("the soak cycles did not advance")
            done = marks(trace).count("cycle")
            now = reading(process.pid)
            peak = max(peak, memory(now))
            if done > len(after):
                after.append(memory(now))
                threads.append(len(now["threads"]) if now["threads"] else None)
            time.sleep(0.2)
        process_readings.update(after_mb=after, peak_mb=peak, threads=threads)

    return watch


def run_one(bench, binary, label, scenario, home, log):
    args = bench.args
    if scenario in trace_report.CORE:
        return core(bench, binary, scenario, home, log)
    if scenario.startswith("launch"):
        return launch(bench, binary, home, log)
    if scenario == "navigation":
        return trace_report.navigation_sample(
            demo(bench, binary, scenario, home, log, OXI_PERF_LAPS=args.laps), args.laps)
    if scenario == "idle":
        readings = {}
        lines = demo(bench, binary, scenario, home, log, watch=watch_idle(bench, readings),
                     OXI_PERF_SETTLE=args.idle_settle, OXI_PERF_SECONDS=args.idle_seconds + 3)
        return trace_report.idle_sample(lines, readings)
    if scenario == "soak":
        readings = {}
        lines = demo(bench, binary, scenario, home, log, watch=watch_soak(bench, readings),
                     OXI_PERF_CYCLES=args.cycles)
        return trace_report.soak_sample(lines, readings, args.cycles)
    lines = demo(bench, binary, scenario, home, log,
                 OXI_PERF_SECONDS=args.scroll_seconds, OXI_PERF_RATE=args.rate)
    return trace_report.scrolling_sample(lines, args.scroll_seconds, args.rate)


def core(bench, binary, scenario, home, log):
    """One scenario without a window. Its answer is numbers only."""
    process = subprocess.Popen([*bench.args.wrap, str(binary), scenario], env=bench.environment(home),
                               stdout=subprocess.PIPE, stderr=log, stdin=subprocess.DEVNULL, cwd=bench.work)
    try:
        text, _ = process.communicate(timeout=bench.args.timeout + 600)
    except subprocess.TimeoutExpired:
        raise trace_report.Incomplete("the scenario did not end") from None
    finally:
        stop(process)
    ended_well(process, 1)
    return trace_report.core_sample(scenario, text)


def record(bench, app_builds, cores, runs, out):
    complete = True
    for scenario in bench.args.scenarios:
        builds = cores if scenario in trace_report.CORE else app_builds
        (out / scenario).mkdir()
        profiles = {}
        if scenario == "launch-returning":
            # One launch fills the profile; it is not measured.
            for label, binary in builds.items():
                profiles[label] = bench.work / f"profile-{label}"
                with open(bench.work / "log.txt", "w") as log, contextlib.suppress(trace_report.Incomplete):
                    launch(bench, binary, profiles[label], log)
        for number in range(1, runs[scenario] + 1):
            order = list(builds) if number % 2 else list(builds)[::-1]
            for label in order:
                home = profiles.get(label) or pathlib.Path(tempfile.mkdtemp(dir=bench.work))
                run = {"scenario": scenario, "label": label, "number": number}
                log_path = bench.work / "log.txt"
                with open(log_path, "w") as log:
                    try:
                        run["sample"] = run_one(bench, builds[label], label, scenario, home, log)
                        run["metrics"] = trace_report.metrics(scenario, run["sample"])
                    except trace_report.Incomplete as reason:
                        run["incomplete"] = str(reason)
                state = run.get("incomplete", "ok")
                print(f"{scenario} {label} {number}/{runs[scenario]}: {state}", flush=True)
                if "incomplete" in run:
                    complete = False
                    # Shown, never saved: the log can hold local paths.
                    print("".join(log_path.read_text(errors="replace").splitlines(True)[-12:]), file=sys.stderr)
                (out / scenario / f"{label}-{number:03}.json").write_text(json.dumps(run) + "\n")
                if label not in profiles:
                    shutil.rmtree(home, ignore_errors=True)
    return complete


@contextlib.contextmanager
def display(args):
    """A virtual screen, so nothing covers the window and no desktop is needed."""
    if not args.xvfb:
        yield
        return
    read, write = os.pipe()
    server = subprocess.Popen(["Xvfb", "-displayfd", str(write), "-screen", "0", "1400x900x24"],
                              pass_fds=[write], stderr=subprocess.DEVNULL)
    os.close(write)
    try:
        with os.fdopen(read) as chosen:
            number = chosen.readline().strip()
        if not number:
            raise SystemExit("Xvfb did not start")
        os.environ["DISPLAY"] = f":{number}"
        os.environ.pop("WAYLAND_DISPLAY", None)
        yield
    finally:
        server.terminate()
        server.wait()


def parse_builds(option, pairs):
    builds = {}
    for pair in pairs:
        label, separator, path = pair.partition("=")
        if not separator or not re.fullmatch(r"[a-z0-9]+", label) or label in builds:
            raise SystemExit(f"--{option} wants name=path, each name once in a-z and 0-9: {pair}")
        builds[label] = pathlib.Path(path).resolve()
        if not builds[label].is_file():
            raise SystemExit(f"no such file for --{option} {label}")
    return builds


def guard_profile(builds, scenarios):
    """Never start a build that would open this user's own account folder."""
    if LINUX or not any(scenario.startswith("launch") for scenario in scenarios):
        return
    for label, path in builds.items():
        if b"OXI_DATA_ROOT" not in path.read_bytes():
            raise SystemExit(f"build {label} can't be pointed at a synthetic profile on this system: "
                             "build it with --features frame-profiler")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("scenarios", nargs="*", metavar="SCENARIO")
    parser.add_argument("--build", action="append", default=[], metavar="NAME=PATH", help="an oxi binary")
    parser.add_argument("--core", action="append", default=[], metavar="NAME=PATH",
                        help="the perf_core example of the same sources, for filtering, burst and kept")
    parser.add_argument("--out", required=True, type=pathlib.Path)
    parser.add_argument("--runs", type=int, help="runs per scenario and build")
    parser.add_argument("--quick", action="store_true", help="short runs, to check that it all works")
    parser.add_argument("--rate", type=int, default=60, help="wheel events a second")
    parser.add_argument("--refresh", type=float, help="the display's refresh rate, for the record")
    parser.add_argument("--scale", type=float, default=1.0, help="the display's scale, for the record")
    parser.add_argument("--build-flags", help="how the builds were made, for the record")
    parser.add_argument("--desktop", action="store_true", help="Linux: this desktop, not a virtual screen")
    parser.add_argument("--timeout", type=int, default=60, help="seconds a launch may take")
    parser.add_argument("--wrap", default="", help="a profiler to start the app under, for attribution")
    parser.add_argument("--request-log", type=pathlib.Path, help="list the TDLib request types launches send")
    parser.add_argument("--video-lib", type=pathlib.Path, help="the quillvideo library, when none is beside a build")
    args = parser.parse_args(argv)
    if args.video_lib:
        args.video_lib = args.video_lib.resolve(strict=True)
    args.wrap = args.wrap.split()
    builds, cores = parse_builds("build", args.build), parse_builds("core", args.core)
    args.scenarios = args.scenarios or [
        *(APP_SCENARIOS if builds else ()), *(trace_report.CORE if cores else ())]
    args.build_flags = args.build_flags or "; ".join(
        ["--release --features frame-profiler"] * bool(builds)
        + ["--release --no-default-features --example perf_core"] * bool(cores))
    unknown = [name for name in args.scenarios if name not in SCENARIOS]
    if unknown:
        parser.error(f"unknown scenario {unknown[0]}: one of {', '.join(SCENARIOS)}")
    args.laps, args.scroll_seconds = (1, 4) if args.quick else (6, 60)
    args.idle_settle, args.idle_seconds = (2, 4) if args.quick else (30, 120)
    args.cycles = 3 if args.quick else 30
    args.xvfb = LINUX and bool(builds) and not args.desktop
    if args.xvfb:
        found = sorted(pathlib.Path("/usr/share/vulkan/icd.d").glob("lvp_icd*.json"))
        if not found:
            raise SystemExit("a virtual screen needs Mesa's software Vulkan (mesa-vulkan-drivers)")
        os.environ["VK_ICD_FILENAMES"] = str(found[0])
    args.software = "lvp" in os.environ.get("VK_ICD_FILENAMES", "")
    if args.request_log:
        args.request_log = args.request_log.resolve()
    for option, needed, given in (
            ("--build", set(args.scenarios) & set(APP_SCENARIOS), builds),
            ("--core", set(args.scenarios) & set(trace_report.CORE), cores)):
        if needed and not given:
            parser.error(f"{', '.join(sorted(needed))} need {option}")
    if not args.scenarios or (builds and cores and list(builds) != list(cores)):
        parser.error("give --build, --core or both, with the same names in the same order")
    guard_profile(builds, args.scenarios)
    runs = {name: args.runs or (2 if args.quick else RUNS.get(name, 5)) for name in args.scenarios}
    args.out.mkdir(parents=True)
    environment = describe(args, builds, cores, runs)
    (args.out / "environment.json").write_text(json.dumps(environment, indent=2) + "\n")
    with tempfile.TemporaryDirectory(prefix="oxi-perf-", ignore_cleanup_errors=True) as work, display(args):
        record(Bench(args, pathlib.Path(work)), builds, cores, runs, args.out)
    text, complete = trace_report.show(args.out)
    print(text)
    return 0 if complete else 1


if __name__ == "__main__":
    sys.exit(main())
