// A program for the tests: it starts a window manager without a real screen, opens windows of one color, moves the
// pointer and looks at the screen. Whatever does not go as expected ends the test.
#ifndef LUMINUS_TEST_PROGRAM_H
#define LUMINUS_TEST_PROGRAM_H

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/types.h>
#include <wayland-client.h>

#define CHECK(what) \
	do { \
		if (!(what)) { \
			fprintf(stderr, "%s:%d: not so: %s\n", __FILE__, __LINE__, #what); \
			exit(EXIT_FAILURE); \
		} \
	} while (0)

struct program {
	pid_t manager;
	char folder[32];
	struct wl_display *display;
	struct wl_registry *registry;
	struct wl_compositor *compositor;
	struct wl_shm *shm;
	struct wl_seat *seat;
	struct wl_output *output; // the first one, or NULL
	uint32_t output_name;
	struct wl_pointer *pointer;
	struct wl_keyboard *keyboard;
	struct wl_data_device_manager *data;
	struct xdg_wm_base *shell;
	struct zwlr_layer_shell_v1 *layers;
	struct zwlr_virtual_pointer_manager_v1 *pointers;
	struct zwlr_virtual_pointer_v1 *hand;
	struct zwp_virtual_keyboard_manager_v1 *keyboards;
	struct zwp_virtual_keyboard_v1 *keys;
	struct ext_output_image_capture_source_manager_v1 *screens;
	struct ext_foreign_toplevel_image_capture_source_manager_v1 *pictures;
	struct ext_image_copy_capture_manager_v1 *cameras;
	struct ext_foreign_toplevel_list_v1 *names;
	struct ext_background_effect_manager_v1 *effects; // NULL in the plain window manager
	struct zwlr_foreign_toplevel_manager_v1 *handles;
	struct zxdg_decoration_manager_v1 *frames;
	struct xdg_activation_v1 *activation;
	// Of luminus_frames_v1, which only one program may bind, luminus_desktop_v1 and luminus_trial_v1.
	uint32_t titles_name, desktop_name, trial_name;
	bool wants_frames; // for the windows that it opens from now on

	struct wl_surface *pointed; // the surface below the pointer
	int pointed_x, pointed_y; // the place in it
	struct wl_surface *typed; // the surface with the keyboard
	unsigned keys_heard; // how often a key went down or up
	uint32_t layout; // of the keyboard, the first one is 0
	uint32_t serial, button; // of the last button
	unsigned clicks; // how often a button went down
	unsigned scrolls; // how often it heard of a wheel
	struct ext_foreign_toplevel_handle_v1 *last_name;
	struct zwlr_foreign_toplevel_handle_v1 *last_handle;
};

struct sheet { // a window or a layer
	struct program *program;
	struct wl_surface *surface;
	struct xdg_surface *xdg;
	struct xdg_toplevel *toplevel;
	struct zxdg_toplevel_decoration_v1 *frame; // or NULL
	bool framed;
	struct zwlr_layer_surface_v1 *layer;
	uint32_t color; // 0xAARRGGBB
	int own_width, own_height; // when it may choose
	int width, height; // that it has now
	bool maximized, fullscreen, active;
	bool closed; // it was asked to close
	unsigned configured; // how often
};

struct shot {
	int width, height;
	uint32_t *dots;
};

struct program *program_start(const char *manager);
// With this file of settings.
struct program *program_start_with(const char *manager, const char *config);
struct program *program_join(const struct program *other); // a second program with the same window manager
void program_end(struct program *program);
void program_settle(struct program *program);
// With its dots, 4 bytes each, until they are unmapped.
struct wl_buffer *program_buffer(struct program *program, int width, int height, uint32_t format, uint32_t **dots);

struct sheet *window_open(struct program *program, int width, int height, uint32_t color, const char *title);
// Of a program with this name.
struct sheet *window_open_as(struct program *program, const char *name, int width, int height, uint32_t color,
	const char *title);
struct sheet *layer_open(struct program *program, uint32_t layer, uint32_t edges, int width, int height, int keeps,
	uint32_t color);
void sheet_paint(struct sheet *sheet);
void sheet_close(struct sheet *sheet);

void hand_move(struct program *program, int x, int y);
void hand_press(struct program *program, bool down);
// A key of linux/input-event-codes.h together with others, which are bits as in XKB: 1 is Shift, 4 Ctrl, 8 Alt and 64
// Super. The second layout is Thai.
void keys_press(struct program *program, uint32_t others, uint32_t key, uint32_t layout);
void keys_alt(struct program *program, uint32_t key);

struct shot shot_screen(struct program *program);
// Whether the screen stands still, so that there is nothing to take a picture of.
bool shot_waits(struct program *program);
struct shot shot_window(struct program *program, struct ext_foreign_toplevel_handle_v1 *name);
uint32_t shot_dot(const struct shot *shot, int x, int y);
// The first and last column and row with this color: left, top, right, bottom. False when there is none.
bool shot_find(const struct shot *shot, uint32_t color, int box[4]);
// Whether all four corners of this box are as round as a circle of this radius, and smooth. A radius of 0 is a corner
// that is not round.
bool shot_is_round(const struct shot *shot, uint32_t color, const int box[4], int radius);

#endif
