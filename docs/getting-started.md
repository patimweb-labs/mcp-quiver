# Getting started

**Deutsch:** [getting-started.de.md](getting-started.de.md)

From an empty server to an agent that uses its first tool. Installing server
and client: [installation.md](installation.md).

1. **Set up the server.** Start the container, open the base URL and create the
   one root user with the one-time code from the log. The setup window closes
   after 15 minutes; afterwards a new password is set with:

   ```bash
   read -rsp 'New password: ' P; echo; printf '%s\n' "$P" | \
     docker exec -i quiver quiver-server root-setzen <e-mail> --stdin; unset P
   ```

   Always `--stdin` and `docker exec -i` (no `-t`): the image has no `stty`, so
   the binary cannot hide the input and stops instead of reading the password
   while it is visible. Details: [betrieb.md](betrieb.md#first-setup).
2. **Connect Entra ID (optional).** Register an app, add
   `<base URL>/auth/callback`, upload the certificate that
   `quiver-server entra-schluessel` prints, and start the server with tenant and
   client id. Full guide with the Azure CLI: [entra.md](entra.md). Without
   Entra, devices are paired with one-time codes from the admin interface — or
   with an approval request: the client shows a short code, the admin confirms
   it under *Devices → Requests* ([api.md](api.md#device-sign-in-by-approval-v2-only)).
3. **Fill the library and assign it.** Under *Library* create an entry or
   import a `server.json`; bundle entries into a *Set*; under *Groups* assign
   the set to a group. With Entra, groups appear after their first member signs
   in — with no sets, so nothing is granted by accident.
4. **Connect the client.** Install the package, open the window, enter the
   server address and sign in. With Entra the browser opens; without it, enter
   the one-time code from the admin interface or choose *Ask the admin to
   approve*, show the code and wait. The device is confirmed in the browser.
5. **Attach an agent.** Under *Agents* choose *Pair agent*, pick the kind and
   paste the snippet into the agent's configuration. The endpoint stays
   `http://127.0.0.1:8741/mcp`; the token belongs to this agent and can be
   replaced at any time.

What the client does in detail — sign-in, tray, connections, setup, export,
protocol: [client.md](client.md). Who may do what in the administration:
[roles.md](roles.md).
