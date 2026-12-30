#!/usr/bin/env bash
exec bash "$(dirname -- "$0")/lib/launch.sh" bench 0 "$@"
