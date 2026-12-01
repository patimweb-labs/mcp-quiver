# Security and data

**Deutsch:** [security.de.md](security.de.md)

Where data lives, what leaves the device and what the server never sees. Every
hardening value of the server is in [haertung.md](haertung.md) (German).

- **The server runs no tools.** It stores the library, the assignment and the
  users. It never sees a tool password, a tool token or a tool call.
- **Credentials live on the device.** The client keeps them in an encrypted
  vault file (`XChaCha20-Poly1305`, folder `0700`, files `0600`); the key for it
  does **not** lie next to it but in the system key store (macOS Keychain,
  Windows Credential Manager, Linux Secret Service), asked for by the client
  only ([ADR 0006](adr/0006-hauptschluessel-im-schluesselspeicher.md)). When a
  tool starts it receives its own key derived from that one; the client's vault
  stays unreadable for it. This protects against accidental reading — `cat`,
  `grep`, a backup of the files, an agent. It is **not** a defence against
  malware running as the same user: it can query the key store just as well.
  Where there is no system store, the client falls back to a file in the profile
  and says so in the window ("protected as a file only").
- **Agents see tools, not credentials.** Each agent gets its own token for the
  local endpoint. It never receives a tool password or a Microsoft token; the
  client adds those when it starts or calls the tool.
- **Sign-in happens in the client and the browser.** The client never talks to
  Microsoft; the server does. The admin session lives in an HttpOnly cookie,
  changing requests carry a CSRF header and are checked against the base URL.
- **The protocol stays local.** Every call is logged as JSONL in the client
  profile, deleted after 7 days and capped at 50 MB. Secret keys and every
  vault value are masked before a line is written. The server receives no calls
  and no counters.
- **The server is small on purpose.** Distroless, read-only file system,
  `cap-drop=ALL`, `no-new-privileges`, memory and PID limits. The `Host` header
  must match the base URL, CSP without inline, HSTS on https, body and time
  limits, throttled sign-in, an audit trail that keeps 180 days.
- **Programs come from the server, their origin from the release.** The
  desired state only says *which* bytes the server wants; the client checks
  where they come from against the official release on GitHub (per tools
  version: `PROGRAMME.json`, older versions via `SHA256SUMS` and the archive).
  It runs a distributed program only if `(name, system, arch, sha256)` is in
  that list — or if the user confirms exactly that checksum in the window
  ("not part of the official release", with name, version, the first 16
  characters and a confirmation). Foreign commands (`npx`, `uvx`, `docker`,
  fixed paths, sign-in and setup commands) run only after one confirmation per
  fingerprint of program, arguments and variable names. Nothing is waved
  through: if GitHub cannot be reached, already verified programs keep running
  and new ones wait. Honest limits: no signature — whoever controls the GitHub
  repository *and* the server can align both.
- **The client talks to GitHub — and to nothing else.** For the release list
  and the checksum of an update package only: `https`, redirects only to the
  GitHub delivery hosts, size and time limits, no device token and no other
  header. Everything else goes through its own server: the server asks the
  GitHub releases at most every six hours, with jitter, without an identifier
  and without payload, and the operator can switch that off
  ([betrieb.md](betrieb.md)). The client shows a quiet hint with the operator's
  text and a link to the changes — and, when a package for its installation
  exists, offers to install it: from the server, checked against `SHA256SUMS`
  (by the server *and* directly by the client), self-tested, swapped, with the
  profile untouched. Device management (Intune) can take that over or leave
  only the hint — [intune.md](intune.md). No analytics, no call home.
- **The server talks to Microsoft only when Entra is configured.**

## The open approval endpoint

Without Entra a device may ask for a sign-in that an admin approves
([api.md](api.md#device-sign-in-by-approval-v2-only)). The request path is
**open** — a device that is not yet bound has no token — so it is fenced in:

- **Throttle per IP**: the first 30 requests are free, then the wait grows
  (same curve as the sign-in start). A stranger cannot flood the admin UI from
  one address.
- **At most 50 open requests** in total. Beyond that the server answers `429`
  and writes a line into the audit trail (no device is bound, nothing changes).
- **Ten minutes per request**; expired rows are removed on the next request.
  A poll with an unknown token answers `expired` — the same answer as an
  expired one, so a token cannot be probed.
- **Length limits on every field** (device name ≤ 80 characters without control
  characters, client version ≤ 64, `system`/`arch` from the known lists). The
  admin UI renders all of them as text, never as markup.
- **The `pollToken` is the secret**, 32 random bytes; only its SHA-256 is stored.
  It is delivered **once**: with the first `approved` answer the request is
  consumed, the device token is created, and every later poll with the same
  token answers `expired`. The poll interval is five seconds (`slowDown` with
  `retryAfter` otherwise), and a poll is one database transaction — two racing
  polls cannot both receive a token.
- **The `userCode` is not a secret.** Eight characters from an alphabet without
  `0/O/1/I`, unique among the open requests, only meant for a human to compare.
  Anyone who knows it still cannot approve anything; that needs an admin session
  with the `manage` right, `Origin`, `X-CSRF` and the audit trail — the same
  rights as `/admin/codes`.
- **The audit trail** names code, device name, IP and result for every approval
  and rejection (and the `429` above). The `pollToken` never appears in the
  trail, in a log line or in an answer to an agent.

## Server data

The data folder holds `quiver.db` (with WAL and SHM), the key `schluessel` for
encrypted refresh tokens, optional Entra key material and the backups. Back up
the volume; keep `schluessel` **separate** from the database, because together
they are a credential. Before a migration the server writes a backup and checks
the integrity of database and backup; the last three backups stay in the data
folder. Details: [betrieb.md](betrieb.md#backup).
