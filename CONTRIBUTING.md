# Working on OV DJ

For people and for AI sessions alike.

## Before you change something

1. **Read [the decisions](docs/decisions/README.md)** before you change the architecture, the protocol, or what belongs to the engine and what to a
   screen. [The architecture](docs/architecture/README.md) shows how the parts fit together.
2. **Do not change an accepted decision** without a new ADR that supersedes it, accepted by the owner. If an issue goes against one, say so on the
   issue and wait.
3. **An issue has acceptance criteria before the work starts.** If it has none, write them on the issue first. They say when it is done.

## Where things are written

| | |
|---|---|
| [docs/where-to-start.md](docs/where-to-start.md) | Common tasks, the files that each touches, and its tests |
| [docs/decisions/](docs/decisions/README.md) | Why it is as it is |
| [docs/architecture/](docs/architecture/README.md) | The parts, the layers and the loops |
| [ovcp/OVCP.md](ovcp/OVCP.md) | OVCP, the protocol: every command and event, as it is on main |
| [ovcp/README.md](ovcp/README.md) | OV DJ Engine: its setup, its files, and the index of its pages |
| [requirements/](requirements/README.md) | What OV DJ must do, and the tests that check it |
| [docs/gui-guide.md](docs/gui-guide.md) | How the screens look and behave |
| [docs/names.md](docs/names.md) | What everything is called, in English and Swedish. A new name is put there in the same pull request |
| [docs/acceptance-test.md](docs/acceptance-test.md) | What is tried by hand |

**A change to OVCP** (a command, an event, a key in the state, a refusal's code) changes [the reference](ovcp/OVCP.md) in the same pull request: in its one
place, not beside it. What is only proposed is an issue, and is never written there.

## Check before you push

The independent reviews of 2027-01-01 found about 50 faults, and most were one of these. Go through the list for what you changed. The
independent reviewer uses it too.

1. **A connection lost in the middle:** nothing goes on waiting for an answer that never comes, and Stop now pressed again stops what plays by
   then ([#874](https://github.com/fa1k3n/ovdj/issues/874), [#880](https://github.com/fa1k3n/ovdj/issues/880)).
2. **A press that is held, doubled or interrupted:** a key that repeats, a double tap, another button pressed meanwhile, a Stream Deck pulled out
   ([#885](https://github.com/fa1k3n/ovdj/issues/885), [#873](https://github.com/fa1k3n/ovdj/issues/873)).
3. **The right item:** a value typed for one song, or a press on one row, never lands on another when the choice or the list changes
   ([#882](https://github.com/fa1k3n/ovdj/issues/882), [#884](https://github.com/fa1k3n/ovdj/issues/884)).
4. **A rule holds everywhere:** a check or a change in one command is also in the others that do the same, in Engine and in both apps
   ([#856](https://github.com/fa1k3n/ovdj/issues/856), [#859](https://github.com/fa1k3n/ovdj/issues/859)).
5. **Who may do it is asked first,** before any answer is given, also one that is remembered ([#855](https://github.com/fa1k3n/ovdj/issues/855)).
6. **No secret is shown:** not in the log, the OVCP terminal or an error that quotes its line
   ([#868](https://github.com/fa1k3n/ovdj/issues/868), [#878](https://github.com/fa1k3n/ovdj/issues/878)).
7. **Everything from outside has a limit:** size, number and time, for the network, a file and a Lua script
   ([#863](https://github.com/fa1k3n/ovdj/issues/863), [#864](https://github.com/fa1k3n/ovdj/issues/864)).
8. **A mistake in a setting never stops the music:** it is found at the start, and told with its line
   ([#862](https://github.com/fa1k3n/ovdj/issues/862), [#867](https://github.com/fa1k3n/ovdj/issues/867)).
9. **What fails gets going again:** a browser, a site or a login that goes away leaves nothing that waits for ever, and a restart keeps what was
   chosen ([#871](https://github.com/fa1k3n/ovdj/issues/871), [#866](https://github.com/fa1k3n/ovdj/issues/866)).
10. **The test fails without the change.** Take the change away and run it once
    ([the review of #899](https://github.com/fa1k3n/ovdj/pull/899)).
11. **Nothing new grows `ovcp/src/core.rs`, `ovcp/src/hub.rs` or `clients/ovcp-web/app.js`:** new code goes in a module of its own, until they are
    split ([#933](https://github.com/fa1k3n/ovdj/issues/933)).

## What CI tests

| | When | What |
|---|---|---|
| **The smoke test** (`.github/workflows/ci.yml`) | every push to a pull request, and main. A pull request waits for it: under 5 minutes | rustfmt and clippy, the Rust tests with all features, OV DJ Web in a browser, that OV DJ Desktop starts with every page, shellcheck, what the requirements point at |
| **The full run** (`full.yml`) | every night, before anything is built. On a pull request that changes OVCP, who gets in, the box, the crates or CI itself, or has the label **full run**; it does not wait for it | the smoke test, and: aarch64, each feature alone, Desktop's unit tests and Robot suites, Windows, the kit, ten minutes of `bench/hardening/fuzz.py`, known vulnerabilities, the requirements' pages. As information: coverage, qmllint, types in the web screen |
| **The nightly build** (`nightly.yml`) | every night with new commits | the full run first. Where that is red nothing is built, and an issue says so |

**So a fault that the smoke test does not see can reach main,** and the night finds it. Run what your change touches before you push, such as the Robot suites of the page you changed, or ask for the full run:

    gh pr edit NUMBER --add-label "full run"
    gh workflow run full.yml --ref BRANCH
