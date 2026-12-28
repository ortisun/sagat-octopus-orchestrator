#!/usr/bin/env bash
# Keep the shell entry point used by the migration and release workflows.
set -euo pipefail
exec python3 "$(dirname "${BASH_SOURCE[0]}")/release-version.py" "$@"
