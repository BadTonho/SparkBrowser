#!/usr/bin/env bash
# Turns the folder of release files into a flat APT repository: Packages, Packages.gz, Release,
# InRelease and Release.gpg next to the .deb. The release workflow uploads them with it.
#
# APT_GPG_PRIVATE_KEY holds the armored private key (no passphrase). The signature is checked
# against the public key shipped in the .deb, so a swapped key fails here and not on users' machines.
set -euo pipefail

dir="${1:?usage: apt-repo.sh <folder with the .deb>}"
public_key="${APT_PUBLIC_KEY:-src-tauri/resources/linux/spark-archive-keyring.asc}"
test -n "${APT_GPG_PRIVATE_KEY:-}" || { echo "The APT_GPG_PRIVATE_KEY secret is missing." >&2; exit 1; }
test -s "$public_key" || { echo "Public key not found: $public_key" >&2; exit 1; }
ls "$dir"/*.deb > /dev/null

work="$(mktemp -d)"
trap 'GNUPGHOME="$work/gnupg" gpgconf --kill all 2>/dev/null || true; rm -rf "$work"' EXIT
mkdir -m 700 "$work/gnupg" "$work/index"

(cd "$dir" && apt-ftparchive packages .) > "$work/index/Packages"
grep -q '^Package: ' "$work/index/Packages"
gzip -9nk "$work/index/Packages"
apt-ftparchive -o APT::FTPArchive::Release::Origin=Spark -o APT::FTPArchive::Release::Label=Spark \
  release "$work/index" > "$work/Release"

export GNUPGHOME="$work/gnupg"
printf '%s\n' "$APT_GPG_PRIVATE_KEY" | gpg --batch --quiet --import
gpg --batch --yes --clearsign --digest-algo SHA256 -o "$work/InRelease" "$work/Release"
gpg --batch --yes --armor --detach-sign --digest-algo SHA256 -o "$work/Release.gpg" "$work/Release"
gpg --batch --yes --dearmor -o "$work/public.gpg" "$public_key"
gpgv --keyring "$work/public.gpg" "$work/InRelease" 2>/dev/null \
  || { echo "The private key does not match $public_key." >&2; exit 1; }

cp "$work/index/Packages" "$work/index/Packages.gz" "$work/Release" "$work/InRelease" "$work/Release.gpg" "$dir/"
