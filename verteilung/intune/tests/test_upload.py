"""Der ganze Ablauf gegen einen lokalen Fake-Graph — kein echter Mandant."""

from __future__ import annotations

import base64
import contextlib
import hashlib
import io
import pathlib
import shutil
import sys
import tempfile
import unittest
import urllib.parse
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))

import hochladen  # noqa: E402
from fake_graph import (  # noqa: E402
    APP_DMG,
    APP_MSI,
    ASSERTION_EXPIRED,
    ASSERTION_TYPE,
    SAS_SECRET,
    TOKEN,
    FakeIntune,
    assets,
    dmg_app,
    msi_app,
)

VERSION = "0.12.0"
SECRET = "client-secret-der-registrierung"
# Ein föderiertes Token ist ein JWT — hier mit Platzhalterinhalt, ohne Mandant.
ASSERTION = (
    "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCJ9."
    "eyJhdWQiOiJhcGk6Ly9BenVyZUFET1Rva2VuRXhjaGFuZ2UiLCJzdWIiOiJwaXBlbGluZSJ9."
    "signatur-der-pipeline"
)
ASSERTION_VAR = ASSERTION + "-aus-der-variablen"
MSI_NAME = f"quiver-{VERSION}-windows-x86_64.msi"
DMG_NAME = f"quiver-{VERSION}-macos-arm64.dmg"

MSI_IDENT = hochladen.PackageIdentity(
    version=VERSION,
    product_code="{9D409086-D3EB-4BD9-B064-224530B623D8}",
    upgrade_code="{6F1C2A54-3B7E-4C2A-9D1F-2C0E6B8F4A17}",
)


class UploadTest(unittest.TestCase):
    def setUp(self) -> None:
        # Kein Warten in den Tests; der Fake antwortet sofort.
        for name, wert in (("POLL_INTERVAL", 0.0), ("POLL_TIMEOUT", 5.0), ("SAS_RENEW_AFTER", 480.0)):
            alt = getattr(hochladen, name)
            setattr(hochladen, name, wert)
            self.addCleanup(setattr, hochladen, name, alt)

    # ------------------------------------------------------------ Hilfen

    def fake(self, **kwargs) -> FakeIntune:
        apps = kwargs.pop("apps", None)
        dateien = kwargs.pop("assets", None)
        if apps is None:
            apps = {APP_MSI: msi_app(), APP_DMG: dmg_app()}
        if dateien is None:
            dateien = assets(VERSION)
        fake = FakeIntune(apps, dateien, **kwargs)
        self.addCleanup(fake.stop)
        return fake.start()

    def env(self, fake: FakeIntune, **kwargs) -> dict[str, str]:
        umgebung = {
            "INTUNE_TENANT_ID": "00000000-0000-0000-0000-000000000001",
            "INTUNE_CLIENT_ID": "00000000-0000-0000-0000-000000000002",
            "INTUNE_CLIENT_SECRET": SECRET,
            "INTUNE_APP_WINDOWS": APP_MSI,
            "INTUNE_APP_MACOS": APP_DMG,
            "INTUNE_GRAPH_BASE": f"{fake.base}/beta",
            "INTUNE_LOGIN_BASE": f"{fake.base}/login",
            "QUIVER_RELEASE_BASE": f"{fake.base}/release",
        }
        umgebung.update(kwargs)
        return umgebung

    def run_main(self, fake: FakeIntune, *args: str, umgebung: dict[str, str] | None = None):
        aus, fehler = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(aus), contextlib.redirect_stderr(fehler):
            code = hochladen.main(
                ["--version", VERSION, *args],
                env=umgebung if umgebung is not None else self.env(fake),
            )
        return code, aus.getvalue() + fehler.getvalue()

    def mit_msi(self, ident=MSI_IDENT):
        return mock.patch.object(hochladen, "read_msi_identity", return_value=ident)

    def assertion_datei(self, inhalt: str = ASSERTION) -> pathlib.Path:
        """Eine Datei wie sie die Pipeline schreibt — mit Zeilenende."""
        ordner = tempfile.mkdtemp(prefix="quiver-assertion-")
        self.addCleanup(shutil.rmtree, ordner, ignore_errors=True)
        pfad = pathlib.Path(ordner) / "oidc-token"
        pfad.write_text(inhalt + "\n", encoding="utf-8")
        return pfad

    def ohne_secret(self, fake: FakeIntune, **kwargs) -> dict[str, str]:
        umgebung = self.env(fake, **kwargs)
        umgebung.pop("INTUNE_CLIENT_SECRET", None)
        return umgebung

    def token_felder(self, fake: FakeIntune) -> dict[str, str]:
        """Der Rumpf der Anmeldung, den der Fake gesehen hat."""
        anfrage = next(
            r for r in fake.requests if r["method"] == "POST" and r["path"].endswith("/token")
        )
        return dict(urllib.parse.parse_qsl(anfrage["body"].decode()))

    def entschluesselt(self, fake: FakeIntune) -> bytes:
        """Was tatsächlich im Blob-Speicher liegt, mit den Angaben entschlüsselt."""
        file_id = next(iter(fake.files))
        angaben = fake.commit_bodies[0]["fileEncryptionInfo"]
        return hochladen.decrypt_blob(fake.uploaded(file_id), hochladen.FileEncryption.from_graph(angaben))

    # -------------------------------------------------------- voller Ablauf

    def test_windows_aktualisiert_und_patch_koerper(self) -> None:
        fake = self.fake()
        with self.mit_msi():
            code, text = self.run_main(fake, "--only", "windows")
        self.assertEqual(code, 0, text)
        self.assertIn("windows: aktualisiert 0.9.0 → 0.12.0", text)

        self.assertEqual(len(fake.patches), 1)
        rumpf = fake.patches[0]
        self.assertEqual(
            rumpf,
            {
                "@odata.type": "#microsoft.graph.windowsMobileMSI",
                "appId": APP_MSI,
                "committedContentVersion": "1",
                "fileName": MSI_NAME,
                "productCode": MSI_IDENT.product_code,
                "productVersion": VERSION,
                "identityVersion": VERSION,
            },
        )
        # Nichts anderes als Inhalt und Fassung.
        for feld in ("displayName", "description", "categories", "assignments", "ignoreVersionDetection"):
            self.assertNotIn(feld, rumpf)

        # Der hochgeladene Inhalt ist das verschlüsselte MSI.
        self.assertEqual(self.entschluesselt(fake), assets(VERSION)[MSI_NAME])
        angaben = fake.commit_bodies[0]["fileEncryptionInfo"]
        self.assertEqual(angaben["fileDigestAlgorithm"], "SHA256")
        self.assertEqual(
            angaben["fileDigest"],
            __import__("base64").b64encode(hashlib.sha256(assets(VERSION)[MSI_NAME]).digest()).decode(),
        )

    def test_macos_aktualisiert_und_patch_koerper(self) -> None:
        fake = self.fake()
        code, text = self.run_main(fake, "--only", "macos")
        self.assertEqual(code, 0, text)
        self.assertIn("macos: aktualisiert 0.9.0 → 0.12.0", text)

        rumpf = fake.patches[0]
        self.assertEqual(rumpf["primaryBundleId"], "de.weppelmann.mcp-quiver")
        self.assertEqual(rumpf["primaryBundleVersion"], VERSION)
        self.assertEqual(rumpf["fileName"], DMG_NAME)
        self.assertEqual(
            rumpf["includedApps"],
            [
                {
                    "@odata.type": "#microsoft.graph.macOSIncludedApp",
                    "bundleId": "de.weppelmann.mcp-quiver",
                    "bundleVersion": VERSION,
                }
            ],
        )
        self.assertEqual(self.entschluesselt(fake), assets(VERSION)[DMG_NAME])

    def test_beide_plattformen_in_einem_lauf(self) -> None:
        fake = self.fake()
        with self.mit_msi():
            code, text = self.run_main(fake)
        self.assertEqual(code, 0, text)
        self.assertIn(f"windows: aktualisiert 0.9.0 → {VERSION}", text)
        self.assertIn(f"macos: aktualisiert 0.9.0 → {VERSION}", text)
        self.assertEqual({r["appId"] for r in fake.patches}, {APP_MSI, APP_DMG})

    # ---------------------------------------------------------- Idempotenz

    def test_schon_aktuell_schreibt_nichts(self) -> None:
        fake = self.fake(apps={APP_MSI: msi_app(VERSION), APP_DMG: dmg_app(VERSION)})
        with self.mit_msi():
            code, text = self.run_main(fake)
        self.assertEqual(code, 0, text)
        self.assertIn(f"windows: schon aktuell ({VERSION})", text)
        self.assertIn(f"macos: schon aktuell ({VERSION})", text)
        self.assertEqual(fake.writes(), [])
        self.assertEqual(fake.patches, [])
        self.assertEqual(fake.content_versions, [])

    def test_neuere_fassung_in_intune_bleibt_stehen(self) -> None:
        fake = self.fake(apps={APP_MSI: msi_app("0.13.0"), APP_DMG: dmg_app("0.13.0")})
        with self.mit_msi():
            code, text = self.run_main(fake)
        self.assertEqual(code, 0, text)
        self.assertIn("schon aktuell (0.13.0, neuer als 0.12.0)", text)
        self.assertEqual(fake.writes(), [])

    # -------------------------------------------------------------- Fehler

    def test_falscher_app_typ_bricht_ab(self) -> None:
        # Die Windows-appId trägt eine macOS-App — der Typ muss auffallen.
        fake = self.fake(apps={APP_MSI: dmg_app(id=APP_MSI)})
        code, text = self.run_main(fake, "--only", "windows")
        self.assertEqual(code, 1, text)
        self.assertIn("windows: Fehler:", text)
        self.assertIn("#microsoft.graph.macOSDmgApp", text)
        self.assertEqual(fake.writes(), [])

    def test_falsche_pruefsumme_bricht_ab(self) -> None:
        falsch = f"{'0' * 64}  {MSI_NAME}\n{'1' * 64}  {DMG_NAME}\n"
        fake = self.fake(checksums=falsch)
        with self.mit_msi():
            code, text = self.run_main(fake, "--only", "windows")
        self.assertEqual(code, 1, text)
        self.assertIn("Prüfsumme", text)
        self.assertEqual(fake.writes(), [])

    def test_fehlende_pruefsumme_bricht_ab(self) -> None:
        fake = self.fake(checksums=f"{'0' * 64}  irgendwas.msi\n")
        code, text = self.run_main(fake, "--only", "macos")
        self.assertEqual(code, 1, text)
        self.assertIn("steht nicht in SHA256SUMS", text)

    def test_commitfilefailed_ist_ein_fehler(self) -> None:
        fake = self.fake(commit_state="commitFileFailed")
        with self.mit_msi():
            code, text = self.run_main(fake, "--only", "windows")
        self.assertEqual(code, 1, text)
        self.assertIn("commitFileFailed", text)
        self.assertIn("windows: Fehler:", text)
        self.assertEqual(fake.patches, [])

    def test_msi_mit_anderer_version_bricht_ab(self) -> None:
        fake = self.fake()
        with self.mit_msi(hochladen.PackageIdentity(version="0.11.0", product_code="{...}")):
            code, text = self.run_main(fake, "--only", "windows")
        self.assertEqual(code, 1, text)
        self.assertIn("falsches Paket", text)
        self.assertEqual(fake.writes(), [])

    def test_fehlende_umgebung_nennt_die_variable(self) -> None:
        fake = self.fake()
        umgebung = self.env(fake)
        del umgebung["INTUNE_CLIENT_SECRET"]
        code, text = self.run_main(fake, umgebung=umgebung)
        self.assertEqual(code, 1, text)
        self.assertIn("INTUNE_CLIENT_SECRET", text)

    def test_unbekannte_version_wird_abgewiesen(self) -> None:
        fake = self.fake()
        aus = io.StringIO()
        with contextlib.redirect_stdout(aus), contextlib.redirect_stderr(aus):
            code = hochladen.main(["--version", "neueste"], env=self.env(fake))
        self.assertEqual(code, 1)
        self.assertIn("--version", aus.getvalue())

    # ------------------------------------------------------------ Probelauf

    def test_dry_run_schreibt_nichts(self) -> None:
        fake = self.fake()
        with self.mit_msi():
            code, text = self.run_main(fake, "--dry-run")
        self.assertEqual(code, 0, text)
        self.assertIn("Probelauf", text)
        self.assertIn("productVersion", text)
        self.assertIn(f"Probelauf: würde 0.9.0 → {VERSION} heben", text)
        self.assertEqual(fake.writes(), [])
        self.assertEqual(fake.patches, [])
        self.assertEqual(fake.commit_bodies, [])

    # ------------------------------------------------------------ Blöcke

    def test_mehrere_bloecke_ergeben_dasselbe_paket(self) -> None:
        alt = hochladen.BLOCK_SIZE
        hochladen.BLOCK_SIZE = 512
        self.addCleanup(setattr, hochladen, "BLOCK_SIZE", alt)
        fake = self.fake()
        with self.mit_msi():
            code, text = self.run_main(fake, "--only", "windows")
        self.assertEqual(code, 0, text)
        file_id = next(iter(fake.files))
        self.assertGreater(len(fake.uploads[file_id]["order"]), 1)
        self.assertEqual(self.entschluesselt(fake), assets(VERSION)[MSI_NAME])

    def test_alte_sas_wird_erneuert(self) -> None:
        hochladen.SAS_RENEW_AFTER = 0.0
        alt = hochladen.BLOCK_SIZE
        hochladen.BLOCK_SIZE = 512
        self.addCleanup(setattr, hochladen, "BLOCK_SIZE", alt)
        fake = self.fake()
        with self.mit_msi():
            code, text = self.run_main(fake, "--only", "windows")
        self.assertEqual(code, 0, text)
        self.assertGreater(fake.renewals, 0)
        self.assertIn("neue Adresse", text)
        self.assertEqual(self.entschluesselt(fake), assets(VERSION)[MSI_NAME])

    def test_wartet_auf_die_upload_adresse(self) -> None:
        fake = self.fake(files_ready_after=2)
        with self.mit_msi():
            code, text = self.run_main(fake, "--only", "windows")
        self.assertEqual(code, 0, text)
        abrufe = [r for r in fake.requests if r["method"] == "GET" and "/files/" in r["path"]]
        self.assertGreaterEqual(len(abrufe), 3)

    # ---------------------------------------------------------- Geheimnisse

    def test_ausgabe_enthaelt_kein_secret_und_keine_sas(self) -> None:
        fake = self.fake()
        # Beides gesetzt: die Föderation gewinnt, gedruckt werden darf keins.
        umgebung = self.env(fake, INTUNE_CLIENT_ASSERTION=ASSERTION)
        with self.mit_msi():
            code, text = self.run_main(fake, umgebung=umgebung)
        self.assertEqual(code, 0, text)
        self.assertNotIn(SECRET, text)
        self.assertNotIn(ASSERTION, text)
        self.assertNotIn("GEHEIM-1234", text)
        self.assertNotIn("sig=", text)
        self.assertNotIn("sv=2024", text)

    def test_ausgabe_enthaelt_auch_bei_fehlern_keine_sas(self) -> None:
        # Ohne Blocklisten-Abschluss scheitert der letzte Schritt; die
        # Adresse darf trotzdem nirgends auftauchen.
        fake = self.fake(commit_state="commitFileFailed")
        with self.mit_msi():
            code, text = self.run_main(fake, "--only", "windows")
        self.assertEqual(code, 1)
        for geheim in (SECRET, "GEHEIM-1234", "sig=", TOKEN):
            self.assertNotIn(geheim, text)

    # ----------------------------------------------------------- Anmeldung

    def test_token_wird_per_client_credentials_geholt(self) -> None:
        fake = self.fake()
        token = hochladen.fetch_token(
            "00000000-0000-0000-0000-000000000001",
            "00000000-0000-0000-0000-000000000002",
            SECRET,
            login_base=f"{fake.base}/login",
        )
        self.assertEqual(token, TOKEN)
        anfrage = next(r for r in fake.requests if r["path"].endswith("/token"))
        felder = dict(urllib.parse.parse_qsl(anfrage["body"].decode()))
        self.assertEqual(felder["grant_type"], "client_credentials")
        self.assertEqual(felder["scope"], hochladen.SCOPE)
        self.assertEqual(felder["client_secret"], SECRET)
        self.assertNotIn("client_assertion", felder)
        # Der Token geht als Bearer an Graph, nie in die Ausgabe.
        hochladen.Graph(token, f"{fake.base}/beta").call(
            "GET", f"/deviceAppManagement/mobileApps/{APP_MSI}"
        )
        self.assertIn(f"Bearer {TOKEN}", {r["authorization"] for r in fake.requests if r["authorization"]})

    # ------------------------------------------- Anmeldung ohne Secret

    def test_assertion_aus_der_datei(self) -> None:
        fake = self.fake()
        umgebung = self.ohne_secret(fake, INTUNE_CLIENT_ASSERTION_FILE=str(self.assertion_datei()))
        with self.mit_msi():
            code, text = self.run_main(fake, "--only", "windows", umgebung=umgebung)
        self.assertEqual(code, 0, text)
        felder = self.token_felder(fake)
        self.assertEqual(felder["client_assertion"], ASSERTION)  # ohne Zeilenende
        self.assertEqual(felder["client_assertion_type"], ASSERTION_TYPE)
        self.assertEqual(felder["grant_type"], "client_credentials")
        self.assertEqual(felder["scope"], hochladen.SCOPE)
        # Kein Secret in der Anfrage — der ganze Sinn der Föderation.
        self.assertNotIn("client_secret", felder)
        self.assertIn("föderiertes Token", text)

    def test_assertion_aus_der_variable(self) -> None:
        fake = self.fake()
        umgebung = self.ohne_secret(fake, INTUNE_CLIENT_ASSERTION=ASSERTION)
        with self.mit_msi():
            code, text = self.run_main(fake, "--only", "windows", umgebung=umgebung)
        self.assertEqual(code, 0, text)
        felder = self.token_felder(fake)
        self.assertEqual(felder["client_assertion"], ASSERTION)
        self.assertEqual(felder["client_assertion_type"], ASSERTION_TYPE)
        self.assertNotIn("client_secret", felder)
        self.assertNotIn(ASSERTION, text)

    def test_datei_geht_vor_der_variable(self) -> None:
        # Die Datei hält das Token aus der Prozessumgebung heraus.
        fake = self.fake()
        umgebung = self.ohne_secret(
            fake,
            INTUNE_CLIENT_ASSERTION_FILE=str(self.assertion_datei()),
            INTUNE_CLIENT_ASSERTION=ASSERTION_VAR,
        )
        with self.mit_msi():
            code, text = self.run_main(fake, "--only", "windows", umgebung=umgebung)
        self.assertEqual(code, 0, text)
        felder = self.token_felder(fake)
        self.assertEqual(felder["client_assertion"], ASSERTION)
        self.assertNotIn(ASSERTION_VAR, text)

    def test_assertion_geht_vor_dem_secret(self) -> None:
        fake = self.fake()
        umgebung = self.env(fake, INTUNE_CLIENT_ASSERTION=ASSERTION)
        with self.mit_msi():
            code, text = self.run_main(fake, "--only", "windows", umgebung=umgebung)
        self.assertEqual(code, 0, text)
        felder = self.token_felder(fake)
        self.assertEqual(felder["client_assertion"], ASSERTION)
        self.assertNotIn("client_secret", felder)
        self.assertNotIn(SECRET, text)

    def test_ohne_zugangsdaten_nennt_beide_wege(self) -> None:
        fake = self.fake()
        umgebung = self.ohne_secret(fake)
        code, text = self.run_main(fake, umgebung=umgebung)
        self.assertEqual(code, 1, text)
        self.assertIn("INTUNE_CLIENT_ASSERTION_FILE", text)
        self.assertIn("INTUNE_CLIENT_ASSERTION", text)
        self.assertIn("INTUNE_CLIENT_SECRET", text)
        self.assertFalse([r for r in fake.requests if r["path"].endswith("/token")])

    def test_unlesbare_assertion_datei_nennt_den_pfad(self) -> None:
        fake = self.fake()
        fehlt = self.assertion_datei().parent / "gibt-es-nicht"
        umgebung = self.ohne_secret(fake, INTUNE_CLIENT_ASSERTION_FILE=str(fehlt))
        code, text = self.run_main(fake, umgebung=umgebung)
        self.assertEqual(code, 1, text)
        self.assertIn("INTUNE_CLIENT_ASSERTION_FILE", text)
        self.assertIn("nicht lesbar", text)
        self.assertFalse([r for r in fake.requests if r["path"].endswith("/token")])

    def test_abgelehnte_assertion_nennt_ursache_und_kennung(self) -> None:
        fake = self.fake()
        with self.assertRaises(hochladen.UploadError) as fehler:
            hochladen.fetch_token(
                "00000000-0000-0000-0000-000000000001",
                "00000000-0000-0000-0000-000000000002",
                assertion=ASSERTION_EXPIRED,
                login_base=f"{fake.base}/login",
            )
        meldung = str(fehler.exception)
        self.assertIn("AADSTS700024", meldung)
        # Gekürzt, aber die Kennungen bleiben: ohne sie findet der Anbieter nichts.
        self.assertIn("Trace ID:", meldung)
        self.assertIn("Correlation ID:", meldung)
        self.assertNotIn("Fülltext, damit" * 5, meldung)
        self.assertLess(len(meldung), 700)
        self.assertNotIn(ASSERTION_EXPIRED, hochladen._scrub(meldung))

    def test_lange_fehlerbeschreibung_wird_gekuerzt(self) -> None:
        lang = "AADSTS90000: " + "x" * 900 + (
            " Trace ID: 00000000-0000-0000-0000-0000000000aa "
            "Correlation ID: 00000000-0000-0000-0000-0000000000bb Timestamp: 2026-01-01 00:00:00Z"
        )
        kurz = hochladen._kurz(lang)
        self.assertLess(len(kurz), len(lang))
        self.assertTrue(kurz.startswith("AADSTS90000:"))
        for kennung in ("Trace ID:", "Correlation ID:", "0000000000bb"):
            self.assertIn(kennung, kurz)

    def test_kurze_fehlerbeschreibung_bleibt_ganz(self) -> None:
        kurz = "AADSTS7000215: Invalid client secret provided."
        self.assertEqual(hochladen._kurz(kurz), kurz)

    def test_abgelehnte_anmeldung_nennt_die_ursache(self) -> None:
        fake = self.fake()
        with self.assertRaises(hochladen.UploadError) as fehler:
            hochladen.fetch_token("t", "c", "falsch", login_base=f"{fake.base}/login")
        self.assertIn("AADSTS7000215", str(fehler.exception))
        self.assertNotIn("falsch", hochladen._scrub(str(fehler.exception)))


if __name__ == "__main__":
    unittest.main()


class ManifestTest(unittest.TestCase):
    """Das MSI-Manifest, das Intune beim Anlegen der Datei verlangt."""

    def test_benutzerkontext(self) -> None:
        ident = hochladen.PackageIdentity(version="1.2.3", product_code="{A}", upgrade_code="{B}")
        xml = base64.b64decode(hochladen.msi_manifest(ident, {"useDeviceContext": False})).decode()
        self.assertIn('MsiExecutionContext="User"', xml)
        self.assertIn('MsiUpgradeCode="{B}"', xml)
        self.assertIn('MsiIsUserInstall="true"', xml)

    def test_geraetekontext(self) -> None:
        ident = hochladen.PackageIdentity(version="1.2.3", upgrade_code="{B}")
        xml = base64.b64decode(hochladen.msi_manifest(ident, {"useDeviceContext": True})).decode()
        self.assertIn('MsiExecutionContext="System"', xml)

    def test_ohne_upgrade_code_klarer_fehler(self) -> None:
        with self.assertRaises(hochladen.UploadError):
            hochladen.msi_manifest(hochladen.PackageIdentity(version="1.2.3"), {})

