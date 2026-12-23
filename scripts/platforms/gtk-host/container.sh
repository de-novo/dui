#!/bin/sh
# Runs the host in a container of a named Fedora release, on a Linux machine with Docker.
#   container.sh OUT [host.py options]     DUI_GTK_IMAGE names another image
set -eu
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)
shift
image=${DUI_GTK_IMAGE:-registry.fedoraproject.org/fedora:45}
sudo docker run --rm -v "$here:/host:ro" -v "$out:/out" "$image" sh /host/run.sh /out "$@"
sudo chown -R "$(id -u):$(id -g)" "$out"
