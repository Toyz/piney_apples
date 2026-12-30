#!/usr/bin/env bash
exec bash "$(dirname -- "$0")/lib/shadow.sh" play shadows "$@"
