# syntax=docker/dockerfile:1
# A distribution with everything that building and testing Luminus needs. IMAGE says which one. See package/run.sh.
ARG IMAGE
FROM ${IMAGE}
COPY system.sh /package/
COPY needs /package/needs
# What was loaded for it is not needed again.
RUN sh /package/system.sh install build && rm -rf /var/lib/apt/lists/* /var/cache/pacman/pkg/* /var/cache/libdnf5/*
ENV PKG_CONFIG_PATH=/usr/lib/luminus/lib/pkgconfig:/usr/lib/luminus/share/pkgconfig
