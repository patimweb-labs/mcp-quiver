"""Verschlüsselung: Format, MAC, Datei-Digest und Rundlauf."""

from __future__ import annotations

import hashlib
import hmac
import pathlib
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))

import hochladen  # noqa: E402


class EncryptionTest(unittest.TestCase):
    def setUp(self) -> None:
        self.ordner = tempfile.TemporaryDirectory()
        self.addCleanup(self.ordner.cleanup)
        self.pfad = pathlib.Path(self.ordner.name)
        self.original = bytes(range(200)) * 7  # 1400 Bytes, kein Vielfaches von 16
        self.quelle = self.pfad / "original.bin"
        self.quelle.write_bytes(self.original)
        self.ziel = self.pfad / "original.bin.enc"
        self.info = hochladen.encrypt_file(self.quelle, self.ziel)
        self.blob = self.ziel.read_bytes()

    def test_format_mac_iv_ciphertext(self) -> None:
        """MAC (32) ‖ IV (16) ‖ Ciphertext, Ciphertext blockweise."""
        self.assertEqual(len(self.blob), 32 + 16 + len(self.blob[48:]))
        self.assertEqual(len(self.blob[48:]) % 16, 0)
        self.assertEqual(self.blob[:32], self.info.mac)
        self.assertEqual(self.blob[32:48], self.info.initialization_vector)
        self.assertEqual(len(self.info.key), 32)
        self.assertEqual(len(self.info.mac_key), 32)

    def test_padding_ist_pkcs7(self) -> None:
        """Ein voller Block kommt auch bei glattem Vielfachen dazu."""
        quelle = self.pfad / "glatt.bin"
        quelle.write_bytes(b"x" * 32)
        hochladen.encrypt_file(quelle, self.pfad / "glatt.enc")
        self.assertEqual((self.pfad / "glatt.enc").stat().st_size, 48 + 48)

    def test_mac_ist_hmac_ueber_iv_und_ciphertext(self) -> None:
        iv, cipher = self.blob[32:48], self.blob[48:]
        erwartet = hmac.new(self.info.mac_key, iv + cipher, hashlib.sha256).digest()
        self.assertTrue(hmac.compare_digest(self.blob[:32], erwartet))
        self.assertTrue(hmac.compare_digest(self.info.mac, erwartet))

    def test_file_digest_ist_sha256_des_originals(self) -> None:
        self.assertEqual(self.info.file_digest, hashlib.sha256(self.original).digest())
        self.assertEqual(self.info.to_graph()["fileDigestAlgorithm"], "SHA256")

    def test_entschluesseln_ergibt_das_original(self) -> None:
        self.assertEqual(hochladen.decrypt_blob(self.blob, self.info), self.original)

    def test_manipulierter_inhalt_faellt_am_mac_auf(self) -> None:
        kaputt = bytearray(self.blob)
        kaputt[-1] ^= 0xFF
        with self.assertRaises(hochladen.UploadError):
            hochladen.decrypt_blob(bytes(kaputt), self.info)
        falsche_iv = bytearray(self.blob)
        falsche_iv[40] ^= 0xFF
        with self.assertRaises(hochladen.UploadError):
            hochladen.decrypt_blob(bytes(falsche_iv), self.info)

    def test_graph_angaben_sind_base64(self) -> None:
        angaben = self.info.to_graph()
        self.assertEqual(
            set(angaben),
            {
                "@odata.type",
                "encryptionKey",
                "macKey",
                "initializationVector",
                "mac",
                "profileIdentifier",
                "fileDigest",
                "fileDigestAlgorithm",
            },
        )
        self.assertEqual(angaben["profileIdentifier"], "ProfileVersion1")
        self.assertEqual(hochladen.FileEncryption.from_graph(angaben), self.info)

    def test_ohne_openssl_klare_meldung(self) -> None:
        with mock.patch.object(hochladen.shutil, "which", return_value=None):
            with self.assertRaises(hochladen.UploadError) as fehler:
                hochladen.encrypt_file(self.quelle, self.pfad / "egal.enc")
        self.assertIn("openssl", str(fehler.exception))


if __name__ == "__main__":
    unittest.main()
