// Draws the titles of all windows in Luminus: three round buttons and nothing else. docs/titles.md explains it, and
// has the commands that build and start it.
#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>

#include "luminus-shell-v1-client.h"

enum {
	HEIGHT = 32, // points, as all sizes here
	BUTTON = 28, // the room for one button
	GROUND = 0x2b3040,
};

struct title {
	uint32_t state, scale; // scale is in 120ths
};

static struct wl_shm *shm;
static struct luminus_frames_v1 *frames;

// Three dots, as large as the screen shows them. Around them the ground is seen, which Luminus itself draws.
static struct wl_buffer *draw(const struct title *title, int width) {
	const double scale = title->scale / 120.0;
	const int across = (int)(width * scale + 0.5), down = (int)(HEIGHT * scale + 0.5), size = across * down * 4;
	const int file = memfd_create("title", MFD_CLOEXEC);
	if (file < 0 || ftruncate(file, size) != 0) {
		exit(EXIT_FAILURE);
	}
	uint32_t *dots = mmap(NULL, (size_t)size, PROT_READ | PROT_WRITE, MAP_SHARED, file, 0);
	if (dots == MAP_FAILED) {
		exit(EXIT_FAILURE);
	}
	static const uint32_t colors[] = {0xfff5bf4f, 0xff61c554, 0xffed6a5e};
	const int active = (title->state & LUMINUS_FRAME_V1_STATE_ACTIVE) != 0;
	for (int at = 0; at < across * down; at++) {
		const double x = (at % across + 0.5) / scale, y = (at / across + 0.5) / scale - HEIGHT / 2.0;
		const int button = (int)(x / BUTTON);
		const double from = x - (button + 0.5) * BUTTON;
		const int inside = button < 3 && from * from + y * y < 7 * 7;
		dots[at] = !inside ? 0 : active ? colors[button] : 0xff6b7080;
	}
	munmap(dots, (size_t)size);
	struct wl_shm_pool *pool = wl_shm_create_pool(shm, file, size);
	struct wl_buffer *buffer = wl_shm_pool_create_buffer(pool, 0, across, down, across * 4, WL_SHM_FORMAT_ARGB8888);
	wl_shm_pool_destroy(pool);
	close(file);
	return buffer;
}

static void on_state(void *data, struct luminus_frame_v1 *frame, uint32_t state) {
	((struct title *)data)->state = state;
}

static void on_scale(void *data, struct luminus_frame_v1 *frame, uint32_t scale) {
	((struct title *)data)->scale = scale;
}

// All that has changed is told: now it is time to draw.
static void on_done(void *data, struct luminus_frame_v1 *frame) {
	struct title *title = data;
	if (title->scale == 0) {
		return;
	}
	const int width = 3 * BUTTON;
	struct wl_buffer *picture = draw(title, width);
	luminus_frame_v1_set_button(frame, LUMINUS_FRAME_V1_BUTTON_HIDE, 0, BUTTON);
	luminus_frame_v1_set_button(frame, LUMINUS_FRAME_V1_BUTTON_FILL, BUTTON, BUTTON);
	luminus_frame_v1_set_button(frame, LUMINUS_FRAME_V1_BUTTON_CLOSE, 2 * BUTTON, BUTTON);
	// All of it stays at the right end. There is no piece on the left, and none with the name.
	luminus_frame_v1_show(frame, picture, 0, 0, width);
	wl_buffer_destroy(picture);
}

static void on_gone(void *data, struct luminus_frame_v1 *frame) {
	luminus_frame_v1_destroy(frame);
	free(data);
}

// What this program does not use. A real one draws the name of the window, its tabs, and the button below the pointer.
static void on_title(void *data, struct luminus_frame_v1 *frame, const char *title) {
}
static void on_program(void *data, struct luminus_frame_v1 *frame, const char *program) {
}
static void on_tabs(void *data, struct luminus_frame_v1 *frame, uint32_t count, uint32_t own) {
}
static void on_tab(void *data, struct luminus_frame_v1 *frame, const char *title, const char *program, uint32_t calls) {
}
static void on_width(void *data, struct luminus_frame_v1 *frame, int32_t width) {
}
static void on_pointer(void *data, struct luminus_frame_v1 *frame, uint32_t button, uint32_t down, uint32_t tab) {
}

static const struct luminus_frame_v1_listener title_listener = {
	.title = on_title,
	.program = on_program,
	.tabs = on_tabs,
	.tab = on_tab,
	.state = on_state,
	.width = on_width,
	.scale = on_scale,
	.pointer = on_pointer,
	.done = on_done,
	.gone = on_gone,
};

static void on_frame(void *data, struct luminus_frames_v1 *all, struct luminus_frame_v1 *frame) {
	struct title *title = calloc(1, sizeof(*title));
	if (title == NULL) {
		exit(EXIT_FAILURE);
	}
	luminus_frame_v1_add_listener(frame, &title_listener, title);
}

static const struct luminus_frames_v1_listener frames_listener = {.frame = on_frame};

static void on_global(void *data, struct wl_registry *registry, uint32_t name, const char *interface, uint32_t version) {
	if (strcmp(interface, wl_shm_interface.name) == 0) {
		shm = wl_registry_bind(registry, name, &wl_shm_interface, 1);
	} else if (strcmp(interface, luminus_frames_v1_interface.name) == 0) {
		frames = wl_registry_bind(registry, name, &luminus_frames_v1_interface, 1);
		luminus_frames_v1_add_listener(frames, &frames_listener, NULL);
	}
}

static void on_global_remove(void *data, struct wl_registry *registry, uint32_t name) {
}

static const struct wl_registry_listener registry_listener = {.global = on_global, .global_remove = on_global_remove};

int main(void) {
	struct wl_display *display = wl_display_connect(NULL);
	if (display == NULL) {
		fputs("There is no Wayland here\n", stderr);
		return EXIT_FAILURE;
	}
	wl_registry_add_listener(wl_display_get_registry(display), &registry_listener, NULL);
	wl_display_roundtrip(display);
	if (shm == NULL || frames == NULL) {
		fputs("This window manager is not Luminus, or it does not trust this program\n", stderr);
		return EXIT_FAILURE;
	}
	luminus_frames_v1_set_style(frames, HEIGHT, GROUND, 0x4a5168);
	while (wl_display_dispatch(display) >= 0) {
	}
	return EXIT_FAILURE; // The window manager has ended, or does not want what we said.
}
