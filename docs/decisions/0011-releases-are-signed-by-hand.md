# 0011: The owner signs releases by hand, and CI signs nightly builds

- **Status:** accepted
- **Date:** 2026-12-27
- **Related issues:** #490

## Context

A portable kit takes updates that are signed. If GitHub had the key of the releases, whoever got into the repository could send an update to every venue.

## Decision

- **Releases** are signed by the owner, by hand, on the owner's own computer. The release key is kept offline. CI never has it.
- **Nightly builds** are signed by CI with a separate key, a GitHub secret.
- A kit takes releases only, unless it was set to follow nightly builds. The nightly key can never make a release.

## Consequences

- No workflow, script or session may ask for the release key, or put it at GitHub.
- A release takes a person with the key: see [the steps](../release.md).
- If the release key is lost, kits can no longer be updated and need new cards. Hence a second copy, kept somewhere else.
- **As of 2026-12-28:** the kit tells the two keys apart, but the keys are not made and CI does not sign yet.

## Where it is in the code

`packaging/release.py`, `packaging/kit/image/files/usr/libexec/ovdj/ovdj-update`, and [Making a release](../release.md).
