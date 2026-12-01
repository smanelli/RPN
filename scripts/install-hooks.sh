#!/usr/bin/env bash
# Aggancia gli hook versionati (.githooks/) a questo clone. Da lanciare una volta per clone
# (Git non versiona la configurazione di core.hooksPath).
set -euo pipefail
cd "$(dirname "$0")/.."

git config core.hooksPath .githooks
chmod +x .githooks/* scripts/*.sh

echo "core.hooksPath = $(git config --get core.hooksPath)"
echo "Da adesso ogni commit esegue scripts/check.sh (fmt, clippy, test)."
echo "Per disinstallare:  git config --unset core.hooksPath"
