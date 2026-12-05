#!/bin/sh
# Removes the repository added by deb-postinst.sh when Spark is removed, never on an upgrade.
set -e
if [ "$1" = "remove" ] || [ "$1" = "purge" ]; then
  rm -f /etc/apt/sources.list.d/spark-browser.sources
fi
