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
| [ovcp/OVCP.md](ovcp/OVCP.md) | OVCP, the protocol: every command and event, as it is on main |
| [ovcp/README.md](ovcp/README.md) | OV DJ Engine: its setup, its files, and the index of its pages |
| [requirements/](requirements/README.md) | What OV DJ must do, and the tests that check it |
| [docs/gui-guide.md](docs/gui-guide.md) | How the screens look and behave |
| [docs/acceptance-test.md](docs/acceptance-test.md) | What is tried by hand |

**A change to OVCP** (a command, an event, a key in the state, a refusal's code) changes [the reference](ovcp/OVCP.md) in the same pull request: in its one
place, not beside it. What is only proposed is an issue, and is never written there.
