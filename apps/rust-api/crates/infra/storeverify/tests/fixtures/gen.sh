#!/bin/sh
# Regenerates the App Store test PKI: a stand-in for the Apple chain (root, WWDR-like
# intermediate with Apple's marker 1.2.840.113635.100.6.2.1, leaf with 1.2.840.113635.100.6.11.1),
# plus an API key (.p8) and signed samples. No secrets: every key here is throwaway.
# Apple's own root (AppleRootCA-G3) is public but the leaf keys that sign real payloads are not,
# so recorded Apple payloads cannot be produced offline; the chain shape is the same (ES256, x5c of 3).
set -eu
cd "$(dirname "$0")"
D=36500
mk() { openssl ecparam -name prime256v1 -genkey -noout -out "$1.key"; }
mk root; mk inter; mk leaf; mk other_root
openssl req -x509 -new -key root.key -sha256 -days $D -subj "/CN=Test Apple Root CA" \
  -addext "basicConstraints=critical,CA:TRUE" -out root.pem
openssl req -x509 -new -key other_root.key -sha256 -days $D -subj "/CN=Other Root CA" \
  -addext "basicConstraints=critical,CA:TRUE" -out other_root.pem
openssl req -new -key inter.key -subj "/CN=Test WWDR" -out inter.csr
printf 'basicConstraints=critical,CA:TRUE\n1.2.840.113635.100.6.2.1=ASN1:NULL\n' > inter.ext
openssl x509 -req -in inter.csr -CA root.pem -CAkey root.key -CAcreateserial -sha256 -days $D -extfile inter.ext -out inter.pem
openssl req -new -key leaf.key -subj "/CN=Test Prod ECC Mac App Store Receipt Signing" -out leaf.csr
printf '1.2.840.113635.100.6.11.1=ASN1:NULL\n' > leaf.ext
openssl x509 -req -in leaf.csr -CA inter.pem -CAkey inter.key -CAcreateserial -sha256 -days 3650 -extfile leaf.ext -out leaf.pem
# leaf without the marker
openssl x509 -req -in leaf.csr -CA inter.pem -CAkey inter.key -CAcreateserial -sha256 -days 3650 -out leaf_nomarker.pem
for n in root other_root inter leaf leaf_nomarker; do openssl x509 -in $n.pem -outform DER | base64 | tr -d '\n' > $n.der.b64; done
# the .p8 key (PKCS#8 EC)
openssl pkcs8 -topk8 -nocrypt -in root.key -out api.p8 2>/dev/null
openssl pkcs8 -topk8 -nocrypt -in leaf.key -out leaf.p8
rm -f leaf.key *.csr *.ext *.srl root.key other_root.key inter.key
# Throwaway RSA key standing in for the Google service account (and for Google's ID-token key).
[ -f google_sa.pem ] || openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out google_sa.pem
openssl pkey -in google_sa.pem -pubout -out google_sa.pub.pem
