#!/bin/sh
# Compatibility entry point for existing automation.
exec "$(dirname "$0")/check-native.sh" "$@"
