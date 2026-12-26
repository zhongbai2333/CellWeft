#!/bin/sh
# Preserve the original catalog command. The builder is shared with ./cw package.
set -eu
if [ "$(uname -s)" != Darwin ]; then echo 'Requires macOS and Xcode.' >&2; exit 2; fi
exec python3 "$(dirname "$0")/package-desktop.py" "$@"
