// Luminus, a window manager for Wayland, and that of the desktop Plumora.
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
#include <wlr/types/wlr_ext_image_capture_source_v1.h>
#include <wlr/types/wlr_ext_image_copy_capture_v1.h>
#include <wlr/types/wlr_input_device.h>
#include <wlr/types/wlr_screencopy_v1.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/types/wlr_virtual_keyboard_v1.h>
#include <wlr/types/wlr_virtual_pointer_v1.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "draw/background.h"
#include "draw/effects.h"
#include "input/corner.h"
#include "input/cursor.h"
#include "input/device.h"
#include "input/follow.h"
#include "input/gesture.h"
#include "input/keyboard.h"
#include "input/pointer.h"
#include "input/touch.h"
#include "programs/desktop.h"
#include "programs/idle.h"
#include "programs/layer.h"
#include "programs/list.h"
#include "programs/lock.h"
#include "programs/programs.h"
#include "programs/talk.h"
#include "programs/trial.h"
#include "programs/trust.h"
#include "programs/watch.h"
#include "programs/wish.h"
#include "programs/x11.h"
#include "programs/xdg.h"
#include "screen/arrange.h"
#include "screen/screen.h"
#include "screen/space.h"
#include "screen/stage.h"
#include "screen/zoom.h"
#include "session.h"
#include "settings/command.h"
#include "settings/config.h"
#include "settings/layout.h"
#include "settings/rule.h"
#include "settings/shortcut.h"
#include "settings/trigger.h"
#include "window/attention.h"
#include "window/slide.h"
#include "window/tile.h"
#include "window/title.h"
#include "window/windows.h"

static const char help[] =
	"luminus                          is a window manager, from a console or in a window of another one\n"
	"luminus check [file]             says what is wrong with the settings\n"
	"luminus actions                  lists everything that a key can do\n"
	"luminus example                  shows a file with all settings\n"
	"luminus do <what>                does one of the actions now, such as: luminus do workspace next, maximize\n"
	"luminus get windows|screens      tells what there is, as JSON\n"
	"luminus watch                    goes on to tell what changes, a line of JSON for each thing\n"
	"\n"
	"The settings are in ~/.config/luminus/luminus.conf. As a window manager it also takes:\n"
	"\n"
	"  --config <file>     has other settings. \"none\" is no file\n"
	"  --ready <number>    writes what programs need in WAYLAND_DISPLAY and in DISPLAY to this open file, each\n"
	"                      in a line, once they may come. The second line is empty when there is no Xwayland\n"
	"  --trusted <number>  the socket through which the programs of a desktop come, each as an open file. Such a\n"
	"                      desktop has settings of its own, so there is no file unless --config names one\n"
	"  --trust-all         lets every program type, click and look at the screen: only for tests\n";

// How it ends when another window manager may still be able to draw on this computer.
enum {
	EXIT_CANNOT_DRAW = 3,
};

static struct {
	char **words; // with which the program was started
	struct server *server;
	struct wl_listener backend_destroy;
	struct wl_listener new_input;
	struct wl_listener new_virtual_keyboard;
	struct wl_listener new_virtual_pointer;
} parts;

static int on_signal(int number, void *data) {
	struct server *server = data;
	wl_display_terminate(server->display);
	return 0;
}

// The screens and keyboards are gone for good, such as when the login ends.
static void on_backend_destroy(struct wl_listener *listener, void *data) {
	struct server *server = parts.server;
	wl_list_remove(&parts.backend_destroy.link);
	wl_list_init(&parts.backend_destroy.link);
	server->backend = NULL;
	wl_display_terminate(server->display);
}

static void add_input(struct server *server, struct wlr_input_device *device) {
	static uint32_t can;
	if (device->type == WLR_INPUT_DEVICE_KEYBOARD) {
		keyboards_add(server, device);
		can |= WL_SEAT_CAPABILITY_KEYBOARD;
	} else if (device->type == WLR_INPUT_DEVICE_POINTER) {
		devices_add(server, device);
		can |= WL_SEAT_CAPABILITY_POINTER;
	} else if (device->type == WLR_INPUT_DEVICE_TOUCH) {
		// Where a program knows nothing of fingers they do what a mouse does.
		devices_add(server, device);
		can |= WL_SEAT_CAPABILITY_TOUCH | WL_SEAT_CAPABILITY_POINTER;
	}
	wlr_seat_set_capabilities(server->seat, can);
}

static void on_new_input(struct wl_listener *listener, void *data) {
	add_input(parts.server, data);
}

// Programs that type and click, such as those of a test.
static void on_new_virtual_keyboard(struct wl_listener *listener, void *data) {
	struct wlr_virtual_keyboard_v1 *keyboard = data;
	add_input(parts.server, &keyboard->keyboard.base);
}

static void on_new_virtual_pointer(struct wl_listener *listener, void *data) {
	const struct wlr_virtual_pointer_v1_new_pointer_event *event = data;
	add_input(parts.server, &event->new_pointer->pointer.base);
}

static void trust_all(struct server *server) {
	struct wlr_virtual_keyboard_manager_v1 *keyboards = wlr_virtual_keyboard_manager_v1_create(server->display);
	parts.new_virtual_keyboard.notify = on_new_virtual_keyboard;
	wl_signal_add(&keyboards->events.new_virtual_keyboard, &parts.new_virtual_keyboard);
	struct wlr_virtual_pointer_manager_v1 *pointers = wlr_virtual_pointer_manager_v1_create(server->display);
	parts.new_virtual_pointer.notify = on_new_virtual_pointer;
	wl_signal_add(&pointers->events.new_virtual_pointer, &parts.new_virtual_pointer);
	wlr_screencopy_manager_v1_create(server->display);
	wlr_ext_output_image_capture_source_manager_v1_create(server->display, 1);
	wlr_ext_image_copy_capture_manager_v1_create(server->display, 1);
	trial_start(server);
}

static bool start(struct server *server, const char *config) {
	parts.server = server;
	wl_signal_init(&server->events.window_shown);
	wl_signal_init(&server->events.window_ready);
	wl_signal_init(&server->events.screen_gone);
	wl_signal_init(&server->events.screens_change);
	wl_signal_init(&server->events.stage_change);
	wl_signal_init(&server->events.space_gone);
	wl_signal_init(&server->events.spaces_change);
	wl_signal_init(&server->events.screen_free);
	wl_signal_init(&server->events.lock_change);
	wl_signal_init(&server->events.choice_change);
	wl_signal_init(&server->events.let_go);
	wl_signal_init(&server->events.settings_change);
	wl_signal_init(&server->events.reload);
	wl_signal_init(&server->events.titles_change);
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
	parts.backend_destroy.notify = on_backend_destroy;
	wl_signal_add(&server->backend->events.destroy, &parts.backend_destroy);

	server->renderer = effects_renderer(server->backend);
	if (server->renderer == NULL) {
		wlr_log(WLR_ERROR, "Cannot draw on this computer");
		if (!server->has_desktop) {
			wlr_backend_destroy(server->backend);
			session_become_plain(parts.words);
		}
		exit(EXIT_CANNOT_DRAW);
	}
	if (!wlr_renderer_init_wl_display(server->renderer, server->display)) {
		return false;
	}
	server->allocator = wlr_allocator_autocreate(server->backend, server->renderer);
	if (server->allocator == NULL) {
		wlr_log(WLR_ERROR, "Cannot get memory for pictures");
		return false;
	}

	server->compositor = wlr_compositor_create(server->display, 6, server->renderer);
	server->seat = wlr_seat_create(server->display, "seat0");

	if (!shortcuts_start() || !config_start(server, config)) {
		return false;
	}
	layouts_start(server);
	screens_start(server);
	effects_start(server);
	background_start(server);
	programs_start(server);
	keyboards_start(server);
	cursor_start(server);
	devices_start(server);
	pointer_start(server);
	zoom_start(server);
	follow_start(server);
	touch_start(server);
	corners_start(server);
	gestures_start(server);
	windows_start(server);
	slides_start(server);
	tiles_start(server);
	titles_start(server);
	layers_start(server);
	xdg_start(server);
	wishes_start(server);
	x11_start(server);
	attention_start(server);
	list_start(server);
	desktop_start(server);
	rules_start(server);
	spaces_start(server);
	arrange_start(server);
	stage_start(server);
	lock_start(server);
	idle_start(server);
	watch_start(server);
	if (server->trusts_all) {
		trust_all(server);
	}
	parts.new_input.notify = on_new_input;
	wl_signal_add(&server->backend->events.new_input, &parts.new_input);
	return true;
}

// Says that programs may come. The one who waits reads until the end.
static bool say_ready(int file, const char *socket) {
	const char *display = x11_display();
	bool said = dprintf(file, "%s\n%s\n", socket, display != NULL ? display : "") > 0;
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
	// For those that are started from here.
	setenv("WAYLAND_DISPLAY", socket, 1);
	if (x11_display() != NULL) {
		setenv("DISPLAY", x11_display(), 1);
	} else {
		unsetenv("DISPLAY");
	}
	if (!server->has_desktop) {
		talk_start(server);
		session_tell(server);
	}
	config_begin();
	wl_display_run(server->display);
	return true;
}

static void finish(struct server *server) {
	server->ends = true;
	trust_finish(server);
	x11_finish(server);
	wl_display_destroy_clients(server->display);
	wl_list_remove(&parts.new_input.link);
	if (server->trusts_all) {
		wl_list_remove(&parts.new_virtual_keyboard.link);
		wl_list_remove(&parts.new_virtual_pointer.link);
		trial_finish(server);
	}
	talk_finish(server);
	watch_finish(server);
	idle_finish(server);
	lock_finish(server);
	stage_finish(server);
	arrange_finish(server);
	spaces_finish(server);
	rules_finish(server);
	desktop_finish(server);
	list_finish(server);
	attention_finish(server);
	wishes_finish(server);
	xdg_finish(server);
	layers_finish(server);
	tiles_finish(server);
	slides_finish(server);
	windows_finish(server);
	config_finish(server);
	triggers_finish();
	shortcuts_finish();
	gestures_finish(server);
	corners_finish(server);
	touch_finish(server);
	follow_finish(server);
	zoom_finish(server);
	pointer_finish(server);
	devices_finish(server);
	cursor_finish(server);
	programs_finish(server);
	layouts_finish(server);
	screens_finish(server);
	wl_list_remove(&parts.backend_destroy.link);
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
	int ready = -1, trusted = -1, code;
	const char *config = NULL;
	struct server server = {0};
	if (count == 2 && strcmp(words[1], "--help") == 0) {
		fputs(help, stdout);
		return EXIT_SUCCESS;
	}
	if (command_do(count, words, &code)) {
		return code;
	}
	for (int at = 1; at < count; at++) {
		if (strcmp(words[at], "--trust-all") == 0) {
			server.trusts_all = true;
		} else if (strcmp(words[at], "--config") == 0 && at + 1 < count) {
			config = words[++at];
		} else if (strcmp(words[at], "--ready") == 0 && at + 1 < count && read_number(words[at + 1], &ready)) {
			at++;
		} else if (strcmp(words[at], "--trusted") == 0 && at + 1 < count && read_number(words[at + 1], &trusted)) {
			at++;
		} else {
			fputs(help, stderr);
			return 2;
		}
	}
	wlr_log_init(WLR_INFO, NULL);
	signal(SIGPIPE, SIG_IGN);

	// Without a start there is nothing worth cleaning up: the program ends here.
	server.has_desktop = trusted >= 0;
	if (config == NULL) {
		config = trusted >= 0 || server.trusts_all ? "none" : "";
	}
	parts.words = words;
	server.draws_titles = !server.has_desktop && strcmp(config, "none") != 0;
	if (!start(&server, strcmp(config, "none") == 0 ? NULL : config) || !trust_start(&server, trusted)) {
		return EXIT_FAILURE;
	}
	bool done = run(&server, ready);
	finish(&server);
	return done ? EXIT_SUCCESS : EXIT_FAILURE;
}
