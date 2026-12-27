#!/usr/bin/env python3
"""Runs Robot under a time limit, and leaves no program behind (#525): once a stuck test ran for 12.5 hours.

    guard.py COMMAND…       ROBOT_LIMIT=600   seconds for the whole run
                            ROBOT_GRACE=20    seconds Robot gets to write its log and stop what it started, before it is killed

Every test has a limit of its own too, in suites/__init__.robot. This one is for what that does not reach: a suite's
setup, or Robot itself. Whatever the run started and is still there at its end is stopped, also when all went well.
Ends as the command did, or with 124 when the time was up, as timeout(1) does.

It is a listener of Robot too (--listener guard.py), to know which test ran when the time was up."""
import ctypes
import os
import signal
import subprocess
import sys
import time

ROBOT_LISTENER_API_VERSION = 3


def _now(what):
    if path := os.environ.get("ROBOT_NOW"):
        with open(path, "w", encoding="utf-8") as f:
            f.write(what)


def start_suite(suite, result):
    _now(f'the suite "{suite.name}", outside its tests')


def start_test(test, result):
    _now(f'the test "{test.name}" of {test.parent.name}')


def end_test(test, result):
    _now(f'the suite "{test.parent.name}", after the test "{test.name}"')


class Stopped(Exception):
    pass


def _processes():
    """pid: (parent, session, name) of all that run; empty where there is no /proc."""
    found = {}
    for pid in filter(str.isdigit, os.listdir("/proc") if os.path.isdir("/proc") else []):
        try:
            with open(f"/proc/{pid}/stat", encoding="utf-8", errors="replace") as f:
                name, rest = f.read().split("(", 1)[1].rsplit(")", 1)
        except OSError:
            continue  # gone meanwhile
        state, parent, _, session = rest.split()[:4]
        if state != "Z":
            found[int(pid)] = (int(parent), int(session), name)
    return found


def _left(session):
    """What the run started and still runs: all below this process, and all of Robot's session."""
    all_, mine, more = _processes(), {}, True
    while more:
        more = {p: name for p, (parent, s, name) in all_.items()
                if p not in mine and p != os.getpid() and (s == session or parent == os.getpid() or parent in mine)}
        mine.update(more)
    return mine


def _signal(pids, sig):
    for pid in pids:
        try:
            os.kill(pid, sig)
        except ProcessLookupError:
            pass


def _clean(session):
    """Stop what is left, first kindly; its names."""
    names = {}
    for sig, wait in ((signal.SIGTERM, 3), (signal.SIGKILL, 3)):
        until = time.monotonic() + wait
        while left := _left(session):
            if new := {p: n for p, n in left.items() if (p, sig) not in names}:
                names.update({(p, sig): n for p, n in new.items()})
                _signal(new, sig)
            if time.monotonic() > until:
                break
            time.sleep(0.05)
        else:
            break
    if not os.path.isdir("/proc"):
        try:
            os.killpg(session, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
    return sorted({p: n for (p, _), n in names.items()}.items())


def _say(text):
    print(f"\n*** {text}", file=sys.stderr, flush=True)


def main(command):
    limit, grace = float(os.environ.get("ROBOT_LIMIT", 3600)), float(os.environ.get("ROBOT_GRACE", 20))
    if sys.platform == "linux":
        # a program whose parent ends becomes this one's child, so that it is found though it left Robot's session
        PR_SET_CHILD_SUBREAPER = 36
        ctypes.CDLL(None).prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0)

    def stopped(number, _):
        raise Stopped(number)
    for s in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(s, stopped)

    now = os.environ["ROBOT_NOW"] = os.path.join(os.environ.get("TMPDIR", "/tmp"), f"robot-now-{os.getpid()}")
    robot, code = None, None
    try:
        robot = subprocess.Popen(command, start_new_session=True)
        code = robot.wait(limit)
    except (Stopped, subprocess.TimeoutExpired) as e:
        # the first signal is the one that counts; from here on this has an end of its own
        for s in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
            signal.signal(s, signal.SIG_IGN)
        try:
            with open(now, encoding="utf-8") as f:
                where = f.read()
        except OSError:
            where = "Robot's start"
        if isinstance(e, Stopped):
            code, why = 128 + e.args[0], f"Stopped from outside ({signal.Signals(e.args[0]).name})"
        else:
            code, why = 124, f"TIMEOUT: the Robot run is stopped after {limit:g} s"
        _say(f"{why}, in {where}")
        if robot:
            robot.terminate()  # Robot then fails the test, runs the teardowns and writes its log
            try:
                robot.wait(grace)
            except subprocess.TimeoutExpired:
                _say(f"Robot did not stop by itself in {grace:g} s: killed, so log.html is missing; output.xml has what came before")
                robot.kill()
                robot.wait()
    finally:
        for s in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
            signal.signal(s, signal.SIG_IGN)
        if robot and (left := _clean(robot.pid)):
            _say("Still running after the tests, and stopped: " + ", ".join(f"{n} ({p})" for p, n in left))
        if os.path.exists(now):
            os.remove(now)
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
