#!/bin/sh
# Writes the checksums of all files in a folder, and signs them. Onyx uses no update without
# this signature.
#
#   UPDATE_KEY=<the private key> packaging/sign.sh <folder>
#   UPDATE_KEY=<the private key> packaging/sign.sh check      # only tries the key
#
# The private key is a secret of the repository on GitHub, made by make-key.sh.
set -eu

public=$(cd "$(dirname "$0")/.." && pwd)/slices/updates/logic/key.der
if [ ! -s "$public" ] || [ -z "${UPDATE_KEY:-}" ]; then
    echo "there is no key for updates yet: run packaging/make-key.sh, and commit the public half" >&2
    exit 1
fi

work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
(umask 077 && printf '%s\n' "$UPDATE_KEY" >"$work/key.pem")

if [ "$1" = check ]; then
    folder=$work/files
    mkdir "$folder"
    echo try >"$folder/try"
else
    folder=$1
fi

cd "$folder"
rm -f SHA256SUMS SHA256SUMS.sig
sha256sum -- * >"$work/sums"
mv "$work/sums" SHA256SUMS
openssl pkeyutl -sign -rawin -inkey "$work/key.pem" -in SHA256SUMS -out SHA256SUMS.sig
# With the half that is built into Onyx. Otherwise every copy would refuse the release.
openssl pkeyutl -verify -rawin -pubin -keyform DER -inkey "$public" \
    -in SHA256SUMS -sigfile SHA256SUMS.sig
