#!/bin/sh
# Makes the key that signs updates. Once, for the whole life of Onyx.
#
#   packaging/make-key.sh [<file for the private key>]
#
# The private half goes into a file outside of the repository, and to GitHub as the secret
# UPDATE_KEY. The public half goes into the repository. Whoever has the private half can give
# every user a program of their choice, and without it nobody can update any more.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
public=$root/slices/updates/logic/key.der
private=${1:-$HOME/onyx-update-key.pem}

if [ -s "$public" ]; then
    echo "there is a key already. With another one, no installed copy could update any more." >&2
    exit 1
fi
if [ -e "$private" ]; then
    echo "$private is there already, and is not replaced" >&2
    exit 1
fi

(umask 077 && openssl genpkey -algorithm ed25519 -out "$private")
if [ -z "${ONYX_ONLY_LOCAL:-}" ]; then
    (cd "$root" && gh secret set UPDATE_KEY <"$private")
fi
openssl pkey -in "$private" -pubout -outform DER -out "$public"

echo "The private key is in $private."
echo "Keep a copy where it cannot get lost, such as a password manager, then delete the file."
echo "Commit slices/updates/logic/key.der, which is the public half."
