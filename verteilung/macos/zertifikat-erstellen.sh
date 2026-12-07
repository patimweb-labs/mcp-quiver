#!/usr/bin/env bash
# Ein eigenes Code-Signing-Zertifikat für das macOS-Bündel erstellen – einmal,
# von Hand, auf dem eigenen Rechner. Kein Apple-Konto, keine Kosten.
#
#   verteilung/macos/zertifikat-erstellen.sh <ordner>
#
# Wozu: macOS merkt sich Freigaben (Datenschutz & Sicherheit, Schlüsselbund) an
# der Signatur. Ad hoc signiert ändert sie sich mit jedem Bau, und nach jedem
# Update muss quiver neu freigegeben werden. Mit diesem Zertifikat bleibt sie
# gleich, solange das Zertifikat gleich bleibt.
#
# Was es **nicht** tut: Gatekeeper vertraut dem Zertifikat nicht (dafür braucht
# es eine Apple Developer ID). Über Intune installiert spielt das keine Rolle.
#
# Ergebnis im <ordner> (Rechte 0600, Ordner 0700):
#   quiver-signatur.p12          Schlüssel und Zertifikat (mit Passwort)
#   quiver-signatur.p12.base64   dasselbe für das Repo-Secret MACOS_CERTIFICATE
#   quiver-signatur.passwort     das Passwort für MACOS_CERTIFICATE_PASSWORD
#   quiver-signatur.pem          nur das Zertifikat (öffentlich)
#
# Das Skript setzt **keine** Secrets. Es gibt am Ende die drei Befehle aus.
# Danach: .p12 und Passwort im Passwort-Manager sichern und den Ordner löschen.
# Geht der Schlüssel verloren, braucht es ein neues Zertifikat – und alle
# Freigaben müssen einmal neu erteilt werden.
set -euo pipefail

ordner=${1:-}
if [ -z "$ordner" ]; then
    echo "Aufruf: $0 <ordner>   (ein neuer, leerer Ordner)" >&2
    exit 2
fi
if [ -e "$ordner" ] && [ -n "$(ls -A "$ordner" 2>/dev/null)" ]; then
    echo "FEHLER: »${ordner}« ist nicht leer." >&2
    exit 1
fi
umask 077
mkdir -p "$ordner"
chmod 700 "$ordner"
cd "$ordner"

name="quiver Code Signing"
tage=3650
passwort=$(openssl rand -base64 30 | tr -d '\n/+=' | cut -c1-32)

cat >zertifikat.cnf <<EOF
[req]
distinguished_name = dn
prompt = no
x509_extensions = ext
[dn]
CN = $name
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
subjectKeyIdentifier = hash
EOF

openssl req -x509 -newkey rsa:3072 -nodes -keyout schluessel.pem \
    -out quiver-signatur.pem -days "$tage" -config zertifikat.cnf 2>/dev/null

# Das Schlüsselbund-Werkzeug von macOS liest nur die alte PKCS#12-Verschlüsselung
# (OpenSSL 3 und neuer schreiben sonst AES, und der Import scheitert mit „MAC
# verification failed“).
printf '%s' "$passwort" >quiver-signatur.passwort
openssl pkcs12 -export -inkey schluessel.pem -in quiver-signatur.pem \
    -name "$name" -out quiver-signatur.p12 \
    -passout file:quiver-signatur.passwort \
    -certpbe PBE-SHA1-3DES -keypbe PBE-SHA1-3DES -macalg sha1
openssl base64 -A -in quiver-signatur.p12 -out quiver-signatur.p12.base64
rm -f schluessel.pem zertifikat.cnf

# Die Kennung, mit der codesign das Zertifikat findet: der SHA-1-Fingerabdruck.
# Der Name allein genügt nicht, weil macOS dem Zertifikat nicht vertraut.
kennung=$(openssl x509 -in quiver-signatur.pem -noout -fingerprint -sha1 |
    sed 's/.*=//; s/://g')

cat <<EOF

Fertig: Zertifikat »${name}«, gültig $tage Tage.
SHA-1: $kennung

Repo-Secrets setzen (im Repo-Ordner, mit der GitHub-CLI):

  gh secret set MACOS_CERTIFICATE          < "$PWD/quiver-signatur.p12.base64"
  gh secret set MACOS_CERTIFICATE_PASSWORD < "$PWD/quiver-signatur.passwort"
  gh secret set MACOS_SIGNING_IDENTITY     --body "$kennung"

Danach quiver-signatur.p12 und das Passwort im Passwort-Manager sichern und
den Ordner »${PWD}« löschen.
EOF
