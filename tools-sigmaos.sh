#!/usr/bin/env bash
# SigmaOS interconnect hook for SigmaOS-debtags.
set -euo pipefail
cmd="${1:-status}"
case "$cmd" in
  status) echo "debtags: $(command -v debtags || echo 'sigmaos build pending')" ;;
  *) echo "usage: tools-sigmaos.sh {status}" >&2; exit 2 ;;
esac
