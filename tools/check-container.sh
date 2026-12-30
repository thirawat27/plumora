#!/bin/sh
# Uses the image of docker/Dockerfile as a person does: check-container.sh <image> <new folder for pictures>
# It needs Docker, curl and Python.
set -eu
[ $# -eq 2 ] || { sed -n '2,/^set/s/^# //p' "$0" >&2; exit 2; }
image=$1 pictures=$2 name=plumora-check
mkdir "$pictures"
trap 'docker rm --force $name > /dev/null 2>&1 || true' EXIT
fail() { echo "$1" >&2; docker exec $name sh -c 'tail -n 40 /tmp/*.log' >&2 || true; exit 1; }
inside() { docker exec --env WAYLAND_DISPLAY=wayland-0 $name sh -c 'export XDG_RUNTIME_DIR=$(dirname /tmp/tmp.*/wayland-0); '"$1"; }

# The packages come out as they went in.
docker run --rm "$image" package | grep -q '^plumora'
for distribution in debian debian-testing ubuntu ubuntu26.10 arch fedora fedora45 opensuse leap16.0 leap16.1; do
    docker run --rm "$image" package $distribution > "$pictures/package"
    [ "$(wc -c < "$pictures/package")" -gt 5000000 ] || fail "the package for $distribution is too small"
done
rm "$pictures/package"
! docker run --rm "$image" package nothing 2> /dev/null || fail "it knows a distribution that does not exist"
! docker run --rm --env SIZE=big "$image" 2> /dev/null || fail "it takes a wrong size"

for language in en_US th_TH; do
    docker run --detach --name $name --publish 127.0.0.1:6080:6080 --env LANG=$language.UTF-8 "$image" > /dev/null
    left=60
    until docker logs $name 2>&1 | grep -q "Plumora is at"; do
        left=$((left - 1))
        [ $left -gt 0 ] || fail "it does not start"
        sleep 1
    done
    left=60
    until inside 'plumora menu && plumora menu' 2> /dev/null; do
        left=$((left - 1))
        [ $left -gt 0 ] || fail "the desktop does not answer"
        sleep 1
    done
    sleep 6
    curl --fail --silent --location http://127.0.0.1:6080/ | grep -q vnc.html || fail "there is no page"
    # What the browser does: it asks for a connection through the page and hears a screen.
    python3 - <<'END' || fail "the screen does not answer through the page"
import base64, os, socket
s = socket.create_connection(("127.0.0.1", 6080), 10)
key = base64.b64encode(os.urandom(16)).decode()
s.sendall(f"GET /websockify HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Protocol: binary\r\n\r\n".encode())
data = b""
while b"RFB 003" not in data:
    more = s.recv(4096)
    assert more, data
    data += more
END
    inside 'grim /tmp/desktop.png; plumora menu; sleep 2; grim /tmp/menu.png; plumora menu
        plumora start foot; plumora start thunar; sleep 6; grim /tmp/windows.png'
    for picture in desktop menu windows; do docker cp --quiet $name:/tmp/$picture.png "$pictures/$language-$picture.png"; done
    inside 'pgrep -x foot > /dev/null && pgrep -i -x thunar > /dev/null' || fail "programs do not open"
    docker rm --force $name > /dev/null
done
echo "The container shows Plumora and gives its packages"
