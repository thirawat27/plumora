# syntax=docker/dockerfile:1
# The containers in which Plumora is built and tried, the same file for all distributions: IMAGE says which one.
# `cargo plumora` uses it, from the folder of the project.
ARG IMAGE

# Everything that the C part needs, with the libraries that Plumora brings along.
FROM ${IMAGE} AS build
COPY package/system.sh /package/
COPY package/needs /package/needs
RUN sh /package/system.sh install build
COPY package/libraries package/libraries.sh /package/
COPY package/patches /package/patches
RUN sh /package/libraries.sh
ENV PKG_CONFIG_PATH=/usr/lib/plumora/lib/pkgconfig:/usr/lib/plumora/share/pkgconfig
WORKDIR /work

# The same with Rust. The programs are built once, on the system with the oldest C library.
FROM build AS rust
ARG RUST
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin
RUN curl --fail --silent --show-error --location https://sh.rustup.rs | \
    sh -s -- -y --profile minimal --component clippy --default-toolchain "$RUST"

# A system that starts in a virtual machine, with everything that the package of Plumora needs but without itself, so
# that it installs without a network. `given` is the folder with the file `depends` that package/depends.sh has made.
FROM ${IMAGE} AS machine
COPY package/system.sh /package/
COPY package/machine /package/needs
RUN sh /package/system.sh install machine
COPY tools/machine/prepare.sh /machine/
RUN sh /machine/prepare.sh
COPY --from=given depends /machine/
COPY package/depends.sh /package/
RUN sh /package/depends.sh install /machine/depends

FROM debian:trixie AS maker
RUN apt-get update -qq && apt-get install -qq -y --no-install-recommends e2fsprogs qemu-utils > /dev/null

FROM maker AS filled
COPY --from=machine / /system
RUN rm -rf /system/.dockerenv /system/etc/resolv.conf && mkdir -p /system/proc /system/sys /system/dev /system/run && \
    truncate -s 8G /disk.raw && mkfs.ext4 -q -L plumora -d /system /disk.raw && \
    qemu-img convert -O qcow2 -c -o compression_type=zstd /disk.raw /disk.qcow2 && rm /disk.raw

FROM scratch AS disk
COPY --from=filled /disk.qcow2 /system/machine/vmlinuz /system/machine/initrd /
