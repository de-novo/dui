#!/bin/bash
# User-local GTK 4.24.1 probe. Does not upgrade the host or publish a port.
set -eu
cd "$(dirname "$0")"
exec python3 ./session.py
