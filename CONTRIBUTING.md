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
| [docs/decisions/](docs/decisions/README.md) | Why it is as it is |
| [docs/architecture/](docs/architecture/README.md) | The parts, the layers and the loops |
| [ovcp/README.md](ovcp/README.md) | OVCP, the protocol, and OV DJ Engine |
| [requirements/](requirements/README.md) | What OV DJ must do, and the tests that check it |
| [docs/gui-guide.md](docs/gui-guide.md) | How the screens look and behave |
| [docs/acceptance-test.md](docs/acceptance-test.md) | What is tried by hand |

## What CI tests

| | When | What |
|---|---|---|
| **The smoke test** (`.github/workflows/ci.yml`) | every push to a pull request, and main. A pull request waits for it: under 5 minutes | rustfmt and clippy, the Rust tests with all features, OV DJ Web in a browser, that OV DJ Desktop starts with every page, shellcheck, what the requirements point at |
| **The full run** (`full.yml`) | every night, before anything is built. On a pull request that changes OVCP, who gets in, the box, the crates or CI itself, or has the label **full run**; it does not wait for it | the smoke test, and: aarch64, each feature alone, Desktop's unit tests and Robot suites, Windows, the kit, ten minutes of `bench/hardening/fuzz.py`, known vulnerabilities, the requirements' pages. As information: coverage, qmllint, types in the web screen |
| **The nightly build** (`nightly.yml`) | every night with new commits | the full run first. Where that is red nothing is built, and an issue says so |

**So a fault that the smoke test does not see can reach main,** and the night finds it. Run what your change touches before you push, such as the Robot suites of the page you changed, or ask for the full run:

    gh pr edit NUMBER --add-label "full run"
    gh workflow run full.yml --ref BRANCH
