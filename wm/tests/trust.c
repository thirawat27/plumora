// Only programs of the desktop may draw titles and hear of all windows: trust <plumora-wm>
#include <signal.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>

#include "program.h"

static void on_global(void *data, struct wl_registry *registry, uint32_t name, const char *interface, uint32_t version) {
	int *seen = data;
	*seen += strcmp(interface, "plumora_frames_v1") == 0 || strcmp(interface, "plumora_desktop_v1") == 0;
}
static void on_global_remove(void *data, struct wl_registry *registry, uint32_t name) {
}
static const struct wl_registry_listener listener = {.global = on_global, .global_remove = on_global_remove};

// How much of what is only for the desktop it sees.
static int sees(struct wl_display *display) {
	int seen = 0;
	CHECK(display != NULL);
	struct wl_registry *registry = wl_display_get_registry(display);
	wl_registry_add_listener(registry, &listener, &seen);
	CHECK(wl_display_roundtrip(display) >= 0);
	wl_registry_destroy(registry);
	wl_display_disconnect(display);
	return seen;
}

// As plumora-session does it: the other end of the connection goes through the socket.
static struct wl_display *come_through(int door) {
	int ends[2];
	CHECK(socketpair(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0, ends) == 0);
	union {
		struct cmsghdr header;
		char bytes[CMSG_SPACE(sizeof(int))];
	} control = {0};
	struct iovec text = {.iov_base = "", .iov_len = 1};
	struct msghdr message = {.msg_iov = &text, .msg_iovlen = 1, .msg_control = control.bytes,
		.msg_controllen = sizeof(control.bytes)};
	control.header = (struct cmsghdr){.cmsg_len = CMSG_LEN(sizeof(int)), .cmsg_level = SOL_SOCKET, .cmsg_type = SCM_RIGHTS};
	memcpy(CMSG_DATA(&control.header), &ends[1], sizeof(int));
	CHECK(sendmsg(door, &message, 0) == 1);
	close(ends[1]);
	return wl_display_connect_to_fd(ends[0]);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	char folder[] = "/tmp/plumora-wm-XXXXXX";
	CHECK(mkdtemp(folder) != NULL);
	setenv("XDG_RUNTIME_DIR", folder, 1);
	setenv("WLR_BACKENDS", "headless", 1);
	int ready[2], door[2];
	CHECK(pipe(ready) == 0 && socketpair(AF_UNIX, SOCK_STREAM, 0, door) == 0);
	pid_t manager = fork();
	if (manager == 0) {
		prctl(PR_SET_PDEATHSIG, SIGKILL);
		char number[2][16];
		snprintf(number[0], 16, "%d", ready[1]);
		snprintf(number[1], 16, "%d", door[1]);
		close(ready[0]);
		close(door[0]);
		execl(words[1], words[1], "--ready", number[0], "--trusted", number[1], (char *)NULL);
		_exit(127);
	}
	close(ready[1]);
	close(door[1]);
	char socket[64] = "";
	CHECK(read(ready[0], socket, sizeof(socket) - 1) > 0);
	*strchr(socket, '\n') = '\0';

	CHECK(sees(wl_display_connect(socket)) == 0);
	CHECK(sees(come_through(door[0])) == 2 && sees(come_through(door[0])) == 2);
	// Something that is no connection does not disturb it.
	CHECK(write(door[0], "abc", 3) == 3);
	CHECK(sees(come_through(door[0])) == 2);
	CHECK(sees(wl_display_connect(socket)) == 0);
	close(door[0]);
	CHECK(sees(wl_display_connect(socket)) == 0);

	int state;
	CHECK(kill(manager, SIGTERM) == 0 && waitpid(manager, &state, 0) == manager);
	CHECK(WIFEXITED(state) && WEXITSTATUS(state) == 0 && rmdir(folder) == 0);
	return EXIT_SUCCESS;
}
