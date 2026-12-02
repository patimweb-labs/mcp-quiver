#!/usr/bin/env python3
"""Hebt die bestehenden Intune-Apps von mcp-quiver auf eine Release-Version.

Aufruf (aus dem Wurzelverzeichnis des Repos):

    python3 verteilung/intune/hochladen.py --version 0.12.0
    python3 verteilung/intune/hochladen.py --version 0.12.0 --dry-run
    python3 verteilung/intune/hochladen.py --version 0.12.0 --only macos

Umgebung (alles, was an den Mandanten gebunden ist, kommt von außen — dieses
Repo ist öffentlich):

    INTUNE_TENANT_ID       Mandant (Directory ID)
    INTUNE_CLIENT_ID       App-Registrierung, Anwendungsberechtigung
    INTUNE_CLIENT_ASSERTION_FILE  Pfad zum föderierten Token (bevorzugt)
    INTUNE_CLIENT_ASSERTION       föderiertes Token selbst
    INTUNE_CLIENT_SECRET   Geheimnis dieser Registrierung (Rückfallweg)
    INTUNE_APP_WINDOWS     appId der Branchen-App (MSI)
    INTUNE_APP_MACOS       appId der macOS-DMG-App
    QUIVER_RELEASE_REPO    Standard `patimweb-labs/mcp-quiver`

Drei weitere Variablen gibt es nur für die Tests: `INTUNE_GRAPH_BASE`,
`INTUNE_LOGIN_BASE` und `QUIVER_RELEASE_BASE` richten das Skript auf den
lokalen Fake statt auf Graph und GitHub.

Zwei Wege zur Anmeldung, in dieser Reihenfolge: **Workload-Identity-Föderation**
(`INTUNE_CLIENT_ASSERTION_FILE`, dann `INTUNE_CLIENT_ASSERTION` — ein
kurzlebiges OIDC-Token der Pipeline, das gegen ein Entra-Token getauscht
wird) und erst danach das **Client-Secret**. Die Datei geht vor der Variablen
vor, weil sie das Token aus der Prozessumgebung heraushält.

Das Skript **legt keine Apps an** und rührt Zuweisungen, Anforderungen,
Name, Beschreibung und „App-Version ignorieren“ nicht an: es tauscht nur den
Paketinhalt und die Versionsangaben einer vorhandenen App. Ist die Version
schon drin, passiert nichts (idempotent).

Entscheidungen und ihre Gründe
------------------------------

**Graph `beta`, nicht `v1.0`.** Der ganze Ablauf hängt an Fähigkeiten, die nur
in `/beta` zugesichert sind: `macOSDmgApp` samt `primaryBundleId`,
`primaryBundleVersion` und `includedApps` gibt es in `v1.0` nicht, und die
Aktionen `contentVersions`, `files`, `commit` und `renewUpload` sind in
`v1.0` nicht dokumentiert. `v1.0` wäre also keine Absicherung, sondern nur
eine zweite Baustelle — deshalb ein einziger Präfix (`GRAPH`).

**Verschlüsselung über `openssl enc` (Unterprozess), nicht `cryptography`.**
Damit bleibt das Skript bei der Standardbibliothek: keine Wheels, kein
`pip install` in der Pipeline, dieselbe AES-256-CBC-Umsetzung, mit der
`intunewin_pack.py` bereits ein von Intune angenommenes Paket gebaut hat.
`openssl` ist auf jedem Läufer vorhanden; fehlt es, sagt das Skript das.

**MSI-Angaben über `msiinfo` (Paket `msitools`).** Das MSI ist eine
OLE-Compund-Datei mit eigenen Tabellenströmen; ein eigener Leser müsste CFB,
String-Pool und Tabellenbinärformat nachbauen — viel Code für ein Risiko, das
`libmsi` (dieselbe Bibliothek wie `msitools`, dieselbe wie `msiextract`) nicht
hat. Eine apt-Abhängigkeit im Läufer ist billiger als 400 Zeilen eigener
Parser. Fehlt `msiinfo`, bricht das Skript mit dem apt-Befehl in der Meldung ab.

**DMG-Angaben ohne DMG-Lesen.** Ein DMG ist unter Linux nicht zu öffnen
(HFS+/APFS, dazu `UDZO`). Bundle-ID und Version stehen ohnehin fest: die
Bundle-ID ist Teil des Baus (`de.weppelmann.mcp-quiver`), die Version ist die
Release-Version aus `--version` — dieselbe, die im Dateinamen und im Release
steht. Beides wird gegen den Dateinamen geprüft, nicht gegen das Abbild.

Ausgaben: eine Zeile je Schritt, Secrets, Token und SAS-Adressen werden nie
ausgegeben (siehe `_scrub`). Rückgabewert 0 nur, wenn alle behandelten Apps
stimmen.
"""

from __future__ import annotations

import argparse
import base64
import dataclasses
import hashlib
import hmac
import json
import os
import re
import secrets
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

# ------------------------------------------------------------------ Vertrag

GRAPH = "https://graph.microsoft.com/beta"
LOGIN = "https://login.microsoftonline.com"
RELEASE = "https://github.com"
DEFAULT_REPO = "patimweb-labs/mcp-quiver"

SCOPE = "https://graph.microsoft.com/.default"

# So nennt Entra ein föderiertes Token (JWT) im Tausch gegen ein Zugriffstoken.
ASSERTION_TYPE = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"
ASSERTION_FILE = "INTUNE_CLIENT_ASSERTION_FILE"
ASSERTION_VAR = "INTUNE_CLIENT_ASSERTION"

# Die Bundle-ID steht im Bau (`verteilung/macos/paket.sh`, `Info.plist.in`);
# sie ist keine Angabe des Mandanten, sondern des Produkts.
BUNDLE_ID = "de.weppelmann.mcp-quiver"

TYPE_MSI = "#microsoft.graph.windowsMobileMSI"
TYPE_DMG = "#microsoft.graph.macOSDmgApp"

ASSETS = {
    "windows": "quiver-{version}-windows-x86_64.msi",
    "macos": "quiver-{version}-macos-arm64.dmg",
}
CHECKSUMS = "SHA256SUMS"

BLOCK_SIZE = 4 * 1024 * 1024  # Azure Put Block: 4 MiB je Block, 50000 Blöcke
PROFILE_IDENTIFIER = "ProfileVersion1"

POLL_INTERVAL = 2.0  # Sekunden zwischen zwei Graph-Abfragen
POLL_TIMEOUT = 900.0  # danach gilt der Upload als gescheitert
SAS_RENEW_AFTER = 480.0  # ältere SAS vor dem nächsten Block erneuern


# --------------------------------------------------------------- Ausgaben

# Alles, was nie in einer Zeile auftauchen darf, steht hier und wird in
# `_scrub` durch `***` ersetzt.
_SECRETS: set[str] = set()


def register_secret(value: str | None) -> None:
    """Merkt sich einen Wert, der in keiner Ausgabe erscheinen darf."""
    if value:
        _SECRETS.add(value)


_URL = re.compile(r"https?://[^\s\"'<>\\]+")


def safe_url(url: str) -> str:
    """Nur Schema, Rechner und Pfad — eine SAS-Adresse ist ein Geheimnis."""
    teile = urllib.parse.urlsplit(url)
    return urllib.parse.urlunsplit((teile.scheme, teile.netloc, teile.path, "", ""))


def _scrub(text: str) -> str:
    """Kürzt Adressen und entfernt bekannte Geheimnisse aus einer Meldung."""
    text = _URL.sub(lambda treffer: safe_url(treffer.group(0)), text)
    for geheim in _SECRETS:
        text = text.replace(geheim, "***")
    return text


class UploadError(RuntimeError):
    """Abbruch mit genau einer Zeile für die Ausgabe."""


class HttpError(UploadError):
    """HTTP-Fehler samt Rumpf, wenn der Aufrufer ihn selbst deuten will.

    Die Meldung selbst trägt nur den Status: der Rumpf kann eine
    Fehlerbeschreibung enthalten, die erst der Aufrufer auswerten und kürzen
    darf, bevor sie in die Ausgabe geht.
    """

    def __init__(self, status: int, body: str) -> None:
        super().__init__(f"HTTP {status}")
        self.status = status
        self.body = body


def log(platform: str, text: str) -> None:
    print(f"==> {platform}: {_scrub(text)}", flush=True)


# ------------------------------------------------------------------- HTTP


def http(
    method: str,
    url: str,
    *,
    data: bytes | None = None,
    headers: dict[str, str] | None = None,
    timeout: float = 300.0,
    retries: int = 3,
    body_errors: bool = False,
) -> bytes:
    """Eine Anfrage; bei 429/5xx wird kurz gewartet und wiederholt.

    Mit `body_errors` kommt ein HTTP-Fehler als `HttpError` zurück, statt als
    fertige Meldung — so kann die Anmeldung `error` und `error_description`
    auswerten und alles andere weglassen.
    """
    kopf = {"User-Agent": "mcp-quiver-intune/1", **(headers or {})}
    letzter = ""
    for versuch in range(retries):
        anfrage = urllib.request.Request(url, data=data, headers=kopf, method=method)
        try:
            with urllib.request.urlopen(anfrage, timeout=timeout) as antwort:
                return antwort.read()
        except urllib.error.HTTPError as fehler:
            rumpf = fehler.read()
            letzter = f"HTTP {fehler.code} {rumpf[:400].decode('utf-8', 'replace')}".strip()
            if fehler.code in (429, 500, 502, 503, 504) and versuch + 1 < retries:
                warten = float(fehler.headers.get("Retry-After") or 2 * (versuch + 1))
                time.sleep(min(warten, 60.0))
                continue
            if body_errors:
                raise HttpError(fehler.code, rumpf.decode("utf-8", "replace")) from None
            raise UploadError(f"{method} {safe_url(url)}: {letzter}") from None
        except (urllib.error.URLError, TimeoutError, OSError) as fehler:
            letzter = str(getattr(fehler, "reason", fehler))
            if versuch + 1 < retries:
                time.sleep(2 * (versuch + 1))
                continue
            raise UploadError(f"{method} {safe_url(url)}: {letzter}") from None
    raise UploadError(f"{method} {safe_url(url)}: {letzter}")


def _with_query(url: str, **params: str) -> str:
    """Ergänzt Abfrageparameter, ohne die SAS-Parameter zu verlieren."""
    teile = urllib.parse.urlsplit(url)
    vorhanden = urllib.parse.parse_qsl(teile.query, keep_blank_values=True)
    neu = urllib.parse.urlencode(vorhanden + list(params.items()))
    return urllib.parse.urlunsplit(teile._replace(query=neu))


_TRACE_ID = re.compile(r"(?:Trace|Correlation) ID:")


def _kurz(text: object, limit: int = 240) -> str:
    """Eine Zeile, gekürzt — Trace- und Correlation-ID bleiben stehen.

    Entra hängt an eine lange `error_description` die Kennungen an, mit denen
    sich der Fall beim Anbieter wiederfinden lässt. Deshalb wird vom Ende her
    gekürzt, wenn dort eine Kennung steht, sonst vom Anfang.
    """
    zeile = " ".join(str(text).split())
    if len(zeile) <= limit:
        return zeile
    schwanz = ""
    treffer = _TRACE_ID.search(zeile)
    if treffer:
        rest = zeile[treffer.start():]
        if len(rest) <= limit:
            schwanz = rest
    kopf = zeile[: max(limit - len(schwanz) - 4, 0)].rstrip(" ,;")
    return f"{kopf} … {schwanz}".strip() if schwanz else f"{kopf} …"


def _entra_grund(antwort: dict) -> str:
    """Nur `error` und `error_description` — nichts, was ein Geheimnis sein könnte."""
    teile = [
        _scrub(_kurz(antwort[feld]))
        for feld in ("error", "error_description")
        if antwort.get(feld)
    ]
    return " — ".join(teile) or "ohne Begründung"


def _entra_fehler(status: int, body: str) -> UploadError:
    """Ein abgelehnter Token-Tausch, auf das Nötige gekürzt."""
    try:
        antwort = json.loads(body)
    except json.JSONDecodeError:
        antwort = {}
    if not isinstance(antwort, dict):
        antwort = {}
    return UploadError(f"Anmeldung abgelehnt (HTTP {status}): {_entra_grund(antwort)}")


def fetch_token(
    tenant_id: str,
    client_id: str,
    client_secret: str = "",
    *,
    assertion: str | None = None,
    login_base: str = LOGIN,
) -> str:
    """App-only-Anmeldung an Entra — föderiertes Token oder Client-Secret.

    Mit `assertion` geht ein `client_assertion_type`/`client_assertion`-Paar
    an den Token-Endpunkt und **kein** `client_secret`; ohne `assertion` der
    bisherige Weg über das Secret. Beides zugleich gibt es nicht: die
    Assertion gewinnt, das Secret wird gar nicht erst gesendet.
    """
    felder = {
        "grant_type": "client_credentials",
        "client_id": client_id,
        "scope": SCOPE,
    }
    if assertion:
        register_secret(assertion)
        felder["client_assertion_type"] = ASSERTION_TYPE
        felder["client_assertion"] = assertion
    else:
        felder["client_secret"] = client_secret

    url = f"{login_base.rstrip('/')}/{urllib.parse.quote(tenant_id)}/oauth2/v2.0/token"
    try:
        roh = http(
            "POST",
            url,
            data=urllib.parse.urlencode(felder).encode(),
            headers={"Content-Type": "application/x-www-form-urlencoded"},
            timeout=60.0,
            body_errors=True,
        )
    except HttpError as fehler:
        raise _entra_fehler(fehler.status, fehler.body) from None
    try:
        antwort = json.loads(roh)
    except json.JSONDecodeError:
        raise UploadError("Entra hat keine JSON-Antwort geliefert") from None
    token = antwort.get("access_token")
    if not token:
        # `error`/`error_description` nennen die Ursache, nie das Geheimnis.
        raise UploadError(f"Anmeldung abgelehnt: {_entra_grund(antwort)}")
    register_secret(token)
    return token


def read_assertion(env: dict[str, str]) -> str:
    """Das föderierte Token aus Datei oder Umgebung — Datei zuerst.

    Die Datei gewinnt, weil sie das kurzlebige Token aus der
    Prozessumgebung heraushält (jeder Prozess und jedes Kind sieht `environ`).
    Fehlt beides, bleibt es beim leeren Wert; ob das genügt, entscheidet
    `main` und nennt dort beide Wege.
    """
    pfad = (env.get(ASSERTION_FILE) or "").strip()
    if pfad:
        try:
            inhalt = Path(pfad).read_text(encoding="utf-8").strip()
        except OSError as fehler:
            grund = fehler.strerror or str(fehler)
            raise UploadError(f"{ASSERTION_FILE} {pfad} ist nicht lesbar ({grund})") from None
        if not inhalt:
            raise UploadError(f"{ASSERTION_FILE} {pfad} ist leer")
        register_secret(inhalt)
        return inhalt
    wert = (env.get(ASSERTION_VAR) or "").strip()
    if wert:
        register_secret(wert)
    return wert


class Graph:
    """Dünne Hülle um die Graph-Aufrufe, die dieses Skript braucht."""

    def __init__(self, token: str, base: str = GRAPH) -> None:
        self._token = token
        self._base = base.rstrip("/")

    def call(self, method: str, path: str, body: dict | None = None) -> dict:
        url = path if path.startswith("http") else f"{self._base}{path}"
        kopf = {"Authorization": f"Bearer {self._token}"}
        daten = None
        if body is not None:
            daten = json.dumps(body).encode()
            kopf["Content-Type"] = "application/json"
        roh = http(method, url, data=daten, headers=kopf)
        if not roh.strip():
            return {}
        try:
            return json.loads(roh)
        except json.JSONDecodeError:
            raise UploadError(f"{method} {safe_url(url)}: Antwort ist kein JSON") from None


# ------------------------------------------------------------ Verschlüsselung


def _openssl() -> str:
    pfad = shutil.which("openssl")
    if pfad is None:
        raise UploadError("`openssl` fehlt — für die Verschlüsselung nötig (apt-get install -y openssl)")
    return pfad


@dataclasses.dataclass(frozen=True)
class FileEncryption:
    """Was Graph als `fileEncryptionInfo` erwartet (base64 in `to_graph`)."""

    key: bytes
    mac_key: bytes
    initialization_vector: bytes
    mac: bytes
    file_digest: bytes

    def to_graph(self) -> dict[str, str]:
        b64 = lambda wert: base64.b64encode(wert).decode()
        return {
            "@odata.type": "#microsoft.graph.fileEncryptionInfo",
            "encryptionKey": b64(self.key),
            "macKey": b64(self.mac_key),
            "initializationVector": b64(self.initialization_vector),
            "mac": b64(self.mac),
            "profileIdentifier": PROFILE_IDENTIFIER,
            "fileDigest": b64(self.file_digest),
            "fileDigestAlgorithm": "SHA256",
        }

    @classmethod
    def from_graph(cls, daten: dict) -> "FileEncryption":
        """Gegenrichtung zu `to_graph` — für die Gegenprobe von Hand."""
        b64 = lambda name: base64.b64decode(daten[name])
        return cls(
            key=b64("encryptionKey"),
            mac_key=b64("macKey"),
            initialization_vector=b64("initializationVector"),
            mac=b64("mac"),
            file_digest=b64("fileDigest"),
        )


def sha256_file(path: Path) -> str:
    summe = hashlib.sha256()
    with open(path, "rb") as datei:
        for block in iter(lambda: datei.read(1024 * 1024), b""):
            summe.update(block)
    return summe.hexdigest()


def _aes(key: bytes, iv: bytes, *, quelle: Path, ziel: Path, entschluesseln: bool = False) -> None:
    """AES-256-CBC mit PKCS#7 über `openssl enc`; Schlüssel und IV sind roh."""
    befehl = [
        _openssl(),
        "enc",
        "-aes-256-cbc",
        *(["-d"] if entschluesseln else []),
        "-K",
        key.hex(),
        "-iv",
        iv.hex(),
        "-in",
        str(quelle),
        "-out",
        str(ziel),
    ]
    ergebnis = subprocess.run(befehl, capture_output=True)
    if ergebnis.returncode != 0:
        fehler = ergebnis.stderr.decode("utf-8", "replace").strip()
        raise UploadError(f"openssl endet mit {ergebnis.returncode}: {fehler}")


def encrypt_file(plain: Path, ziel: Path, *, key: bytes | None = None, mac_key: bytes | None = None,
                 iv: bytes | None = None) -> FileEncryption:
    """Verschlüsselt `plain` nach `ziel` im Intune-Format.

    Aufbau der Datei: MAC (32) ‖ IV (16) ‖ AES-256-CBC-Ciphertext,
    MAC = HMAC-SHA256(MacKey, IV ‖ Ciphertext), Datei-Digest = SHA-256 über
    das **unverschlüsselte** Original. Genau dieses Format nimmt Intune an
    (dasselbe, das `intunewin_pack.py` erzeugt).
    """
    key = key or secrets.token_bytes(32)
    mac_key = mac_key or secrets.token_bytes(32)
    iv = iv or secrets.token_bytes(16)

    cipher = ziel.with_suffix(ziel.suffix + ".ct")
    try:
        _aes(key, iv, quelle=plain, ziel=cipher)
        mac = hmac.new(mac_key, iv, hashlib.sha256)
        with open(cipher, "rb") as datei:
            for block in iter(lambda: datei.read(1024 * 1024), b""):
                mac.update(block)
        with open(ziel, "wb") as ausgabe:
            ausgabe.write(mac.digest())
            ausgabe.write(iv)
            with open(cipher, "rb") as datei:
                for block in iter(lambda: datei.read(1024 * 1024), b""):
                    ausgabe.write(block)
        return FileEncryption(
            key=key,
            mac_key=mac_key,
            initialization_vector=iv,
            mac=mac.digest(),
            file_digest=bytes.fromhex(sha256_file(plain)),
        )
    finally:
        cipher.unlink(missing_ok=True)


def decrypt_blob(blob: bytes, info: FileEncryption) -> bytes:
    """Prüft MAC und entschlüsselt ein Blob im oben beschriebenen Format.

    Nicht Teil des Ablaufs, sondern die Gegenprobe: Tests und ein Blick von
    Hand können damit belegen, dass die Datei zu ihren Angaben passt.
    """
    if len(blob) < 48:
        raise UploadError("Inhalt ist kürzer als MAC und IV")
    mac, iv, cipher = blob[:32], blob[32:48], blob[48:]
    if iv != info.initialization_vector:
        raise UploadError("IV im Inhalt weicht von den Angaben ab")
    erwartet = hmac.new(info.mac_key, iv + cipher, hashlib.sha256).digest()
    if not hmac.compare_digest(mac, erwartet):
        raise UploadError("MAC im Inhalt stimmt nicht")
    with tempfile.TemporaryDirectory() as ordner:
        quelle = Path(ordner) / "cipher"
        ziel = Path(ordner) / "plain"
        quelle.write_bytes(cipher)
        _aes(info.key, iv, quelle=quelle, ziel=ziel, entschluesseln=True)
        return ziel.read_bytes()


# --------------------------------------------------------------- Prüfsummen


def parse_checksums(text: str) -> dict[str, str]:
    """Liest eine `SHA256SUMS` („<hex>␠␠<name>“, optional mit `*`)."""
    summen: dict[str, str] = {}
    for zeile in text.splitlines():
        zeile = zeile.strip()
        if not zeile:
            continue
        teile = zeile.split(None, 1)
        if len(teile) != 2 or not re.fullmatch(r"[0-9a-fA-F]{64}", teile[0]):
            continue
        summen[teile[1].lstrip("*").strip()] = teile[0].lower()
    return summen


# ----------------------------------------------------------- Release laden


def release_url(release_base: str, repo: str, version: str, name: str) -> str:
    return f"{release_base.rstrip('/')}/{repo}/releases/download/v{version}/{urllib.parse.quote(name)}"


def download(url: str, ziel: Path) -> Path:
    roh = http("GET", url, timeout=600.0)
    ziel.write_bytes(roh)
    return ziel


def fetch_release(config: "Config", name: str, workdir: Path) -> Path:
    """Holt eine Datei aus der GitHub-Release (öffentlich, ohne Token)."""
    url = release_url(config.release_base, config.repo, config.version, name)
    return download(url, workdir / name)


def verify_asset(config: "Config", workdir: Path, name: str) -> Path:
    """Lädt `name` samt `SHA256SUMS` und prüft die Prüfsumme."""
    summen_datei = fetch_release(config, CHECKSUMS, workdir)
    summen = parse_checksums(summen_datei.read_text(encoding="utf-8", errors="replace"))
    erwartet = summen.get(name)
    if erwartet is None:
        raise UploadError(f"{name} steht nicht in {CHECKSUMS}")
    pfad = fetch_release(config, name, workdir)
    gelesen = sha256_file(pfad)
    if gelesen != erwartet:
        raise UploadError(
            f"Prüfsumme von {name} stimmt nicht (erwartet {erwartet[:16]}…, gelesen {gelesen[:16]}…)"
        )
    return pfad


# ------------------------------------------------------ Angaben aus dem Paket


@dataclasses.dataclass(frozen=True)
class PackageIdentity:
    """Was Intune über das Paket wissen muss."""

    version: str
    product_code: str | None = None
    upgrade_code: str | None = None
    bundle_id: str | None = None


def parse_msiinfo_export(text: str) -> dict[str, str]:
    """Liest die Textausgabe von `msiinfo export <msi> Property`.

    `libmsi` schreibt je Zeile die Spalten durch Tabulator getrennt und
    beendet sie mit `\\r\\n`; vor den Daten stehen drei Zeilen Vorlauf:
    Spaltennamen, Spaltentypen und Tabellenname mit den Schlüsseln (siehe
    `_libmsi_database_export` in `libmsi/libmsi-database.c`). Erkannt wird der
    Vorlauf an der ersten Zeile („Property“) und an der dritten Zeile, die
    den Tabellennamen wiederholt — fehlt er, wird alles als Daten gelesen.
    """
    zeilen = [zeile for zeile in text.splitlines() if zeile.strip()]
    if zeilen and zeilen[0].split("\t")[0].strip() == "Property":
        zeilen = zeilen[2:]
        if zeilen and [teil.strip() for teil in zeilen[0].split("\t")[:2]] == ["Property", "Property"]:
            zeilen = zeilen[1:]
    werte: dict[str, str] = {}
    for zeile in zeilen:
        spalten = zeile.split("\t")
        if len(spalten) < 2:
            continue
        werte[spalten[0].strip()] = spalten[1].strip()
    return werte


def read_msi_identity(path: Path, *, run=None, which=None) -> PackageIdentity:
    """ProductCode, ProductVersion und UpgradeCode aus dem MSI.

    Über `msiinfo` (Paket `msitools`): das ist die Referenzumsetzung des
    MSI-Datenbankformats. Ein eigener Leser müsste Compund-Datei,
    String-Pool und Tabellenbinärformat nachbauen — mehr Risiko als Wert.
    """
    run = run or subprocess.run
    which = which or shutil.which
    msiinfo = which("msiinfo")
    if msiinfo is None:
        raise UploadError("`msiinfo` fehlt — apt-get install -y msitools")
    ergebnis = run(
        [msiinfo, "export", str(path), "Property"],
        capture_output=True,
        text=True,
    )
    if ergebnis.returncode != 0:
        fehler = (ergebnis.stderr or "").strip().splitlines()
        raise UploadError(f"msiinfo kann {path.name} nicht lesen: {fehler[-1] if fehler else 'ohne Meldung'}")
    werte = parse_msiinfo_export(ergebnis.stdout)
    product_code = werte.get("ProductCode")
    version = werte.get("ProductVersion")
    if not product_code or not version:
        raise UploadError(f"{path.name} nennt ProductCode oder ProductVersion nicht")
    return PackageIdentity(
        version=version,
        product_code=product_code,
        upgrade_code=werte.get("UpgradeCode"),
        bundle_id=None,
    )


def read_dmg_identity(path: Path, version: str) -> PackageIdentity:
    """Bundle-ID und Version des DMG — ohne das Abbild zu öffnen.

    Ein DMG ist unter Linux nicht lesbar (HFS+/APFS in `UDZO`). Beide Werte
    stehen fest: die Bundle-ID kommt aus dem Bau, die Version aus dem Release
    (und damit aus dem Dateinamen). Geprüft wird der Dateiname, nicht das
    Abbild — siehe `check_asset_name`.
    """
    check_asset_name(ASSETS["macos"].format(version=version), path.name)
    return PackageIdentity(version=version, bundle_id=BUNDLE_ID)


def check_asset_name(erwartet: str, gelesen: str) -> None:
    if gelesen != erwartet:
        raise UploadError(f"Paket heißt {gelesen}, erwartet {erwartet}")


# ------------------------------------------------------------ Fassungsvergleich


def version_tuple(text: str | None) -> tuple[int, ...] | None:
    """`0.12.0` → `(0, 12, 0)`; alles andere → `None` (dann zählt der Text)."""
    if not text:
        return None
    teile = text.strip().split(".")
    if not all(teil.isdigit() for teil in teile):
        return None
    return tuple(int(teil) for teil in teile)


def compare_versions(links: str | None, rechts: str | None) -> int:
    """-1, 0 oder 1; ohne Zahlenvergleich entscheidet der Text."""
    a, b = version_tuple(links), version_tuple(rechts)
    if a is not None and b is not None:
        laenge = max(len(a), len(b))
        a = a + (0,) * (laenge - len(a))
        b = b + (0,) * (laenge - len(b))
        return (a > b) - (a < b)
    return ((links or "") > (rechts or "")) - ((links or "") < (rechts or ""))


def same_version(links: str | None, rechts: str | None) -> bool:
    return compare_versions(links, rechts) == 0


# ------------------------------------------------------------- App-Bearbeitung


def app_version(platform: str, app: dict) -> str | None:
    """Die Fassung, die in der App steht (MSI: productVersion, DMG: Bundle)."""
    if platform == "windows":
        return app.get("productVersion")
    return app.get("primaryBundleVersion")


def patch_body(
    platform: str,
    *,
    version: str,
    identity: PackageIdentity,
    file_name: str,
    content_version: str,
    app: dict,
) -> dict:
    """Was gepatcht wird — und nur das.

    Nicht angefasst: Name, Beschreibung, Herausgeber, Zuweisungen,
    Anforderungen, Erkennungsregeln und „App-Version ignorieren“.
    """
    if platform == "windows":
        rumpf = {
            # Graph verlangt den abgeleiteten Typ im Körper, sonst
            # „ModelValidationFailure“ (so auch Microsofts Beispielskripte).
            "@odata.type": TYPE_MSI,
            "committedContentVersion": content_version,
            "fileName": file_name,
            "productCode": identity.product_code,
            "productVersion": identity.version,
        }
        # `identityVersion` führen nicht alle Graph-Fassungen; ein unbekanntes
        # Feld quittiert Graph mit 400. Deshalb nur, wenn die App es hat.
        if "identityVersion" in app:
            rumpf["identityVersion"] = identity.version
        return rumpf

    enthalten = [
        {
            "@odata.type": "#microsoft.graph.macOSIncludedApp",
            "bundleId": eintrag.get("bundleId") or BUNDLE_ID,
            "bundleVersion": version,
        }
        for eintrag in (app.get("includedApps") or [])
    ]
    if not enthalten:
        enthalten = [
            {
                "@odata.type": "#microsoft.graph.macOSIncludedApp",
                "bundleId": BUNDLE_ID,
                "bundleVersion": version,
            }
        ]
    return {
        "@odata.type": TYPE_DMG,
        "committedContentVersion": content_version,
        "fileName": file_name,
        "primaryBundleId": BUNDLE_ID,
        "primaryBundleVersion": version,
        "includedApps": enthalten,
    }


def msi_manifest(identity: PackageIdentity, app: dict) -> str:
    """Das Manifest, das Intune beim Anlegen einer MSI-Datei verlangt.

    Base64 einer `MobileMsiData`-Zeile wie in Microsofts Beispielen zum
    Hochladen von Branchen-Apps. Der Kontext folgt der App: `useDeviceContext`
    an heißt Gerät (System), sonst Benutzer.
    """
    if not identity.upgrade_code:
        raise UploadError("MSI ohne UpgradeCode – Intune braucht ihn im Manifest")
    geraet = bool(app.get("useDeviceContext"))
    kontext = "System" if geraet else "User"
    xml = (
        f'<MobileMsiData MsiExecutionContext="{kontext}" MsiRequiresReboot="false" '
        f'MsiUpgradeCode="{identity.upgrade_code}" '
        f'MsiIsMachineInstall="{"true" if geraet else "false"}" '
        f'MsiIsUserInstall="{"false" if geraet else "true"}" '
        'MsiIncludesServices="false" MsiContainsSystemRegistryKeys="false" '
        'MsiContainsSystemFolders="false"></MobileMsiData>'
    )
    return base64.b64encode(xml.encode("utf-8")).decode("ascii")


def _file_path(app_id: str, content_version: str, file_id: str) -> str:
    return (
        f"/deviceAppManagement/mobileApps/{app_id}"
        f"/microsoft.graph.mobileLobApp/contentVersions/{content_version}/files/{file_id}"
    )


def wait_for_upload_url(graph: Graph, app_id: str, content_version: str, file_id: str) -> str:
    """Wartet, bis Intune eine Azure-Adresse (SAS) für den Inhalt nennt."""
    ende = time.monotonic() + POLL_TIMEOUT
    while True:
        datei = graph.call("GET", _file_path(app_id, content_version, file_id))
        zustand = datei.get("uploadState")
        if zustand == "commitFileFailed":
            raise UploadError("Intune hat den Upload abgelehnt (commitFileFailed)")
        if datei.get("azureStorageUri"):
            return datei["azureStorageUri"]
        if time.monotonic() > ende:
            raise UploadError(f"Intune nennt keine Upload-Adresse (nach {int(POLL_TIMEOUT)} s)")
        time.sleep(POLL_INTERVAL)


def upload_content(url: str, path: Path, *, renew=None) -> int:
    """Lädt die verschlüsselte Datei in Blöcken und schließt sie ab.

    Put Block je 4 MiB, danach Put Block List. Dauert der Upload länger als
    die SAS gilt, holt `renew()` eine frische Adresse (die bereits
    übertragenen Blöcke bleiben liegen).
    """
    bloecke: list[str] = []
    beginn = time.monotonic()
    with open(path, "rb") as datei:
        nummer = 0
        while True:
            block = datei.read(BLOCK_SIZE)
            if not block:
                break
            if renew is not None and time.monotonic() - beginn > SAS_RENEW_AFTER:
                url = renew()
                beginn = time.monotonic()
            kennung = base64.b64encode(f"{nummer:08d}".encode()).decode()
            http(
                "PUT",
                _with_query(url, comp="block", blockid=kennung),
                data=block,
                headers={"x-ms-blob-type": "BlockBlob", "Content-Type": "application/octet-stream"},
                timeout=600.0,
            )
            bloecke.append(kennung)
            nummer += 1
    if not bloecke:
        raise UploadError("der verschlüsselte Inhalt ist leer")
    liste = "".join(f"<Latest>{kennung}</Latest>" for kennung in bloecke)
    http(
        "PUT",
        _with_query(url, comp="blocklist"),
        data=f'<?xml version="1.0" encoding="utf-8"?><BlockList>{liste}</BlockList>'.encode(),
        headers={"Content-Type": "application/xml"},
        timeout=600.0,
    )
    return len(bloecke)


def wait_for_commit(graph: Graph, app_id: str, content_version: str, file_id: str) -> None:
    """Wartet auf `commitFileSuccess`."""
    ende = time.monotonic() + POLL_TIMEOUT
    while True:
        datei = graph.call("GET", _file_path(app_id, content_version, file_id))
        zustand = datei.get("uploadState")
        if zustand == "commitFileSuccess":
            return
        if zustand == "commitFileFailed":
            raise UploadError("Intune hat die Datei abgelehnt (commitFileFailed)")
        if time.monotonic() > ende:
            raise UploadError(f"Intune hat den Inhalt nicht angenommen (nach {int(POLL_TIMEOUT)} s)")
        time.sleep(POLL_INTERVAL)


# ------------------------------------------------------------------- Ablauf


@dataclasses.dataclass
class Config:
    version: str
    app_ids: dict[str, str]
    dry_run: bool = False
    only: tuple[str, ...] = ("windows", "macos")
    repo: str = DEFAULT_REPO
    graph_base: str = GRAPH
    login_base: str = LOGIN
    release_base: str = RELEASE
    tenant_id: str = ""
    client_id: str = ""
    client_assertion: str = ""
    client_secret: str = ""
    token: str = ""

    def app_id(self, platform: str) -> str:
        return self.app_ids[platform]


def update_app(config: Config, platform: str, workdir: Path) -> str:
    """Bringt eine App auf `config.version` und liefert die Schlusszeile."""
    app_id = config.app_id(platform)
    name = ASSETS[platform].format(version=config.version)

    # 1. Assets laden und prüfen.
    log(platform, f"Release v{config.version}: {CHECKSUMS} und {name}")
    pfad = verify_asset(config, workdir, name)
    log(platform, f"{name} geprüft, SHA-256 stimmt ({pfad.stat().st_size} Bytes)")

    # 2. App lesen und Typ prüfen — vor allem anderen, damit ein falsches
    #    App-Objekt nicht erst nach dem Auspacken des Pakets auffällt.
    graph = Graph(config.token, config.graph_base)
    app = graph.call("GET", f"/deviceAppManagement/mobileApps/{app_id}")
    erwartet = TYPE_MSI if platform == "windows" else TYPE_DMG
    typ = app.get("@odata.type")
    if typ != erwartet:
        raise UploadError(f"App ist {typ or 'ohne Typ'}, erwartet {erwartet}")
    alt = app_version(platform, app)
    log(platform, f"Intune-App {app_id} ist {typ}, Fassung {alt or '—'}")

    # 3. Schon aktuell? Dann nichts lesen, nichts schreiben.
    if same_version(alt, config.version):
        log(platform, f"nichts zu tun, {alt} steht schon drin")
        return f"schon aktuell ({alt})"
    if compare_versions(alt, config.version) > 0:
        log(platform, f"Intune hat {alt}, das ist neuer als {config.version}")
        return f"schon aktuell ({alt}, neuer als {config.version})"

    # 4. Angaben aus dem Paket.
    if platform == "windows":
        identity = read_msi_identity(pfad)
        if not same_version(identity.version, config.version):
            raise UploadError(
                f"das MSI meldet {identity.version}, erwartet {config.version} — falsches Paket"
            )
        log(
            platform,
            f"MSI: ProductVersion {identity.version}, ProductCode {identity.product_code}"
            f", UpgradeCode {identity.upgrade_code or '—'}",
        )
    else:
        identity = read_dmg_identity(pfad, config.version)
        log(platform, f"DMG: Bundle {identity.bundle_id}, Version {identity.version} (aus dem Release)")

    if config.dry_run:
        vorschau = patch_body(
            platform,
            version=config.version,
            identity=identity,
            file_name=name,
            content_version="<neu>",
            app=app,
        )
        log(platform, f"Probelauf: würde {alt or 'ohne Fassung'} → {identity.version} heben")
        log(platform, f"Probelauf: Inhalt {name}, {pfad.stat().st_size} Bytes")
        log(platform, f"Probelauf: Patch {json.dumps(vorschau, ensure_ascii=False, sort_keys=True)}")
        return f"Probelauf: würde {alt or 'ohne Fassung'} → {config.version} heben"

    # 5. Verschlüsseln (Format: MAC ‖ IV ‖ Ciphertext).
    verschluesselt = workdir / f"{name}.enc"
    info = encrypt_file(pfad, verschluesselt)
    log(
        platform,
        f"verschlüsselt: {pfad.stat().st_size} → {verschluesselt.stat().st_size} Bytes, MAC und Digest gesetzt",
    )

    # 6. Inhalt anlegen, hochladen, abschließen.
    inhalt = graph.call(
        "POST",
        f"/deviceAppManagement/mobileApps/{app_id}/microsoft.graph.mobileLobApp/contentVersions",
        {},
    )
    content_version = str(inhalt.get("id") or "")
    if not content_version:
        raise UploadError("Intune hat keine contentVersion angelegt")
    log(platform, f"contentVersion {content_version} angelegt")

    datei = graph.call(
        "POST",
        f"/deviceAppManagement/mobileApps/{app_id}/microsoft.graph.mobileLobApp"
        f"/contentVersions/{content_version}/files",
        {
            "@odata.type": "#microsoft.graph.mobileAppContentFile",
            "name": name,
            "size": pfad.stat().st_size,
            "sizeEncrypted": verschluesselt.stat().st_size,
            "manifest": msi_manifest(identity, app) if platform == "windows" else None,
            "isDependency": False,
        },
    )
    file_id = str(datei.get("id") or "")
    if not file_id:
        raise UploadError("Intune hat keine Datei angelegt")

    url = wait_for_upload_url(graph, app_id, content_version, file_id)

    def erneuern() -> str:
        log(platform, "Upload dauert länger als die SAS gilt — fordere neue Adresse an")
        neu = graph.call("POST", f"{_file_path(app_id, content_version, file_id)}/renewUpload", {})
        adresse = neu.get("azureStorageUri")
        if adresse:
            return adresse
        return wait_for_upload_url(graph, app_id, content_version, file_id)

    bloecke = upload_content(url, verschluesselt, renew=erneuern)
    log(platform, f"Inhalt in {bloecke} Block/Blöcken übertragen")

    graph.call(
        "POST",
        f"{_file_path(app_id, content_version, file_id)}/commit",
        {"fileEncryptionInfo": {k: v for k, v in info.to_graph().items() if k != "@odata.type"}},
    )
    wait_for_commit(graph, app_id, content_version, file_id)
    log(platform, "Intune hat den Inhalt angenommen (commitFileSuccess)")

    # 7. App patchen.
    rumpf = patch_body(
        platform,
        version=config.version,
        identity=identity,
        file_name=name,
        content_version=content_version,
        app=app,
    )
    graph.call("PATCH", f"/deviceAppManagement/mobileApps/{app_id}", rumpf)
    if platform == "windows" and "identityVersion" not in rumpf:
        log(platform, "identityVersion führt diese App nicht — Feld ausgelassen")
    log(platform, f"App gepatcht: {', '.join(sorted(rumpf))}")

    # 8. Gegenlesen.
    neu = graph.call("GET", f"/deviceAppManagement/mobileApps/{app_id}")
    jetzt = app_version(platform, neu)
    if not same_version(jetzt, config.version):
        raise UploadError(f"App meldet nach dem Patch {jetzt or 'keine Fassung'}, erwartet {config.version}")
    if str(neu.get("committedContentVersion")) != content_version:
        raise UploadError(
            f"App steht auf contentVersion {neu.get('committedContentVersion')}, erwartet {content_version}"
        )
    log(platform, f"gegenlesen: {alt} → {jetzt}")
    return f"aktualisiert {alt or 'ohne Fassung'} → {jetzt}"


def env_config(args: argparse.Namespace, env: dict[str, str]) -> Config:
    """Baut die Einstellungen aus Argumenten und Umgebung."""
    platformen = ("windows", "macos") if args.only is None else (args.only,)
    app_ids: dict[str, str] = {}
    for platform in ("windows", "macos"):
        name = f"INTUNE_APP_{platform.upper()}"
        wert = (env.get(name) or "").strip()
        if platform in platformen:
            if not wert:
                raise UploadError(f"Umgebungsvariable {name} fehlt")
            app_ids[platform] = wert
        elif wert:
            app_ids[platform] = wert

    config = Config(
        version=args.version.lstrip("vV"),
        app_ids=app_ids,
        dry_run=args.dry_run,
        only=platformen,
        repo=(env.get("QUIVER_RELEASE_REPO") or DEFAULT_REPO).strip(),
        graph_base=(env.get("INTUNE_GRAPH_BASE") or GRAPH).strip(),
        login_base=(env.get("INTUNE_LOGIN_BASE") or LOGIN).strip(),
        release_base=(env.get("QUIVER_RELEASE_BASE") or RELEASE).strip(),
        tenant_id=(env.get("INTUNE_TENANT_ID") or "").strip(),
        client_id=(env.get("INTUNE_CLIENT_ID") or "").strip(),
        client_assertion=read_assertion(env),
        client_secret=(env.get("INTUNE_CLIENT_SECRET") or "").strip(),
    )
    if not version_tuple(config.version):
        raise UploadError(f"--version {args.version} ist keine Fassungsnummer (erwartet z. B. 0.12.0)")
    # Das Secret bleibt im Speicher, auch wenn die Föderation gewinnt: was
    # gesetzt ist, darf in keiner Zeile auftauchen.
    register_secret(config.client_secret)
    register_secret(config.client_assertion)
    return config


def main(argv: list[str] | None = None, env: dict[str, str] | None = None) -> int:
    umgebung = dict(os.environ if env is None else env)
    zerleger = argparse.ArgumentParser(
        prog="hochladen.py",
        description="Hebt die bestehenden Intune-Apps von mcp-quiver auf eine Release-Version.",
    )
    zerleger.add_argument("--version", required=True, help="Release-Version, z. B. 0.12.0")
    zerleger.add_argument("--dry-run", action="store_true", help="nur lesen und prüfen, nichts schreiben")
    zerleger.add_argument("--only", choices=("windows", "macos"), help="nur eine Plattform")
    args = zerleger.parse_args(argv)

    try:
        config = env_config(args, umgebung)
        if not config.token:
            fehlend = [
                name
                for name, wert in (
                    ("INTUNE_TENANT_ID", config.tenant_id),
                    ("INTUNE_CLIENT_ID", config.client_id),
                )
                if not wert
            ]
            if fehlend:
                raise UploadError(f"Umgebungsvariable {', '.join(fehlend)} fehlt")
            if config.client_assertion:
                # Föderiertes Token: kein Secret, kein Geheimnis im Mandanten.
                config.token = fetch_token(
                    config.tenant_id,
                    config.client_id,
                    assertion=config.client_assertion,
                    login_base=config.login_base,
                )
                log(
                    "anmeldung",
                    f"föderiertes Token für Mandant {config.tenant_id[:8]}… eingetauscht",
                )
            elif config.client_secret:
                config.token = fetch_token(
                    config.tenant_id, config.client_id, config.client_secret, login_base=config.login_base
                )
                log("anmeldung", f"App-only-Token für Mandant {config.tenant_id[:8]}… geholt")
            else:
                raise UploadError(
                    "keine Anmeldung möglich: "
                    f"{ASSERTION_FILE} (Pfad zum föderierten Token) oder "
                    f"{ASSERTION_VAR} (föderiertes Token selbst) setzen — "
                    "oder INTUNE_CLIENT_SECRET"
                )
    except UploadError as fehler:
        print(f"Fehler: {_scrub(str(fehler))}", file=sys.stderr, flush=True)
        return 1

    ergebnisse: list[str] = []
    fehler = False
    with tempfile.TemporaryDirectory(prefix="quiver-intune-") as ordner:
        workdir = Path(ordner)
        for platform in config.only:
            try:
                ergebnisse.append(f"{platform}: {update_app(config, platform, workdir)}")
            except UploadError as meldung:
                fehler = True
                ergebnisse.append(f"{platform}: Fehler: {_scrub(str(meldung))}")

    for zeile in ergebnisse:
        print(zeile, flush=True)
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
