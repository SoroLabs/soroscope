#!/usr/bin/env bash
set -euo pipefail
forbidden=$(git ls-files '*.tsbuildinfo' '* copy.*' 'web/*.rs' '__pycache__/*' '*.pyc' '.DS_Store' 'Thumbs.db')
if [ -n "$forbidden" ]; then
  echo "ERROR: Forbidden tracked artifacts found:"
  echo "$forbidden"
  exit 1
fi
echo "OK: No forbidden tracked artifacts found."