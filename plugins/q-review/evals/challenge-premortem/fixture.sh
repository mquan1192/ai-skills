#!/usr/bin/env bash
# Copies the sample project of this case into the empty workspace of the run.
set -eu
cp -R "$(dirname "${BASH_SOURCE[0]}")/files/." .
