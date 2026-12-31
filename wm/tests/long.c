// Does everything at random for a while, to see that nothing breaks and no memory goes: long <plumora-wm>
// It takes some seconds, or as many as PLUMORA_LONG says. PLUMORA_SEED repeats a run that has failed.
#include <limits.h>
#include <linux/input-event-codes.h>
#include <signal.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

#include "plumora-shell-v1-client.h"
#include "program.h"
#include "virtual-keyboard-unstable-v1-client.h"
#include "wlr-foreign-toplevel-management-unstable-v1-client.h"
#include "wlr-layer-shell-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	SHEETS = 8,
	KNOWN = 8,
	HIGH = 36,
	MOST_SCREENS = 3,
	PARTS = 10, // of the time
	MOST_GROWTH = 16 * 1024, // KiB
};

static struct {
	struct program *program;
	struct program *drawer; // of titles and menus, or NULL
	struct plumora_frames_v1 *titles;
	struct sheet *sheets[SHEETS]; // each may be NULL
	struct plumora_window_v1 *known[KNOWN]; // to the drawer. Each may be NULL, or of a window that is gone
	int screens;
	bool down;
} all;

static int any(int below) {
	return rand() % below;
}

static double now(void) {
	struct timespec time;
	clock_gettime(CLOCK_MONOTONIC, &time);
	return (double)time.tv_sec + (double)time.tv_nsec / 1e9;
}

// What the window manager keeps for itself, in KiB.
static long memory_of(pid_t program) {
	char path[64], line[128];
	long kept = -1;
	snprintf(path, sizeof(path), "/proc/%d/status", program);
	FILE *file = fopen(path, "r");
	CHECK(file != NULL);
	while (fgets(line, sizeof(line), file) != NULL) {
		sscanf(line, "RssAnon: %ld", &kept);
	}
	fclose(file);
	return kept;
}

// The memory checkers keep what is given back for a while.
static bool is_checked(pid_t program) {
	char path[64], line[512];
	bool found = false;
	snprintf(path, sizeof(path), "/proc/%d/maps", program);
	FILE *file = fopen(path, "r");
	CHECK(file != NULL);
	while (fgets(line, sizeof(line), file) != NULL) {
		found = found || strstr(line, "libasan") != NULL;
	}
	fclose(file);
	return found;
}

// The program with the titles draws each new one once.
static void on_frame(void *data, struct plumora_frames_v1 *titles, struct plumora_frame_v1 *frame) {
	const int width = 160;
	uint32_t *dots;
	struct wl_buffer *buffer = program_buffer(all.drawer, width, HIGH, WL_SHM_FORMAT_ARGB8888, &dots);
	munmap(dots, (size_t)(width * HIGH) * 4);
	for (uint32_t button = PLUMORA_FRAME_V1_BUTTON_HIDE; button <= PLUMORA_FRAME_V1_BUTTON_CLOSE; button++) {
		plumora_frame_v1_set_button(frame, button, 60 + (int)button * 25, 25);
	}
	plumora_frame_v1_set_tab(frame, 1, 30, 25);
	plumora_frame_v1_set_tab(frame, 2, 55, 25);
	plumora_frame_v1_show(frame, buffer, 30, 50, 80);
	wl_buffer_destroy(buffer);
}
static const struct plumora_frames_v1_listener titles_listener = {.frame = on_frame};

static void on_window(void *data, struct plumora_desktop_v1 *desktop, struct plumora_window_v1 *window) {
	struct plumora_window_v1 **known = &all.known[any(KNOWN)];
	if (*known != NULL) {
		plumora_window_v1_destroy(*known);
	}
	*known = window;
}
static void on_menu(void *data, struct plumora_desktop_v1 *desktop, struct plumora_window_v1 *window,
		const char *output, int32_t x, int32_t y) {
}
static void on_choice(void *data, struct plumora_desktop_v1 *desktop, struct plumora_window_v1 *window) {
}
static void on_choice_end(void *data, struct plumora_desktop_v1 *desktop) {
}
static const struct plumora_desktop_v1_listener desktop_listener = {
	.window = on_window,
	.menu = on_menu,
	.can_choose = on_choice,
	.chosen = on_choice,
	.choice_end = on_choice_end,
};

static void use_menu(void) {
	static const uint32_t sides[] = {1, 2, 4, 8, 5, 6, 9, 10};
	struct plumora_window_v1 *window = all.known[any(KNOWN)];
	if (all.drawer == NULL || window == NULL) {
		return;
	}
	switch (any(8)) {
	case 0:
		plumora_window_v1_use(window);
		break;
	case 1:
		plumora_window_v1_take_side(window, sides[any(8)]);
		break;
	case 2:
		plumora_window_v1_go_to_space(window, (uint32_t)any(6));
		break;
	case 3:
		plumora_window_v1_go_to_output(window, any(2) == 0 ? "HEADLESS-1" : "HEADLESS-2");
		break;
	case 4:
		(any(2) == 0 ? plumora_window_v1_move : plumora_window_v1_resize)(window);
		break;
	default: {
		uint32_t state = 1u << any(10);
		if (state != PLUMORA_WINDOW_V1_STATE_ACTIVE && state != PLUMORA_WINDOW_V1_STATE_CALLS) {
			plumora_window_v1_set(window, state, (uint32_t)any(2));
		}
	}
	}
}

static void change_drawer(void) {
	memset(all.known, 0, sizeof(all.known));
	if (all.drawer != NULL) {
		// As when it crashes.
		wl_display_disconnect(all.drawer->display);
		free(all.drawer);
		all.drawer = NULL;
		return;
	}
	all.drawer = program_join(all.program);
	all.titles = wl_registry_bind(all.drawer->registry, all.drawer->titles_name, &plumora_frames_v1_interface, 1);
	plumora_frames_v1_add_listener(all.titles, &titles_listener, NULL);
	plumora_frames_v1_set_style(all.titles, any(8) == 0 ? 20 : HIGH, 0xf0f0f3, 0xdcdce3);
	struct plumora_desktop_v1 *desktop =
		wl_registry_bind(all.drawer->registry, all.drawer->desktop_name, &plumora_desktop_v1_interface, 1);
	plumora_desktop_v1_add_listener(desktop, &desktop_listener, NULL);
	program_settle(all.drawer);
}

static void open_sheet(struct sheet **sheet) {
	const uint32_t color = 0xff000000 | (uint32_t)rand();
	if (any(4) == 0) {
		const uint32_t edges[] = {0, ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP, ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM};
		int keeps = any(2) * 30;
		*sheet = layer_open(all.program, (uint32_t)any(4), edges[any(3)], 100 + any(300), 30 + any(30), keeps, color);
		return;
	}
	all.program->wants_frames = any(4) != 0;
	*sheet = window_open(all.program, 50 + any(500), 50 + any(400), color, "A window");
}

static void change_window(struct sheet *sheet) {
	char title[32];
	switch (any(8)) {
	case 0:
		snprintf(title, sizeof(title), "Title %d", rand());
		xdg_toplevel_set_title(sheet->toplevel, title);
		break;
	case 1:
		xdg_toplevel_set_maximized(sheet->toplevel);
		break;
	case 2:
		xdg_toplevel_unset_maximized(sheet->toplevel);
		break;
	case 3:
		xdg_toplevel_set_fullscreen(sheet->toplevel, NULL);
		break;
	case 4:
		xdg_toplevel_unset_fullscreen(sheet->toplevel);
		break;
	case 5:
		xdg_toplevel_set_minimized(sheet->toplevel);
		break;
	case 6:
		xdg_toplevel_move(sheet->toplevel, all.program->seat, all.program->serial);
		break;
	default:
		xdg_toplevel_resize(sheet->toplevel, all.program->seat, all.program->serial, (uint32_t)(1 + any(2)));
	}
	program_settle(all.program);
}

static void press_shortcut(struct program *program) {
	enum { SHIFT = 1, CTRL = 4, ALT = 8, SUPER = 64 };
	static const uint32_t keys[] = {KEY_LEFT, KEY_RIGHT, KEY_UP, KEY_DOWN, KEY_D, KEY_T, KEY_A, KEY_F4, KEY_1, KEY_2, KEY_3,
		KEY_GRAVE, KEY_O, KEY_P, KEY_F, KEY_W, KEY_J, KEY_G, KEY_S, KEY_PAGEUP, KEY_PAGEDOWN};
	if (any(8) == 0) {
		// Alt stays down while other things happen, until the next key.
		zwp_virtual_keyboard_v1_modifiers(program->keys, ALT, 0, 0, 0);
		zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_TAB, 1);
		zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_TAB, 0);
		program_settle(program);
		return;
	}
	if (any(3) == 0) {
		static const uint32_t with_alt[] = {KEY_F4, KEY_F7, KEY_F8, KEY_TAB, KEY_TAB};
		static const uint32_t after[] = {KEY_LEFT, KEY_RIGHT, KEY_UP, KEY_DOWN, KEY_ENTER, KEY_ESC};
		keys_alt(program, with_alt[any(5)]);
		for (int left = any(5); left > 0; left--) {
			keys_press(program, 0, after[any(6)], 0);
		}
		return;
	}
	const uint32_t others = SUPER | (any(3) == 0 ? SHIFT : 0) | (any(3) == 0 ? CTRL : 0) | (any(6) == 0 ? ALT : 0);
	keys_press(program, others, keys[any(sizeof(keys) / sizeof(keys[0]))], (uint32_t)any(2));
}

static void do_something(void) {
	struct program *program = all.program;
	struct sheet **sheet = &all.sheets[any(SHEETS)];
	int what = any(100);
	if (what < 35) {
		hand_move(program, any(1280), any(720));
	} else if (what < 60) {
		all.down = !all.down;
		hand_press(program, all.down);
	} else if (what < 85) {
		if (*sheet == NULL) {
			open_sheet(sheet);
		} else if ((*sheet)->toplevel == NULL || any(4) == 0) {
			sheet_close(*sheet);
			*sheet = NULL;
		} else {
			change_window(*sheet);
		}
	} else if (what < 91) {
		press_shortcut(program);
	} else if (what < 93) {
		use_menu();
	} else if (what < 95) {
		change_drawer();
	} else if (what < 97) {
		// One stays, and it is of no use to have many.
		bool more = all.screens < MOST_SCREENS && any(2) == 0;
		if (more || all.screens > 1) {
			all.screens += more ? 1 : -1;
			CHECK(kill(program->manager, more ? SIGUSR1 : SIGUSR2) == 0);
			program_settle(program);
		}
	} else if (what < 98) {
		shot_screen(program);
	} else if (all.drawer != NULL) {
		program_settle(all.drawer);
	}
	// Those that were asked to go do so.
	for (int at = 0; at < SHEETS; at++) {
		if (all.sheets[at] != NULL && all.sheets[at]->closed) {
			sheet_close(all.sheets[at]);
			all.sheets[at] = NULL;
		}
	}
	if (all.drawer != NULL) {
		program_settle(all.drawer);
	}
}

// With one screen and no windows, because each of them has pictures of its own.
static long memory_at_rest(pid_t manager) {
	if (all.down) {
		all.down = false;
		hand_press(all.program, false);
	}
	for (int at = 0; at < SHEETS; at++) {
		if (all.sheets[at] != NULL) {
			sheet_close(all.sheets[at]);
			all.sheets[at] = NULL;
		}
	}
	for (; all.screens > 1; all.screens--) {
		CHECK(kill(manager, SIGUSR2) == 0);
		program_settle(all.program);
	}
	program_settle(all.program);
	return memory_of(manager);
}

// How much more it keeps by the end of so many seconds. At rest it goes up and down by more than a small leak, so it is
// measured often, and by the end not even the least of it may be far above the most that there was before the middle.
static long growth(pid_t manager, double lasts) {
	const double begin = now();
	long most = 0, least = LONG_MAX, steps = 0;
	for (int part = 1; part <= PARTS; part++) {
		while (now() - begin < lasts * part / PARTS) {
			do_something();
			steps++;
		}
		long rest = memory_at_rest(manager);
		printf("%ld%s", rest, part < PARTS ? " " : " KiB at rest, ");
		// In the first parts not everything has happened yet.
		if (part > PARTS / 5 && part <= PARTS / 2) {
			most = rest > most ? rest : most;
		} else if (part > PARTS - PARTS / 5) {
			least = rest < least ? rest : least;
		}
	}
	printf("%ld steps, %ld KiB more\n", steps, least - most);
	return least - most;
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	const char *seconds = getenv("PLUMORA_LONG"), *given = getenv("PLUMORA_SEED");
	const double lasts = seconds != NULL ? atof(seconds) : 8;
	const unsigned seed = given != NULL ? (unsigned)atoi(given) : (unsigned)time(NULL);
	fprintf(stderr, "PLUMORA_SEED=%u\n", seed);
	srand(seed);
	all.program = program_start(words[1]);
	all.screens = 1;
	const pid_t manager = all.program->manager;

	// The renderer keeps what it needed for the most screens there have been.
	for (; all.screens < MOST_SCREENS; all.screens++) {
		CHECK(kill(manager, SIGUSR1) == 0);
		program_settle(all.program);
	}
	// In a short time the renderer may still be on its way to what it always keeps. A leak goes on after that.
	const bool grows = growth(manager, lasts) >= MOST_GROWTH && !is_checked(manager);
	CHECK(!grows || growth(manager, lasts) < MOST_GROWTH);
	program_end(all.program);
	return EXIT_SUCCESS;
}
