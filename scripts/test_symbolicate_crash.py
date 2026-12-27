"""Offline unit tests for scripts/symbolicate-crash.py (run: python3 -m unittest discover -s scripts -p 'test_symbolicate_crash.py')."""
import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("symbolicate_crash", os.path.join(HERE, "symbolicate-crash.py"))
sc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sc)

LINUX_NATIVE = """\
Oxiplane closed because of a native crash.
signal: SIGSEGV (11)
fault address: 0x10

backtrace:
/opt/oxi/oxi(+0x900)[0x5600000900]
/lib/x86_64-linux-gnu/libc.so.6(+0x45330)[0x7f0000045330]
/opt/oxi/oxi(+0x500)[0x5600000500]
/opt/oxi/oxi(+0x700)[0x5600000700]
/lib/x86_64-linux-gnu/libc.so.6(__libc_start_main+0x8b)[0x7f000002a28b]

end of report
"""
WINDOWS_NATIVE = """\
Oxiplane closed because of a native crash.
exception code: 0xc0000005

backtrace:
0   oxi.exe+0x500 (0x7ff600000500)
1   oxi.exe+0x700 (0x7ff600000700)
2   KERNEL32.DLL+0x17374 (0x7ffa00017374)

end of report
"""
PANIC = """\
Oxiplane 0.1.0 panicked.
location: src/a.rs:1:2

offsets:
0   oxi+0x500
1   oxi-webview+0x700
2   libc.so.6+0x2a1ca
"""


class Frames(unittest.TestCase):
    def found(self, report):
        return [frame for frame in sc.frames(report) if frame]

    def test_the_faulting_instruction_is_looked_up_as_it_is(self):
        # 0x500 can be a function's first byte: one back is another function.
        self.assertEqual(self.found(LINUX_NATIVE), [("oxi", 0x8FF), ("oxi", 0x500), ("oxi", 0x6FF)])
        self.assertEqual(self.found(WINDOWS_NATIVE), [("oxi", 0x500), ("oxi", 0x6FF)])

    def test_a_panic_has_only_return_addresses(self):
        self.assertEqual(self.found(PANIC), [("oxi", 0x4FF), ("oxi-webview", 0x6FF)])

    def test_other_text_is_not_a_frame(self):
        self.assertEqual(self.found("message: oxi+plane 0x10\nfoxi+0x10\n"), [])

    def test_unknown_places_are_dropped_and_real_ones_kept(self):
        self.assertEqual(sc.NO_LINE.sub("", "a::b at ??:0:0 < c at oxi.7a8b-cgu.0:0:0"), "a::b < c")
        self.assertEqual(sc.NO_LINE.sub("", "a::b at /x/y.rs:3:4"), "a::b at /x/y.rs:3:4")


if __name__ == "__main__":
    unittest.main()
