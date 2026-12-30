# Plumora to try, in a browser: ghcr.io/thirawat27/plumora. .github/workflows/docker.yml puts the packages of all
# distributions into the folder packages/ beside this file and builds it; docker/start says what it can do.
FROM debian:trixie
ARG TARGETARCH
COPY packages/ /packages/
COPY start /usr/local/bin/try-plumora
# wayvnc shows the desktop, and noVNC is the page that a browser opens. The other programs are for trying it.
RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        "$(ls /packages/plumora_*_"$TARGETARCH".deb | grep -vE -- '-(ubuntu|forky)')" \
        dbus-x11 firefox-esr fonts-noto-color-emoji galculator locales-all mousepad novnc ristretto wayvnc websockify \
        xfce4-taskmanager \
    && rm -rf /var/lib/apt/lists/* \
    && echo '<meta http-equiv="refresh" content="0; url=vnc.html?autoconnect=true&resize=remote">' > /usr/share/novnc/index.html \
    && useradd --create-home --uid 1000 --shell /bin/bash plum
USER plum
WORKDIR /home/plum
ENV LANG=en_US.UTF-8
EXPOSE 6080
ENTRYPOINT ["try-plumora"]
CMD ["try"]
