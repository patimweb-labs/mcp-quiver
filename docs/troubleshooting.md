# Troubleshooting

**Deutsch:** [troubleshooting.de.md](troubleshooting.de.md)

The most common symptoms. More on the client side:
[client.md](client.md#troubleshooting); more on the server side:
[betrieb.md](betrieb.md#troubleshooting).

| Symptom | Cause and remedy |
| --- | --- |
| `421` on every page | The `Host` header and the server's public URL differ. Open exactly that address; `localhost` ≠ `127.0.0.1`. Behind a proxy, pass `Host` through. |
| The server does not start | The base URL is not `https` and not loopback, Entra is only half configured, or both secret and key are present. The log names the reason. |
| The setup page says the window is closed | The first 15 minutes are over: `docker restart quiver`, reload. The code is in the log of **this** start. |
| Gatekeeper or SmartScreen blocks the client | The package is unsigned. macOS: right click → *Open*. Windows: *More information → Run anyway*. |
| macOS asks for the keychain after an update | The client reads its vault key from the keychain; the package is unsigned, so macOS asks once per version. Choose *Always Allow*. |
| A device gets no tools | The group has no set, the set is empty, or the entry is inactive. Also check that the user is a direct member of the Entra group. |
| The client cannot reach the server | Check that the server name resolves on the device (VPN, split DNS); the client shows the server as unreachable. |
| The client says "sign in again" | The device token is too old, unused for 60 days, or the device was removed. Settings stay. |
| An agent sees no tools | It must be paired and use its token at `http://127.0.0.1:8741/mcp`; the entry must not be switched off on this device. |
| Entra error `AADSTS…` | See the table in [entra.md](entra.md#when-it-gets-stuck). |
