"""MSI-Angaben, Prüfsummen und Fassungsvergleich — ohne echten Mandanten."""

from __future__ import annotations

import pathlib
import subprocess
import sys
import unittest
from types import SimpleNamespace

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))

import hochladen  # noqa: E402

# Genau das, was `msiinfo export <msi> Property` schreibt: Spaltennamen,
# Spaltentypen, Tabellenname mit Schlüsseln, dann die Daten (`\r\n` am
# Zeilenende, Tabulator zwischen den Spalten).
MSIINFO = (
    "Property\tValue\r\n"
    "s72\tl0\r\n"
    "Property\tProperty\r\n"
    "ProductCode\t{9D409086-D3EB-4BD9-B064-224530B623D8}\r\n"
    "ProductVersion\t0.12.0\r\n"
    "UpgradeCode\t{6F1C2A54-3B7E-4C2A-9D1F-2C0E6B8F4A17}\r\n"
    "ProductName\tmcp-quiver\r\n"
)


def ergebnis(stdout: str = "", stderr: str = "", code: int = 0) -> SimpleNamespace:
    return SimpleNamespace(stdout=stdout, stderr=stderr, returncode=code)


class MsiTest(unittest.TestCase):
    def test_kopfzeile_wird_uebersprungen(self) -> None:
        werte = hochladen.parse_msiinfo_export(MSIINFO)
        self.assertEqual(werte["ProductCode"], "{9D409086-D3EB-4BD9-B064-224530B623D8}")
        self.assertEqual(werte["ProductVersion"], "0.12.0")
        # Weder Spaltennamen noch Typzeile dürfen als Wert landen.
        self.assertNotIn("Property", werte)
        self.assertNotIn("s72", werte)

    def test_ohne_vorlauf(self) -> None:
        werte = hochladen.parse_msiinfo_export("ProductVersion\t1.2.3\n")
        self.assertEqual(werte, {"ProductVersion": "1.2.3"})

    def test_leere_und_kaputte_zeilen_stoeren_nicht(self) -> None:
        werte = hochladen.parse_msiinfo_export("\nProductVersion\t1.2.3\nnur eine Spalte\n")
        self.assertEqual(werte, {"ProductVersion": "1.2.3"})

    def test_leere_werte_bleiben_leer(self) -> None:
        werte = hochladen.parse_msiinfo_export(MSIINFO + "ARPCOMMENTS\t\r\n")
        self.assertEqual(werte["ARPCOMMENTS"], "")

    def test_angaben_aus_dem_msi(self) -> None:
        aufrufe: list[list[str]] = []

        def run(befehl, **kwargs):
            aufrufe.append(befehl)
            return ergebnis(MSIINFO)

        ident = hochladen.read_msi_identity(
            pathlib.Path("quiver-0.12.0-windows-x86_64.msi"),
            run=run,
            which=lambda name: "/usr/bin/msiinfo",
        )
        self.assertEqual(ident.version, "0.12.0")
        self.assertEqual(ident.product_code, "{9D409086-D3EB-4BD9-B064-224530B623D8}")
        self.assertEqual(ident.upgrade_code, "{6F1C2A54-3B7E-4C2A-9D1F-2C0E6B8F4A17}")
        self.assertEqual(aufrufe[0][1:], ["export", "quiver-0.12.0-windows-x86_64.msi", "Property"])

    def test_fehlendes_msiinfo_nennt_das_paket(self) -> None:
        with self.assertRaises(hochladen.UploadError) as fehler:
            hochladen.read_msi_identity(
                pathlib.Path("x.msi"), run=lambda *a, **k: ergebnis(), which=lambda name: None
            )
        self.assertIn("msitools", str(fehler.exception))

    def test_msiinfo_fehler_wird_zur_meldung(self) -> None:
        with self.assertRaises(hochladen.UploadError) as fehler:
            hochladen.read_msi_identity(
                pathlib.Path("x.msi"),
                run=lambda *a, **k: ergebnis(stderr="nicht lesbar\n", code=1),
                which=lambda name: "/usr/bin/msiinfo",
            )
        self.assertIn("nicht lesbar", str(fehler.exception))

    def test_ohne_productcode_abbruch(self) -> None:
        with self.assertRaises(hochladen.UploadError):
            hochladen.read_msi_identity(
                pathlib.Path("x.msi"),
                run=lambda *a, **k: ergebnis("ProductVersion\t1.0.0\n"),
                which=lambda name: "/usr/bin/msiinfo",
            )

    def test_aufruf_scheitert_wirklich_wenn_msiinfo_fehlt(self) -> None:
        """Ohne Werkzeug gibt es keine Ausrede: es wird nicht still geraten."""
        if hochladen.shutil.which("msiinfo"):
            self.skipTest("msitools ist installiert")
        with self.assertRaises(hochladen.UploadError):
            hochladen.read_msi_identity(pathlib.Path("x.msi"))


class DmgTest(unittest.TestCase):
    def test_bundle_id_und_version(self) -> None:
        ident = hochladen.read_dmg_identity(
            pathlib.Path("quiver-0.12.0-macos-arm64.dmg"), "0.12.0"
        )
        self.assertEqual(ident.bundle_id, "de.weppelmann.mcp-quiver")
        self.assertEqual(ident.version, "0.12.0")

    def test_falscher_dateiname_abbruch(self) -> None:
        with self.assertRaises(hochladen.UploadError):
            hochladen.read_dmg_identity(pathlib.Path("quiver-0.11.0-macos-arm64.dmg"), "0.12.0")


class ChecksumsTest(unittest.TestCase):
    def test_liest_sha256sums(self) -> None:
        summen = hochladen.parse_checksums(
            "a" * 64 + "  quiver-0.12.0-windows-x86_64.msi\n"
            + "b" * 64 + " *quiver-0.12.0-macos-arm64.dmg\r\n"
            + "\n"
            + "keine Prüfsumme\n"
        )
        self.assertEqual(summen["quiver-0.12.0-windows-x86_64.msi"], "a" * 64)
        self.assertEqual(summen["quiver-0.12.0-macos-arm64.dmg"], "b" * 64)
        self.assertEqual(len(summen), 2)

    def test_zeitstempel_und_kommentare_werden_ignoriert(self) -> None:
        self.assertEqual(hochladen.parse_checksums("# nur ein Kommentar\n"), {})


class VersionTest(unittest.TestCase):
    def test_vergleicht_zahlen_nicht_text(self) -> None:
        self.assertEqual(hochladen.compare_versions("0.9.0", "0.12.0"), -1)
        self.assertEqual(hochladen.compare_versions("0.12.0", "0.12.0"), 0)
        self.assertEqual(hochladen.compare_versions("0.13.0", "0.12.0"), 1)
        self.assertTrue(hochladen.same_version("0.12.0", "0.12"))
        self.assertTrue(hochladen.same_version(None, None))

    def test_unbekanntes_format_vergleicht_als_text(self) -> None:
        self.assertEqual(hochladen.compare_versions("1.0.0-beta", "1.0.0"), 1)
        self.assertFalse(hochladen.same_version("1.0.0-beta", "1.0.0"))


class ScrubTest(unittest.TestCase):
    def test_sas_adresse_wird_gekuerzt(self) -> None:
        text = hochladen._scrub("Fehler bei https://blob.example.test/a/b?sv=1&sig=GEHEIM weiter")
        self.assertNotIn("sig=", text)
        self.assertNotIn("GEHEIM", text)
        self.assertIn("https://blob.example.test/a/b", text)

    def test_gemerkte_geheimnisse_verschwinden(self) -> None:
        hochladen.register_secret("super-geheim")
        self.assertNotIn("super-geheim", hochladen._scrub("Wert super-geheim im Text"))


if __name__ == "__main__":
    unittest.main()
