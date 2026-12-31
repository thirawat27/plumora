#define _GNU_SOURCE
#include "program.h"

#include <signal.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>
#include <xkbcommon/xkbcommon.h>

#include "ext-background-effect-v1-client.h"
#include "ext-foreign-toplevel-list-v1-client.h"
#include "ext-image-capture-source-v1-client.h"
#include "ext-image-copy-capture-v1-client.h"
#include "luminus-shell-v1-client.h"
#include "luminus-trial-v1-client.h"
#include "virtual-keyboard-unstable-v1-client.h"
#include "wlr-foreign-toplevel-management-unstable-v1-client.h"
#include "wlr-layer-shell-unstable-v1-client.h"
#include "wlr-virtual-pointer-unstable-v1-client.h"
#include "xdg-activation-v1-client.h"
#include "xdg-decoration-unstable-v1-client.h"
#include "xdg-shell-client.h"

// This program keeps what it has until it ends. The window manager gets no such leave.
const char *__lsan_default_options(void);
const char *__lsan_default_options(void) {
	return "detect_leaks=0";
}

static void *memory(size_t size) {
	void *made = calloc(1, size);
	CHECK(made != NULL);
	return made;
}

// The seat

static void on_pointer_motion(void *data, struct wl_pointer *pointer, uint32_t time, wl_fixed_t x, wl_fixed_t y) {
	((struct program *)data)->pointed_x = wl_fixed_to_int(x);
	((struct program *)data)->pointed_y = wl_fixed_to_int(y);
}
static void on_pointer_enter(void *data, struct wl_pointer *pointer, uint32_t serial, struct wl_surface *surface,
		wl_fixed_t x, wl_fixed_t y) {
	((struct program *)data)->pointed = surface;
	on_pointer_motion(data, pointer, 0, x, y);
}
static void on_pointer_leave(void *data, struct wl_pointer *pointer, uint32_t serial, struct wl_surface *surface) {
	((struct program *)data)->pointed = NULL;
}
static void on_pointer_button(void *data, struct wl_pointer *pointer, uint32_t serial, uint32_t time, uint32_t button,
		uint32_t state) {
	((struct program *)data)->serial = serial;
	((struct program *)data)->button = button;
	((struct program *)data)->clicks += state;
}
static void on_pointer_axis(void *data, struct wl_pointer *pointer, uint32_t time, uint32_t axis, wl_fixed_t value) {
	((struct program *)data)->scrolls++;
}
static const struct wl_pointer_listener pointer_listener = {
	.enter = on_pointer_enter,
	.leave = on_pointer_leave,
	.motion = on_pointer_motion,
	.button = on_pointer_button,
	.axis = on_pointer_axis,
};

static void on_keymap(void *data, struct wl_keyboard *keyboard, uint32_t format, int32_t file, uint32_t size) {
	close(file);
}
static void on_keyboard_enter(void *data, struct wl_keyboard *keyboard, uint32_t serial, struct wl_surface *surface,
		struct wl_array *keys) {
	((struct program *)data)->typed = surface;
}
static void on_keyboard_leave(void *data, struct wl_keyboard *keyboard, uint32_t serial, struct wl_surface *surface) {
	((struct program *)data)->typed = NULL;
}
static void on_key(void *data, struct wl_keyboard *keyboard, uint32_t serial, uint32_t time, uint32_t key,
		uint32_t state) {
	((struct program *)data)->keys_heard++;
}
static void on_modifiers(void *data, struct wl_keyboard *keyboard, uint32_t serial, uint32_t down, uint32_t latched,
		uint32_t locked, uint32_t group) {
	((struct program *)data)->layout = group;
}
static const struct wl_keyboard_listener keyboard_listener = {
	.keymap = on_keymap,
	.enter = on_keyboard_enter,
	.leave = on_keyboard_leave,
	.key = on_key,
	.modifiers = on_modifiers,
};

static void on_capabilities(void *data, struct wl_seat *seat, uint32_t can) {
	struct program *program = data;
	if ((can & WL_SEAT_CAPABILITY_POINTER) != 0 && program->pointer == NULL) {
		program->pointer = wl_seat_get_pointer(seat);
		wl_pointer_add_listener(program->pointer, &pointer_listener, program);
	}
	if ((can & WL_SEAT_CAPABILITY_KEYBOARD) != 0 && program->keyboard == NULL) {
		program->keyboard = wl_seat_get_keyboard(seat);
		wl_keyboard_add_listener(program->keyboard, &keyboard_listener, program);
	}
}
static const struct wl_seat_listener seat_listener = {.capabilities = on_capabilities};

// The lists of windows

static void on_name(void *data, struct ext_foreign_toplevel_list_v1 *list, struct ext_foreign_toplevel_handle_v1 *name) {
	((struct program *)data)->last_name = name;
}
static void on_names_finished(void *data, struct ext_foreign_toplevel_list_v1 *list) {
}
static const struct ext_foreign_toplevel_list_v1_listener names_listener = {
	.toplevel = on_name,
	.finished = on_names_finished,
};
static void on_handle(void *data, struct zwlr_foreign_toplevel_manager_v1 *manager,
		struct zwlr_foreign_toplevel_handle_v1 *handle) {
	((struct program *)data)->last_handle = handle;
}
static void on_handles_finished(void *data, struct zwlr_foreign_toplevel_manager_v1 *manager) {
}
static const struct zwlr_foreign_toplevel_manager_v1_listener handles_listener = {
	.toplevel = on_handle,
	.finished = on_handles_finished,
};

static void on_ping(void *data, struct xdg_wm_base *shell, uint32_t serial) {
	xdg_wm_base_pong(shell, serial);
}
static const struct xdg_wm_base_listener shell_listener = {.ping = on_ping};

static void on_global(void *data, struct wl_registry *registry, uint32_t name, const char *interface, uint32_t version) {
	struct program *program = data;
	CHECK(strcmp(interface, "xwayland_shell_v1") != 0); // only Xwayland may see it
	const struct {
		const struct wl_interface *interface;
		void **place;
		uint32_t version;
	} known[] = {
		{&wl_compositor_interface, (void **)&program->compositor, 4},
		{&wl_shm_interface, (void **)&program->shm, 1},
		{&wl_seat_interface, (void **)&program->seat, 1},
		{&wl_output_interface, (void **)&program->output, 1},
		{&wl_data_device_manager_interface, (void **)&program->data, 3},
		{&xdg_wm_base_interface, (void **)&program->shell, 1},
		{&zwlr_layer_shell_v1_interface, (void **)&program->layers, 4},
		{&zwlr_virtual_pointer_manager_v1_interface, (void **)&program->pointers, 1},
		{&zwp_virtual_keyboard_manager_v1_interface, (void **)&program->keyboards, 1},
		{&ext_output_image_capture_source_manager_v1_interface, (void **)&program->screens, 1},
		{&ext_foreign_toplevel_image_capture_source_manager_v1_interface, (void **)&program->pictures, 1},
		{&ext_image_copy_capture_manager_v1_interface, (void **)&program->cameras, 1},
		{&zxdg_decoration_manager_v1_interface, (void **)&program->frames, 1},
		{&xdg_activation_v1_interface, (void **)&program->activation, 1},
		{&ext_background_effect_manager_v1_interface, (void **)&program->effects, 1},
		{&ext_foreign_toplevel_list_v1_interface, (void **)&program->names, 1},
		{&zwlr_foreign_toplevel_manager_v1_interface, (void **)&program->handles, 3},
	};
	if (strcmp(interface, luminus_frames_v1_interface.name) == 0) {
		program->titles_name = name;
	}
	if (strcmp(interface, luminus_desktop_v1_interface.name) == 0) {
		program->desktop_name = name;
	}
	if (strcmp(interface, luminus_trial_v1_interface.name) == 0) {
		program->trial_name = name;
	}
	for (unsigned at = 0; at < sizeof(known) / sizeof(known[0]); at++) {
		if (strcmp(interface, known[at].interface->name) == 0 && *known[at].place == NULL) {
			*known[at].place = wl_registry_bind(registry, name, known[at].interface, known[at].version);
			program->output_name = known[at].interface == &wl_output_interface ? name : program->output_name;
		}
	}
}
static void on_global_remove(void *data, struct wl_registry *registry, uint32_t name) {
	struct program *program = data;
	if (program->output != NULL && name == program->output_name) {
		wl_output_destroy(program->output);
		program->output = NULL;
	}
}
static const struct wl_registry_listener registry_listener = {
	.global = on_global,
	.global_remove = on_global_remove,
};

// Starting and ending

static void bring_keyboard(struct program *program) {
	program->keys = zwp_virtual_keyboard_manager_v1_create_virtual_keyboard(program->keyboards, program->seat);
	struct xkb_context *context = xkb_context_new(XKB_CONTEXT_NO_FLAGS);
	const struct xkb_rule_names names = {.layout = "us,th"};
	struct xkb_keymap *keymap = xkb_keymap_new_from_names(context, &names, XKB_KEYMAP_COMPILE_NO_FLAGS);
	CHECK(keymap != NULL);
	char *text = xkb_keymap_get_as_string(keymap, XKB_KEYMAP_FORMAT_TEXT_V1);
	size_t size = strlen(text) + 1;
	int file = memfd_create("keymap", MFD_CLOEXEC);
	CHECK(file >= 0 && write(file, text, size) == (ssize_t)size);
	zwp_virtual_keyboard_v1_keymap(program->keys, WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1, file, (uint32_t)size);
	close(file);
	free(text);
	xkb_keymap_unref(keymap);
	xkb_context_unref(context);
}

static void connect_to(struct program *program, const char *socket) {
	program->display = wl_display_connect(socket);
	CHECK(program->display != NULL);
	program->registry = wl_display_get_registry(program->display);
	wl_registry_add_listener(program->registry, &registry_listener, program);
	CHECK(wl_display_roundtrip(program->display) >= 0);
	CHECK(program->compositor && program->shm && program->seat && program->output && program->shell && program->layers);
	CHECK(program->pointers && program->keyboards && program->screens && program->pictures && program->cameras);
	CHECK(program->names && program->handles);
	xdg_wm_base_add_listener(program->shell, &shell_listener, program);
	wl_seat_add_listener(program->seat, &seat_listener, program);
	ext_foreign_toplevel_list_v1_add_listener(program->names, &names_listener, program);
	zwlr_foreign_toplevel_manager_v1_add_listener(program->handles, &handles_listener, program);
	program->hand = zwlr_virtual_pointer_manager_v1_create_virtual_pointer(program->pointers, program->seat);
	bring_keyboard(program);
	program_settle(program);
	CHECK(program->pointer != NULL && program->keyboard != NULL);
}

struct program *program_start(const char *manager) {
	return program_start_with(manager, "none");
}

struct program *program_start_with(const char *manager, const char *config) {
	struct program *program = memory(sizeof(*program));
	strcpy(program->folder, "/tmp/luminus-XXXXXX");
	CHECK(mkdtemp(program->folder) != NULL && chmod(program->folder, 0700) == 0);
	setenv("XDG_RUNTIME_DIR", program->folder, 1);
	setenv("WLR_BACKENDS", "headless", 1);

	int ends[2];
	CHECK(pipe(ends) == 0);
	program->manager = fork();
	CHECK(program->manager >= 0);
	if (program->manager == 0) {
		prctl(PR_SET_PDEATHSIG, SIGKILL); // it does not outlive a test that fails
		char number[16];
		snprintf(number, sizeof(number), "%d", ends[1]);
		const char *preload = getenv("LUMINUS_PRELOAD");
		if (preload != NULL) {
			setenv("LD_PRELOAD", preload, 1);
		}
		close(ends[0]);
		execl(manager, manager, "--ready", number, "--trust-all", "--config", config, (char *)NULL);
		_exit(127);
	}
	close(ends[1]);
	char socket[64];
	size_t got = 0;
	ssize_t more;
	while (got < sizeof(socket) - 1 && (more = read(ends[0], socket + got, sizeof(socket) - 1 - got)) > 0) {
		got += (size_t)more;
	}
	close(ends[0]);
	socket[got] = '\0';
	char *display = strchr(socket, '\n');
	CHECK(display != NULL && display != socket && display[1] == ':' && socket[got - 1] == '\n');
	*display++ = '\0';
	socket[got - 1] = '\0';
	setenv("DISPLAY", display, 1);
	setenv("WAYLAND_DISPLAY", socket, 1);
	connect_to(program, socket);
	return program;
}

struct program *program_join(const struct program *other) {
	struct program *program = memory(sizeof(*program));
	connect_to(program, getenv("WAYLAND_DISPLAY"));
	return program;
}

// The one that has started the window manager also ends it: well, while programs are still there, and with its socket.
void program_end(struct program *program) {
	if (program->manager != 0) {
		CHECK(kill(program->manager, SIGTERM) == 0);
		int state;
		CHECK(waitpid(program->manager, &state, 0) == program->manager);
		CHECK(WIFEXITED(state) && WEXITSTATUS(state) == 0);
		CHECK(rmdir(program->folder) == 0);
	}
	wl_display_disconnect(program->display);
	free(program);
}

void program_settle(struct program *program) {
	// Some answers of the window manager only come once it has drawn.
	for (int times = 0; times < 4; times++) {
		CHECK(wl_display_roundtrip(program->display) >= 0);
		usleep(5000);
	}
}

// Windows and layers

struct wl_buffer *program_buffer(struct program *program, int width, int height, uint32_t format, uint32_t **dots) {
	size_t size = (size_t)width * (size_t)height * 4;
	int file = memfd_create("dots", MFD_CLOEXEC);
	CHECK(file >= 0 && ftruncate(file, (off_t)size) == 0);
	*dots = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, file, 0);
	CHECK(*dots != MAP_FAILED);
	struct wl_shm_pool *pool = wl_shm_create_pool(program->shm, file, (int32_t)size);
	struct wl_buffer *buffer = wl_shm_pool_create_buffer(pool, 0, width, height, width * 4, format);
	wl_shm_pool_destroy(pool);
	close(file);
	return buffer;
}

static void on_release(void *data, struct wl_buffer *buffer) {
	wl_buffer_destroy(buffer);
}
static const struct wl_buffer_listener buffer_listener = {.release = on_release};

void sheet_paint(struct sheet *sheet) {
	uint32_t *dots;
	struct wl_buffer *buffer = program_buffer(sheet->program, sheet->width, sheet->height, WL_SHM_FORMAT_ARGB8888, &dots);
	size_t count = (size_t)sheet->width * (size_t)sheet->height;
	for (size_t at = 0; at < count; at++) {
		dots[at] = sheet->color;
	}
	munmap(dots, count * 4);
	wl_buffer_add_listener(buffer, &buffer_listener, NULL);
	wl_surface_attach(sheet->surface, buffer, 0, 0);
	wl_surface_damage_buffer(sheet->surface, 0, 0, INT32_MAX, INT32_MAX);
	wl_surface_commit(sheet->surface);
}

static void on_toplevel_configure(void *data, struct xdg_toplevel *toplevel, int32_t width, int32_t height,
		struct wl_array *states) {
	struct sheet *sheet = data;
	sheet->width = width > 0 ? width : sheet->own_width;
	sheet->height = height > 0 ? height : sheet->own_height;
	sheet->maximized = sheet->fullscreen = sheet->active = false;
	uint32_t *state;
	wl_array_for_each(state, states) {
		sheet->maximized = sheet->maximized || *state == XDG_TOPLEVEL_STATE_MAXIMIZED;
		sheet->fullscreen = sheet->fullscreen || *state == XDG_TOPLEVEL_STATE_FULLSCREEN;
		sheet->active = sheet->active || *state == XDG_TOPLEVEL_STATE_ACTIVATED;
	}
}
static void on_toplevel_close(void *data, struct xdg_toplevel *toplevel) {
	((struct sheet *)data)->closed = true;
}
static const struct xdg_toplevel_listener toplevel_listener = {
	.configure = on_toplevel_configure,
	.close = on_toplevel_close,
};

static void on_xdg_configure(void *data, struct xdg_surface *xdg, uint32_t serial) {
	struct sheet *sheet = data;
	xdg_surface_ack_configure(xdg, serial);
	sheet->configured++;
	sheet_paint(sheet);
}
static const struct xdg_surface_listener xdg_listener = {.configure = on_xdg_configure};

static void on_frame(void *data, struct zxdg_toplevel_decoration_v1 *frame, uint32_t mode) {
	((struct sheet *)data)->framed = mode == ZXDG_TOPLEVEL_DECORATION_V1_MODE_SERVER_SIDE;
}
static const struct zxdg_toplevel_decoration_v1_listener frame_listener = {.configure = on_frame};

struct sheet *window_open(struct program *program, int width, int height, uint32_t color, const char *title) {
	return window_open_as(program, NULL, width, height, color, title);
}

struct sheet *window_open_as(struct program *program, const char *name, int width, int height, uint32_t color,
		const char *title) {
	struct sheet *sheet = memory(sizeof(*sheet));
	sheet->program = program;
	sheet->color = color;
	sheet->own_width = width;
	sheet->own_height = height;
	sheet->surface = wl_compositor_create_surface(program->compositor);
	sheet->xdg = xdg_wm_base_get_xdg_surface(program->shell, sheet->surface);
	xdg_surface_add_listener(sheet->xdg, &xdg_listener, sheet);
	sheet->toplevel = xdg_surface_get_toplevel(sheet->xdg);
	xdg_toplevel_add_listener(sheet->toplevel, &toplevel_listener, sheet);
	xdg_toplevel_set_title(sheet->toplevel, title);
	if (name != NULL) {
		xdg_toplevel_set_app_id(sheet->toplevel, name);
	}
	if (program->wants_frames) {
		sheet->frame = zxdg_decoration_manager_v1_get_toplevel_decoration(program->frames, sheet->toplevel);
		zxdg_toplevel_decoration_v1_add_listener(sheet->frame, &frame_listener, sheet);
	}
	wl_surface_commit(sheet->surface);
	program_settle(program);
	CHECK(sheet->configured > 0);
	return sheet;
}

static void on_layer_configure(void *data, struct zwlr_layer_surface_v1 *layer, uint32_t serial, uint32_t width,
		uint32_t height) {
	struct sheet *sheet = data;
	sheet->width = (int)width;
	sheet->height = (int)height;
	zwlr_layer_surface_v1_ack_configure(layer, serial);
	sheet->configured++;
	sheet_paint(sheet);
}
static void on_layer_closed(void *data, struct zwlr_layer_surface_v1 *layer) {
	((struct sheet *)data)->closed = true;
}
static const struct zwlr_layer_surface_v1_listener layer_listener = {
	.configure = on_layer_configure,
	.closed = on_layer_closed,
};

struct sheet *layer_open(struct program *program, uint32_t layer, uint32_t edges, int width, int height, int keeps,
		uint32_t color) {
	struct sheet *sheet = memory(sizeof(*sheet));
	sheet->program = program;
	sheet->color = color;
	sheet->surface = wl_compositor_create_surface(program->compositor);
	sheet->layer = zwlr_layer_shell_v1_get_layer_surface(program->layers, sheet->surface, NULL, layer, "test");
	zwlr_layer_surface_v1_add_listener(sheet->layer, &layer_listener, sheet);
	zwlr_layer_surface_v1_set_anchor(sheet->layer, edges);
	zwlr_layer_surface_v1_set_size(sheet->layer, (uint32_t)width, (uint32_t)height);
	zwlr_layer_surface_v1_set_exclusive_zone(sheet->layer, keeps);
	wl_surface_commit(sheet->surface);
	program_settle(program);
	CHECK(sheet->configured > 0);
	return sheet;
}

void sheet_close(struct sheet *sheet) {
	struct program *program = sheet->program;
	if (sheet->frame != NULL) {
		zxdg_toplevel_decoration_v1_destroy(sheet->frame);
	}
	if (sheet->toplevel != NULL) {
		xdg_toplevel_destroy(sheet->toplevel);
		xdg_surface_destroy(sheet->xdg);
	} else {
		zwlr_layer_surface_v1_destroy(sheet->layer);
	}
	wl_surface_destroy(sheet->surface);
	free(sheet);
	program_settle(program);
}

// The pointer

void hand_move(struct program *program, int x, int y) {
	zwlr_virtual_pointer_v1_motion_absolute(program->hand, 0, (uint32_t)x, (uint32_t)y, 1280, 720);
	zwlr_virtual_pointer_v1_frame(program->hand);
	program_settle(program);
}

void hand_press(struct program *program, bool down) {
	zwlr_virtual_pointer_v1_button(program->hand, 0, 0x110, down ? 1 : 0);
	zwlr_virtual_pointer_v1_frame(program->hand);
	program_settle(program);
}

void keys_press(struct program *program, uint32_t others, uint32_t key, uint32_t layout) {
	zwp_virtual_keyboard_v1_modifiers(program->keys, others, 0, 0, layout);
	zwp_virtual_keyboard_v1_key(program->keys, 0, key, 1);
	zwp_virtual_keyboard_v1_key(program->keys, 0, key, 0);
	zwp_virtual_keyboard_v1_modifiers(program->keys, 0, 0, 0, layout);
	program_settle(program);
}

void keys_alt(struct program *program, uint32_t key) {
	keys_press(program, 1 << 3, key, 0);
}
