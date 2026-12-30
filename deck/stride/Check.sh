#!/usr/bin/env bash
exec bash "$(dirname -- "$0")/lib/stride.sh" check check "$@"
