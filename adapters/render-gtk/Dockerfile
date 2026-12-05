FROM debian:trixie-slim
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
  python3-gi python3-gi-cairo python3-cairo python3-pil gir1.2-gtk-4.0 \
  xvfb xauth dbus-x11 fonts-dejavu-core fonts-inter-variable \
  && rm -rf /var/lib/apt/lists/*
WORKDIR /work
