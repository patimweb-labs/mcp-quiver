# Status

**Deutsch:** [status.de.md](status.de.md)

What works today and what does not yet. The complete, continuously updated list
of known gaps and deliberate cheats is in [offen.md](offen.md) (German).

## Works and is tested

- **Server, administration and client end to end** — setup, sign-in, library,
  sets, groups, device sync, the MCP endpoint, running stdio and remote tools,
  per-device switches, export/import, protocol.
- **Entra ID optionally** — certificate or secret, groups from the token,
  hourly refresh, certificate rotation without downtime. Without Entra the
  one-time-code path is fully usable.
- **Vault key in the system key store** on macOS, Windows and Linux, with
  automatic migration of older vaults.
- **One test run over the whole workspace** (`cargo test --workspace`) on
  macOS, Windows and Linux in CI, plus browser checks against the real server
  and UI tests that draw every page at three sizes and in both screenshot
  themes.
- **Packages for macOS, Windows and Linux** from the same scripts the CI runs;
  `SHA256SUMS` and provenance attestations per release.
- **A container that is checked**: no shell, read-only, no capabilities, and a
  script that starts it exactly like that.

## Not there yet

- **Linux packages have no field test.** `.deb`, `.rpm` and AppImage are built
  and tested in CI, but have not run on real desktops yet.
- **No Flatpak, no mobile apps, no WASM runtime.** The data model has room for
  WASM; it is not implemented.
- **Agent permissions apply per entry.** Only client-launched apps have
  individual tool permissions within an entry.
- **No protocol export** — the JSONL files can be read by hand.
- **Some agent snippets are untested.** The texts for OpenCode, GitHub Copilot
  and the header form of Hermes come from their documentation, not from a run
  against the CLI; pi, Claude Code and the session form of Hermes are checked.
- **Server messages keep their original language.** The admin interface itself
  supports German and English.

## Decisions, not gaps

- **No central execution.** The server never runs a tool ([SPEC.md](../SPEC.md)
  §2).
- **Package signatures.** Depending on signing status, Gatekeeper and SmartScreen may show a warning. See
  [release.md](release.md#what-unsigned-means).
- **The tools are a separate project**
  ([quiver-tools](https://github.com/patimweb-labs/quiver-tools)); this
  repository ships server, client, admin and the library format.
