#!/bin/sh
# Adds Spark's APT repository (the files attached to the latest GitHub release), so that
# "apt upgrade" brings new versions. An existing file is never overwritten: whoever sets
# "Enabled: no" in it keeps the repository off.
set -e
sources=/etc/apt/sources.list.d/spark-browser.sources
if [ "$1" = "configure" ] && [ -d /etc/apt/sources.list.d ] && [ ! -e "$sources" ]; then
  cat > "$sources" <<'SOURCES'
# Spark updates. Add the line "Enabled: no" to turn them off.
Types: deb
URIs: https://github.com/BadTonho/SparkBrowser/releases/latest/download/
Suites: ./
Architectures: amd64
Signed-By: /usr/share/keyrings/spark-archive-keyring.asc
SOURCES
  chmod 644 "$sources"
fi
