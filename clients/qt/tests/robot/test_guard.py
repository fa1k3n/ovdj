"""A stuck Robot test, and a stuck run, end in time, say where, and leave no program behind (#525)."""
import json
import os
import random
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
MARK = f"3{os.getpid():07d}"  # what the programs started here sleep, to know them by


def five_free_ports():
    """The first of five ports in a row that nobody has. Below 12000, where the suites' own begin (CMakeLists.txt): they run beside this test.
    Anywhere there, as another checkout may run this test at the same moment."""
    def free(port):
        with socket.socket() as s:
            try:
                s.bind(("127.0.0.1", port))
            except OSError:
                return False
        return True
    return next(first for first in random.sample(range(11000, 11996, 5), 200) if all(free(first + i) for i in range(5)))


LIBRARY = f'''
import signal, subprocess, time
def start_a_program():
    subprocess.Popen(["sleep", "{MARK}"])
def start_a_program_of_its_own():
    # it leaves Robot's session, and its parent ends
    subprocess.run(["sh", "-c", "sleep {MARK} &"], start_new_session=True)
def spin():
    while True:
        pass
def spin_and_hear_nothing():
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    spin()
'''


def left():
    found = []
    for f in Path("/proc").glob("[0-9]*/cmdline"):
        try:
            if f.read_bytes() == f"sleep\0{MARK}\0".encode():
                found.append(f.parent.name)
        except OSError:
            pass  # gone meanwhile
    return found


class Guard(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir, True)
        (self.dir / "suites").mkdir()
        shutil.copy(HERE / "suites/__init__.robot", self.dir / "suites")
        (self.dir / "Stuck.py").write_text(LIBRARY)

    def start(self, suite, **env):
        (self.dir / "suites/01_stuck.robot").write_text(f"*** Settings ***\nLibrary    {self.dir}/Stuck.py\n{suite}")
        return subprocess.Popen([HERE / "run.sh", "--outputdir", self.dir / "out"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                env={**os.environ, "ROBOT_SUITES": str(self.dir / "suites"), **env})

    def run_it(self, suite, **env):
        began = time.monotonic()
        p = self.start(suite, **env)
        try:
            said = p.communicate(timeout=60)[0]
        finally:
            p.kill()
        self.took = time.monotonic() - began
        self.assertEqual(left(), [], said)
        return p.returncode, said

    def test_a_stuck_test_fails_and_the_suite_goes_on(self):
        for stuck in ("Sleep    1 hour", "Spin"):
            code, said = self.run_it(f"*** Test Cases ***\nStuck\n    [Timeout]    1s\n    Start A Program\n    {stuck}\nNext\n    No Operation\n")
            self.assertEqual(code, 1, said)
            self.assertIn("Test timeout 1 second exceeded.", said)
            self.assertIn("2 tests, 1 passed, 1 failed", said)
            self.assertIn("Still running after the tests, and stopped: sleep", said)
            self.assertLess(self.took, 20)

    def test_every_test_has_a_limit(self):
        code, said = self.run_it("*** Test Cases ***\nQuick\n    No Operation\n")
        self.assertEqual(code, 0, said)
        self.assertNotIn("***", said)
        self.assertIn('<timeout value="2 minutes"/>', (self.dir / "out/output.xml").read_text())

    def test_a_stuck_run_is_stopped_says_where_and_keeps_its_log(self):
        code, said = self.run_it("Suite Setup    Spin\nSuite Teardown    Log    put away\n*** Test Cases ***\nNever\n    No Operation\n", ROBOT_LIMIT="3")
        self.assertEqual(code, 124, said)
        self.assertIn('TIMEOUT: the Robot run is stopped after 3 s, in the suite "01 Stuck", outside its tests', said)
        self.assertIn("put away", (self.dir / "out/output.xml").read_text())
        self.assertTrue((self.dir / "out/log.html").exists())

    def test_one_that_hears_nothing_is_killed_with_all_it_started(self):
        code, said = self.run_it("*** Test Cases ***\nDeaf\n    Start A Program\n    Start A Program Of Its Own\n    Spin And Hear Nothing\n", ROBOT_LIMIT="3", ROBOT_GRACE="1")
        self.assertEqual(code, 124, said)
        self.assertIn('in the test "Deaf" of 01 Stuck', said)
        self.assertIn("Robot did not stop by itself in 1 s: killed", said)

    def test_stopped_from_outside_it_leaves_nothing_either(self):
        p = self.start("*** Test Cases ***\nLong\n    Start A Program\n    Sleep    1 hour\n")
        self.addCleanup(p.kill)
        until = time.monotonic() + 20
        while not left() and time.monotonic() < until:
            time.sleep(0.1)
        self.assertNotEqual(left(), [])
        p.send_signal(signal.SIGTERM)
        said = p.communicate(timeout=40)[0]
        self.assertEqual(p.returncode, 128 + signal.SIGTERM, said)
        self.assertEqual(left(), [], said)


class Library(unittest.TestCase):
    def test_an_answer_that_comes_too_late_is_not_the_next_questions(self):
        import OvdjDesktop as module
        desk = module.OvdjDesktop.__new__(module.OvdjDesktop)
        server = socket.create_server(("127.0.0.1", 0))
        self.addCleanup(server.close)

        def answer(conn):
            with conn, conn.makefile("rw") as f:
                for line in f:
                    q = json.loads(line)
                    time.sleep(q.get("wait", 0))
                    try:
                        f.write(json.dumps({"ok": True, "to": q["op"]}) + "\n")
                        f.flush()
                    except OSError:
                        return

        def serve():
            while True:
                try:
                    threading.Thread(target=answer, args=(server.accept()[0],), daemon=True).start()
                except OSError:
                    return
        threading.Thread(target=serve, daemon=True).start()
        desk.client, desk.conn, desk.auto_port = object(), None, server.getsockname()[1]
        self.assertEqual(desk._call("first")["to"], "first")

        class TimeIsUp(Exception):
            pass

        def up(*_):
            raise TimeIsUp
        signal.signal(signal.SIGALRM, up)
        signal.setitimer(signal.ITIMER_REAL, 0.2)
        with self.assertRaises(TimeIsUp):
            desk._call("slow", wait=0.6)
        time.sleep(0.6)
        self.assertEqual(desk._call("second")["to"], "second")

    def test_the_ports_never_run_out_while_one_is_free(self):
        import OvdjDesktop as module
        ports, given = module._PORTS, module._given
        self.addCleanup(lambda: (setattr(module, "_PORTS", ports), setattr(module, "_given", given)))
        first = five_free_ports()
        module._PORTS, module._given = (first, first + 5), {}
        got = [module._free_port() for _ in range(12)]
        self.assertTrue(all(len(set(got[i:i + 5])) == 5 for i in range(8)), got)
        taken = [socket.socket() for _ in range(5)]
        for i, s in enumerate(taken):
            s.bind(("127.0.0.1", first + i))
        try:
            with self.assertRaisesRegex(AssertionError, f"No free port from {first} to {first + 4}"):
                module._free_port()
        finally:
            for s in taken:
                s.close()


if __name__ == "__main__":
    unittest.main()
