// plumora-wm, the window manager of Plumora. plumora-session starts it.
#include <errno.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <wlr/backend.h>
#include <wlr/render/allocator.h>
#include <wlr/render/wlr_renderer.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/types/wlr_data_device.h>
#include <wlr/types/wlr_input_device.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/types/wlr_subcompositor.h>
#include <wlr/util/log.h>

#include "keyboard.h"
#include "screen.h"
#include "server.h"

static const char help[] =
	"plumora-wm [--ready <number>]\n"
	"\n"
	"The window manager of Plumora. To start the desktop, use plumora-session.\n"
	"\n"
	"  --ready <number>  writes the name of the Wayland socket to this open file once programs may come\n";

static int on_signal(int number, void *data) {
	struct server *server = data;
	wl_display_terminate(server->display);
	return 0;
}

// The screens and keyboards are gone for good, such as when the login ends.
static void on_backend_destroy(struct wl_listener *listener, void *data) {
	struct server *server = wl_container_of(listener, server, backend_destroy);
	wl_list_remove(&server->backend_destroy.link);
	wl_list_init(&server->backend_destroy.link);
	server->backend = NULL;
	wl_display_terminate(server->display);
}

static void on_new_input(struct wl_listener *listener, void *data) {
	struct server *server = wl_container_of(listener, server, new_input);
	struct wlr_input_device *device = data;
	if (device->type == WLR_INPUT_DEVICE_KEYBOARD) {
		keyboards_add(server, device);
		wlr_seat_set_capabilities(server->seat, WL_SEAT_CAPABILITY_KEYBOARD);
	}
}

static bool start(struct server *server) {
	server->display = wl_display_create();
	if (server->display == NULL) {
		return false;
	}
	server->loop = wl_display_get_event_loop(server->display);
	server->asked_to_end[0] = wl_event_loop_add_signal(server->loop, SIGTERM, on_signal, server);
	server->asked_to_end[1] = wl_event_loop_add_signal(server->loop, SIGINT, on_signal, server);
	if (server->asked_to_end[0] == NULL || server->asked_to_end[1] == NULL) {
		return false;
	}

	server->backend = wlr_backend_autocreate(server->loop, &server->session);
	if (server->backend == NULL) {
		wlr_log(WLR_ERROR, "Cannot use the screens and keyboards of this computer");
		return false;
	}
	server->backend_destroy.notify = on_backend_destroy;
	wl_signal_add(&server->backend->events.destroy, &server->backend_destroy);

	server->renderer = wlr_renderer_autocreate(server->backend);
	if (server->renderer == NULL || !wlr_renderer_init_wl_display(server->renderer, server->display)) {
		wlr_log(WLR_ERROR, "Cannot draw on this computer");
		return false;
	}
	server->allocator = wlr_allocator_autocreate(server->backend, server->renderer);
	if (server->allocator == NULL) {
		wlr_log(WLR_ERROR, "Cannot get memory for pictures");
		return false;
	}

	wlr_compositor_create(server->display, 6, server->renderer);
	wlr_subcompositor_create(server->display);
	wlr_data_device_manager_create(server->display);
	server->seat = wlr_seat_create(server->display, "seat0");

	screens_start(server);
	keyboards_start(server);
	server->new_input.notify = on_new_input;
	wl_signal_add(&server->backend->events.new_input, &server->new_input);
	return true;
}

// Says that programs may come. The one who waits reads until the end.
static bool say_ready(int file, const char *socket) {
	bool said = dprintf(file, "%s\n", socket) > 0;
	return close(file) == 0 && said;
}

static bool run(struct server *server, int ready) {
	const char *socket = wl_display_add_socket_auto(server->display);
	if (socket == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot open a Wayland socket");
		return false;
	}
	if (!wlr_backend_start(server->backend)) {
		wlr_log(WLR_ERROR, "Cannot start the screens and keyboards");
		return false;
	}
	if (ready >= 0 && !say_ready(ready, socket)) {
		wlr_log_errno(WLR_ERROR, "Nobody hears that the window manager is ready");
		return false;
	}
	wlr_log(WLR_INFO, "Programs may come to %s", socket);
	wl_display_run(server->display);
	return true;
}

static void finish(struct server *server) {
	wl_display_destroy_clients(server->display);
	wl_list_remove(&server->new_input.link);
	screens_finish(server);
	wl_list_remove(&server->backend_destroy.link);
	// The keyboards and screens leave with it, while what they lie in is still there.
	wlr_backend_destroy(server->backend);
	wlr_allocator_destroy(server->allocator);
	wlr_renderer_destroy(server->renderer);
	wl_event_source_remove(server->asked_to_end[0]);
	wl_event_source_remove(server->asked_to_end[1]);
	wl_display_destroy(server->display);
}

static bool read_number(const char *word, int *number) {
	char *end;
	errno = 0;
	long value = strtol(word, &end, 10);
	if (errno != 0 || end == word || *end != '\0' || value < 0 || value > 1 << 20) {
		return false;
	}
	*number = (int)value;
	return true;
}

int main(int count, char *words[]) {
	int ready = -1;
	if (count == 2 && strcmp(words[1], "--help") == 0) {
		fputs(help, stdout);
		return EXIT_SUCCESS;
	}
	if (count != 1 && !(count == 3 && strcmp(words[1], "--ready") == 0 && read_number(words[2], &ready))) {
		fputs(help, stderr);
		return 2;
	}
	wlr_log_init(WLR_INFO, NULL);
	signal(SIGPIPE, SIG_IGN);

	struct server server = {0};
	// Without a start there is nothing worth cleaning up: the program ends here.
	if (!start(&server)) {
		return EXIT_FAILURE;
	}
	bool done = run(&server, ready);
	finish(&server);
	return done ? EXIT_SUCCESS : EXIT_FAILURE;
}
