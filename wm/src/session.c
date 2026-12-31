#define _GNU_SOURCE
#include "session.h"

#include <limits.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <wlr/util/log.h>

#include "base/run.h"
#include "base/server.h"

void session_become_plain(char *words[]) {
	static const char ending[] = "-plain";
	char path[PATH_MAX + sizeof(ending)];
	const ssize_t length = readlink("/proc/self/exe", path, PATH_MAX);
	if (!LUMINUS_EFFECTS || length <= 0) {
		return;
	}
	memcpy(path + length, ending, sizeof(ending));
	wlr_log(WLR_INFO, "Going on with %s, which needs no graphics card but shows no blur and no shadows", path);
	execv(path, words);
	wlr_log_errno(WLR_ERROR, "Cannot start it");
}

void session_tell(const struct server *server) {
	setenv("XDG_CURRENT_DESKTOP", "Luminus:wlroots", 0);
	setenv("XDG_SESSION_TYPE", "wayland", 1);
	if (server->session == NULL) {
		return; // It runs in a window of another desktop, whose programs go on there.
	}
	// What D-Bus and systemd start otherwise knows nothing of this display.
	run("if command -v dbus-update-activation-environment > /dev/null; then exec dbus-update-activation-environment "
		"--systemd WAYLAND_DISPLAY DISPLAY LUMINUS_SOCKET XDG_CURRENT_DESKTOP XDG_SESSION_TYPE; fi");
}
