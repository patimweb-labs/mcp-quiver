"""Ein lokaler Fake-Graph und Fake-Blob-Speicher für die Tests.

Kein echter Dienst, kein Mandant, keine Zugangsdaten: ein `http.server` in
einem Thread beantwortet genau die Aufrufe, die `hochladen.py` macht —
Anmeldung, App lesen und patchen, `contentVersions`, `files`, `commit`,
`renewUpload`, die Blöcke im Blob-Speicher und die Dateien der GitHub-Release.

Alles Aufgerufene wird mitgeschrieben (`requests`), damit ein Test belegen
kann, **dass** und **was** geschrieben wurde.
"""

from __future__ import annotations

import base64
import hashlib
import json
import re
import threading
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

SAS_SECRET = "sig=GEHEIM-1234"
TENANT = "00000000-0000-0000-0000-000000000001"
TOKEN = "fake-token-1234"

# So muss ein föderiertes Token angekündigt werden; "abgelaufen" lehnt der
# Fake ab und liefert eine lange Entra-Meldung mit Kennungen.
ASSERTION_TYPE = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"
ASSERTION_EXPIRED = "abgelaufen"

APP_MSI = "11111111-1111-1111-1111-111111111111"
APP_DMG = "22222222-2222-2222-2222-222222222222"


class FakeIntune:
    """Zustand und Verhalten des Fakes."""

    def __init__(
        self,
        apps: dict[str, dict],
        assets: dict[str, bytes],
        *,
        checksums: str | None = None,
        commit_state: str = "commitFileSuccess",
        pending_polls: int = 1,
        files_ready_after: int = 0,
    ) -> None:
        self.apps = {k: dict(v) for k, v in apps.items()}
        self.assets = dict(assets)
        if checksums is None:
            zeilen = [f"{hashlib.sha256(inhalt).hexdigest()}  {name}" for name, inhalt in self.assets.items()]
            checksums = "\n".join(zeilen) + "\n"
        self.checksums = checksums
        self.commit_state = commit_state
        self.pending_polls = pending_polls
        self.files_ready_after = files_ready_after

        self.requests: list[dict] = []
        self.content_versions: list[str] = []
        self.files: dict[str, dict] = {}
        self.uploads: dict[str, dict] = {}
        self.patches: list[dict] = []
        self.commit_bodies: list[dict] = []
        self.renewals = 0
        self._zaehler = 0
        self._server: ThreadingHTTPServer | None = None
        self._thread: threading.Thread | None = None

    # ------------------------------------------------------------- Betrieb

    @property
    def base(self) -> str:
        assert self._server is not None, "Fake läuft nicht"
        host, port = self._server.server_address[:2]
        return f"http://{host}:{port}"

    def start(self) -> "FakeIntune":
        fake = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *args) -> None:  # keine Ausgabe im Test
                pass

            def do_GET(self) -> None:
                self._weiter("GET")

            def do_POST(self) -> None:
                self._weiter("POST")

            def do_PATCH(self) -> None:
                self._weiter("PATCH")

            def do_PUT(self) -> None:
                self._weiter("PUT")

            def _weiter(self, method: str) -> None:
                laenge = int(self.headers.get("Content-Length") or 0)
                rumpf = self.rfile.read(laenge) if laenge else b""
                status, antwort, ctype = fake.handle(
                    method, urllib.parse.urlsplit(self.path), rumpf, dict(self.headers)
                )
                if isinstance(antwort, (dict, list)):
                    daten = json.dumps(antwort).encode()
                    ctype = "application/json"
                elif isinstance(antwort, str):
                    daten = antwort.encode()
                else:
                    daten = antwort
                self.send_response(status)
                self.send_header("Content-Type", ctype or "application/octet-stream")
                self.send_header("Content-Length", str(len(daten)))
                self.end_headers()
                self.wfile.write(daten)

        self._server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self._server.fake = self  # type: ignore[attr-defined]
        self._thread = threading.Thread(target=self._server.serve_forever, daemon=True)
        self._thread.start()
        return self

    def stop(self) -> None:
        if self._server is not None:
            self._server.shutdown()
            self._server.server_close()
            self._server = None

    def __enter__(self) -> "FakeIntune":
        return self.start()

    def __exit__(self, *args) -> None:
        self.stop()

    # -------------------------------------------------------------- Routen

    def handle(self, method: str, teile, rumpf: bytes, kopf: dict) -> tuple[int, object, str | None]:
        pfad = teile.path
        self.requests.append(
            {
                "method": method,
                "path": pfad,
                "query": urllib.parse.parse_qs(teile.query),
                "authorization": kopf.get("Authorization") or kopf.get("authorization"),
                "body": rumpf,
            }
        )

        if method == "POST" and re.fullmatch(r"/login/[^/]+/oauth2/v2.0/token", pfad):
            return self._token(rumpf)

        if "/releases/download/" in pfad:
            return self._asset(pfad.rsplit("/", 1)[-1])

        if pfad.startswith("/blob/"):
            return self._blob(method, pfad.rsplit("/", 1)[-1], teile.query, rumpf)

        treffer = re.fullmatch(r"/beta/deviceAppManagement/mobileApps/([^/]+)", pfad)
        if treffer:
            return self._app(method, treffer.group(1), rumpf)

        treffer = re.fullmatch(
            r"/beta/deviceAppManagement/mobileApps/([^/]+)"
            r"/microsoft\.graph\.mobileLobApp/contentVersions",
            pfad,
        )
        if treffer and method == "POST":
            return self._content_version(treffer.group(1))

        treffer = re.fullmatch(
            r"/beta/deviceAppManagement/mobileApps/([^/]+)"
            r"/microsoft\.graph\.mobileLobApp/contentVersions/([^/]+)/files",
            pfad,
        )
        if treffer and method == "POST":
            return self._file_anlegen(treffer.group(1), treffer.group(2), rumpf)

        treffer = re.fullmatch(
            r"/beta/deviceAppManagement/mobileApps/([^/]+)"
            r"/microsoft\.graph\.mobileLobApp/contentVersions/([^/]+)/files/([^/]+)"
            r"(/commit|/renewUpload)?",
            pfad,
        )
        if treffer:
            app_id, cv, file_id, aktion = treffer.groups()
            if aktion == "/commit":
                return self._commit(file_id, rumpf)
            if aktion == "/renewUpload":
                return self._renew(file_id)
            return self._file(file_id)

        return 404, {"error": {"code": "unbekannt", "message": f"{method} {pfad}"}}, "application/json"

    # ------------------------------------------------------------ Endpunkte

    def _token(self, rumpf: bytes) -> tuple[int, object, str | None]:
        felder = dict(urllib.parse.parse_qsl(rumpf.decode()))
        if felder.get("grant_type") != "client_credentials":
            return 400, {"error": "unsupported_grant_type"}, "application/json"
        if felder.get("scope") != "https://graph.microsoft.com/.default":
            return 400, {"error": "invalid_scope"}, "application/json"

        assertion = felder.get("client_assertion")
        if assertion is not None:
            if felder.get("client_assertion_type") != ASSERTION_TYPE:
                return (
                    400,
                    {
                        "error": "invalid_client",
                        "error_description": "AADSTS700023: client_assertion_type fehlt oder ist falsch.",
                    },
                    "application/json",
                )
            if assertion == ASSERTION_EXPIRED:
                return (
                    400,
                    {
                        "error": "invalid_client",
                        "error_description": (
                            "AADSTS700024: Client assertion is not within its valid time range. "
                            + "Fülltext, damit die Kürzung greift. " * 40
                            + "Trace ID: 00000000-0000-0000-0000-0000000000aa "
                            "Correlation ID: 00000000-0000-0000-0000-0000000000bb "
                            "Timestamp: 2026-01-01 00:00:00Z"
                        ),
                    },
                    "application/json",
                )
            if "client_secret" in felder:
                # Entweder Föderation oder Secret — beides zugleich ist falsch.
                return (
                    400,
                    {"error": "invalid_request", "error_description": "AADSTS90014: zu viele Anmeldeweisen."},
                    "application/json",
                )
            return 200, {"token_type": "Bearer", "expires_in": 3600, "access_token": TOKEN}, "application/json"

        if felder.get("client_secret") == "falsch":
            return (
                400,
                {
                    "error": "invalid_client",
                    "error_description": "AADSTS7000215: Invalid client secret provided.",
                },
                "application/json",
            )
        if not felder.get("client_secret"):
            return (
                400,
                {"error": "invalid_client", "error_description": "AADSTS7000218: client_secret fehlt."},
                "application/json",
            )
        return 200, {"token_type": "Bearer", "expires_in": 3600, "access_token": TOKEN}, "application/json"

    def _asset(self, name: str) -> tuple[int, object, str | None]:
        if name == "SHA256SUMS":
            return 200, self.checksums, "text/plain; charset=utf-8"
        if name in self.assets:
            return 200, self.assets[name], "application/octet-stream"
        return 404, "nicht da", "text/plain"

    def _app(self, method: str, app_id: str, rumpf: bytes) -> tuple[int, object, str | None]:
        if app_id not in self.apps:
            return 404, {"error": {"code": "NotFound", "message": "App unbekannt"}}, "application/json"
        if method == "GET":
            return 200, self.apps[app_id], "application/json"
        if method == "PATCH":
            aenderung = json.loads(rumpf or b"{}")
            # Wie das echte Graph: ohne den abgeleiteten Typ im Körper
            # „ModelValidationFailure“.
            if aenderung.get("@odata.type") != self.apps[app_id].get("@odata.type"):
                return 400, {"error": {"code": "ModelValidationFailure",
                                       "message": "Exception has been thrown by the target of an invocation."}}, "application/json"
            self.patches.append({"appId": app_id, **aenderung})
            self.apps[app_id].update(aenderung)
            return 200, self.apps[app_id], "application/json"
        return 405, "nicht erlaubt", "text/plain"

    def _content_version(self, app_id: str) -> tuple[int, object, str | None]:
        self._zaehler += 1
        kennung = str(self._zaehler)
        self.content_versions.append(kennung)
        return 200, {"@odata.type": "#microsoft.graph.mobileAppContent", "id": kennung}, "application/json"

    def _file_anlegen(self, app_id: str, cv: str, rumpf: bytes) -> tuple[int, object, str | None]:
        angaben = json.loads(rumpf or b"{}")
        # Wie das echte Intune: eine MSI-Datei braucht ein Manifest.
        typ = (self.apps.get(app_id) or {}).get("@odata.type")
        if typ == "#microsoft.graph.windowsMobileMSI" and not angaben.get("manifest"):
            return 400, {"error": {"code": "BadRequest",
                                   "message": "Invalid manifest: must not be null for the current app type."}}, "application/json"
        self._zaehler += 1
        file_id = f"file-{self._zaehler}"
        self.files[file_id] = {
            "@odata.type": "#microsoft.graph.mobileAppContentFile",
            "id": file_id,
            "name": angaben.get("name"),
            "size": angaben.get("size"),
            "sizeEncrypted": angaben.get("sizeEncrypted"),
            "uploadState": "azureStorageFileReady",
            "isCommitted": False,
            "_abrufe": 0,
        }
        self.uploads[file_id] = {"blocks": {}, "order": []}
        return 200, self._datei(file_id), "application/json"

    def _datei(self, file_id: str) -> dict:
        datei = {k: v for k, v in self.files[file_id].items() if not k.startswith("_")}
        # Die ersten Abrufe liefern noch keine Adresse — das prüft die
        # Warteschleife in `wait_for_upload_url`.
        if not datei.get("isCommitted") and self.files[file_id].get("_abrufe", 0) > self.files_ready_after:
            datei["azureStorageUri"] = f"{self.base}/blob/{file_id}?sv=2024-01-01&{SAS_SECRET}"
        return datei

    def _file(self, file_id: str) -> tuple[int, object, str | None]:
        if file_id not in self.files:
            return 404, {"error": {"code": "NotFound", "message": "Datei unbekannt"}}, "application/json"
        datei = self.files[file_id]
        datei["_abrufe"] = datei.get("_abrufe", 0) + 1
        if datei["uploadState"] == "commitFilePending" and datei["_abrufe"] > self.pending_polls:
            datei["uploadState"] = self.commit_state
        return 200, self._datei(file_id), "application/json"

    def _commit(self, file_id: str, rumpf: bytes) -> tuple[int, object, str | None]:
        self.commit_bodies.append(json.loads(rumpf or b"{}"))
        datei = self.files[file_id]
        datei["uploadState"] = "commitFilePending"
        datei["isCommitted"] = True
        datei["_abrufe"] = 0
        return 200, {}, "application/json"

    def _renew(self, file_id: str) -> tuple[int, object, str | None]:
        self.renewals += 1
        return 200, self._datei(file_id), "application/json"

    def _blob(self, method: str, file_id: str, query: str, rumpf: bytes) -> tuple[int, object, str | None]:
        felder = dict(urllib.parse.parse_qsl(query))
        if SAS_SECRET not in query:
            return 403, "AuthenticationFailed", "text/plain"
        speicher = self.uploads.setdefault(file_id, {"blocks": {}, "order": []})
        if method == "PUT" and felder.get("comp") == "block":
            speicher["blocks"][felder["blockid"]] = rumpf
            speicher["order"].append(felder["blockid"])
            return 201, b"", "text/plain"
        if method == "PUT" and felder.get("comp") == "blocklist":
            kennungen = re.findall(r"<Latest>([^<]+)</Latest>", rumpf.decode())
            speicher["content"] = b"".join(speicher["blocks"][k] for k in kennungen)
            speicher["order"] = kennungen
            return 201, b"", "text/plain"
        return 400, "unbekannte Operation", "text/plain"

    # ------------------------------------------------------------ Abfragen

    def uploaded(self, file_id: str) -> bytes:
        return self.uploads[file_id].get("content") or b""

    def writes(self) -> list[dict]:
        """Alles, was den Mandanten verändert (POST/PATCH/PUT außer Blöcken)."""
        erlaubt = ("/login/", "/releases/download/", "/blob/")
        return [
            r
            for r in self.requests
            if r["method"] in ("POST", "PATCH", "PUT") and not any(m in r["path"] for m in erlaubt)
        ]


def msi_app(version: str = "0.9.0", **kwargs) -> dict:
    return {
        "@odata.type": "#microsoft.graph.windowsMobileMSI",
        "id": APP_MSI,
        "displayName": "mcp-quiver",
        "productCode": "{9D409086-D3EB-4BD9-B064-224530B623D8}",
        "productVersion": version,
        "identityVersion": version,
        "committedContentVersion": "1",
        "fileName": f"quiver-{version}-windows-x86_64.msi",
        "ignoreVersionDetection": False,
        **kwargs,
    }


def dmg_app(version: str = "0.9.0", **kwargs) -> dict:
    return {
        "@odata.type": "#microsoft.graph.macOSDmgApp",
        "id": APP_DMG,
        "displayName": "mcp-quiver",
        "primaryBundleId": "de.weppelmann.mcp-quiver",
        "primaryBundleVersion": version,
        "includedApps": [
            {"@odata.type": "#microsoft.graph.macOSIncludedApp",
             "bundleId": "de.weppelmann.mcp-quiver", "bundleVersion": version}
        ],
        "committedContentVersion": "1",
        "fileName": f"quiver-{version}-macos-arm64.dmg",
        "ignoreVersionDetection": False,
        **kwargs,
    }


def assets(version: str = "0.12.0") -> dict[str, bytes]:
    return {
        f"quiver-{version}-windows-x86_64.msi": bytes(range(256)) * 40,
        f"quiver-{version}-macos-arm64.dmg": bytes(reversed(range(256))) * 33,
    }
