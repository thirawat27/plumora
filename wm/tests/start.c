// Starts the window manager without a screen, comes to it as a program does, and asks it to end: start <plumora-wm>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>
#include <wayland-client.h>

#define CHECK(what) \
	do { \
		if (!(what)) { \
			fprintf(stderr, "%s:%d: not so: %s\n", __FILE__, __LINE__, #what); \
			exit(EXIT_FAILURE); \
		} \
	} while (0)

static void on_global(void *data, struct wl_registry *registry, uint32_t name, const char *interface, uint32_t version) {
	static const char *const needed[] = {"wl_compositor", "wl_subcompositor", "wl_shm", "wl_seat", "wl_output"};
	unsigned *found = data;
	for (unsigned at = 0; at < sizeof(needed) / sizeof(needed[0]); at++) {
		if (strcmp(interface, needed[at]) == 0) {
			*found |= 1u << at;
		}
	}
}

static void on_global_remove(void *data, struct wl_registry *registry, uint32_t name) {
}

static pid_t start(const char *program, char *socket, size_t size) {
	int ends[2];
	CHECK(pipe(ends) == 0);
	pid_t child = fork();
	CHECK(child >= 0);
	if (child == 0) {
		char number[16];
		snprintf(number, sizeof(number), "%d", ends[1]);
		close(ends[0]);
		execl(program, program, "--ready", number, (char *)NULL);
		_exit(127);
	}
	close(ends[1]);
	size_t got = 0;
	ssize_t more;
	while (got < size - 1 && (more = read(ends[0], socket + got, size - 1 - got)) > 0) {
		got += (size_t)more;
	}
	close(ends[0]);
	CHECK(got > 1 && socket[got - 1] == '\n');
	socket[got - 1] = '\0';
	return child;
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	char folder[] = "/tmp/plumora-wm-XXXXXX";
	CHECK(mkdtemp(folder) != NULL && chmod(folder, 0700) == 0);
	setenv("XDG_RUNTIME_DIR", folder, 1);
	setenv("WLR_BACKENDS", "headless", 1);
	setenv("WLR_RENDERER", "pixman", 1);

	char socket[64];
	pid_t child = start(words[1], socket, sizeof(socket));

	struct wl_display *display = wl_display_connect(socket);
	CHECK(display != NULL);
	unsigned found = 0;
	const struct wl_registry_listener listener = {.global = on_global, .global_remove = on_global_remove};
	struct wl_registry *registry = wl_display_get_registry(display);
	wl_registry_add_listener(registry, &listener, &found);
	CHECK(wl_display_roundtrip(display) >= 0);
	CHECK(found == 0x1f);

	// It ends well while a program is still there, and takes its socket along.
	CHECK(kill(child, SIGTERM) == 0);
	int state;
	CHECK(waitpid(child, &state, 0) == child);
	CHECK(WIFEXITED(state) && WEXITSTATUS(state) == 0);
	wl_registry_destroy(registry);
	wl_display_disconnect(display);
	CHECK(rmdir(folder) == 0);
	return EXIT_SUCCESS;
}
