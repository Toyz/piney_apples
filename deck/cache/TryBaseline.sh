#!/usr/bin/env bash
exec bash "$(dirname -- "$0")/lib/cache.sh" trial baseline "$@"
