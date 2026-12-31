#define _GNU_SOURCE
#include "programs/state.h"

#include <fnmatch.h>
#include <string.h>
#include <wlr/types/wlr_output.h>

#include "base/server.h"
#include "base/text.h"
#include "screen/screen.h"
#include "window/aside.h"
#include "window/choice.h"
#include "window/tabs.h"
#include "window/window.h"

static void add_flag(struct text *text, const char *name, bool is_so) {
	text_add(text, ",\"%s\":%s", name, is_so ? "true" : "false");
}

void state_add_window(struct text *text, struct window *window) {
	const struct window *root = window_root(window);
	text_add(text, "{\"id\":");
	text_add_quoted(text, window->identifier);
	text_add(text, ",\"program\":");
	text_add_quoted(text, window->kind->program(window));
	text_add(text, ",\"title\":");
	text_add_quoted(text, window->kind->title(window));
	if (window->space != NULL) {
		text_add(text, ",\"screen\":");
		text_add_quoted(text, window->space->screen->output->name);
		text_add(text, ",\"workspace\":%u", screens_number(window->space));
	}
	const struct wlr_box box = window->box;
	text_add(text, ",\"x\":%d,\"y\":%d,\"width\":%d,\"height\":%d", box.x, box.y, box.width, box.height);
	add_flag(text, "active", window->active);
	add_flag(text, "seen", window->seen);
	add_flag(text, "hidden", window->minimized);
	add_flag(text, "maximized", window->maximized);
	add_flag(text, "fullscreen", window->fullscreen);
	add_flag(text, "on-top", window->on_top);
	add_flag(text, "on-bottom", window->on_bottom);
	add_flag(text, "everywhere", root->everywhere);
	add_flag(text, "aside", root->aside);
	add_flag(text, "rolled", window->rolled);
	add_flag(text, "arranged", window->tile.on);
	add_flag(text, "calls", window->calls);
	add_flag(text, "dialog", window->parent != NULL);
	text_add(text, ",\"tabs\":%d}", tabs_count(window));
}

void state_add_windows(struct text *text, struct server *server) {
	struct window *window;
	const char *between = "";
	text_add(text, "[");
	wl_list_for_each(window, &server->windows, link) {
		text_add(text, "%s", between);
		state_add_window(text, window);
		between = ",";
	}
	text_add(text, "]");
}

static void add_spaces(struct text *text, const struct screen *screen) {
	static const char *const ways[WAY_COUNT] = {"free", "halves", "main", "row", "one"};
	const struct space *space;
	const struct window *window;
	const char *between = "";
	int number = 1;
	text_add(text, ",\"workspaces\":[");
	wl_list_for_each(space, &screen->spaces, link) {
		int windows = 0;
		wl_list_for_each(window, &screen->server->windows, link) {
			windows += window->space == space;
		}
		text_add(text, "%s{\"number\":%d,\"shown\":%s,\"windows\":%d,\"arranged\":\"%s\"}", between, number++,
			space == screen->space ? "true" : "false", windows, ways[space->way]);
		between = ",";
	}
	text_add(text, "]");
}

void state_add_screens(struct text *text, struct server *server) {
	const struct screen *screen, *used = screens_used(server);
	const char *between = "";
	text_add(text, "[");
	wl_list_for_each(screen, &server->screens, link) {
		const struct wlr_box box = screens_box(server, screen);
		text_add(text, "%s{\"name\":", between);
		text_add_quoted(text, screen->output->name);
		text_add(text, ",\"description\":");
		text_add_quoted(text, screen->output->description);
		text_add(text, ",\"x\":%d,\"y\":%d,\"width\":%d,\"height\":%d,\"scale\":%g", box.x, box.y, box.width,
			box.height, screen->output->scale);
		add_flag(text, "active", screen == used);
		add_flag(text, "stage", screen->stage);
		add_spaces(text, screen);
		text_add(text, "}");
		between = ",";
	}
	text_add(text, "]");
}

static bool fits(const struct window *window, const char *which) {
	const char *program = window->kind->program(window);
	return (window->identifier != NULL && strcmp(window->identifier, which) == 0) ||
		(program != NULL && fnmatch(which, program, FNM_CASEFOLD) == 0);
}

bool state_use(struct server *server, const char *which) {
	struct window *window, *found = NULL;
	const bool goes_on = server->active != NULL && fits(server->active, which);
	wl_list_for_each(window, &server->windows, link) {
		if (!fits(window, which) || (goes_on && window == server->active)) {
			continue;
		}
		found = window;
		if (!goes_on) {
			break; // The one that was used last. Otherwise the one that has waited longest, so that all have their turn.
		}
	}
	if (found != NULL) {
		choice_cancel();
		aside_use(found);
	}
	return found != NULL || goes_on;
}
