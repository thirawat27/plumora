# syntax=docker/dockerfile:1
# A distribution with everything that building and testing Luminus needs. IMAGE says which one. See package/run.sh.
ARG IMAGE
FROM ${IMAGE}
COPY system.sh /package/
COPY needs /package/needs
RUN sh /package/system.sh install build
ENV PKG_CONFIG_PATH=/usr/lib/luminus/lib/pkgconfig:/usr/lib/luminus/share/pkgconfig
