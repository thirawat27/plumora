#define _GNU_SOURCE
#include "settings/which.h"

#include <fnmatch.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <wlr/types/wlr_output.h>
#include <wlr/util/edges.h>

#include "base/server.h"
#include "base/words.h"
#include "screen/screen.h"
#include "screen/space.h"
#include "settings/bounds.h"
#include "window/window.h"

enum {
	ACROSS = WLR_EDGE_LEFT | WLR_EDGE_RIGHT,
	ALONG = WLR_EDGE_TOP | WLR_EDGE_BOTTOM,
};

static bool is_there(struct window *window) {
	return true;
}

static bool is_maximized(struct window *window) {
	return window->maximized;
}

static bool is_maximized_across(struct window *window) {
	return window->maximized || window->side == ACROSS;
}

static bool is_maximized_down(struct window *window) {
	return window->maximized || window->side == ALONG;
}

static bool is_fullscreen(struct window *window) {
	return window->fullscreen;
}

static bool is_hidden(struct window *window) {
	return window_root(window)->minimized;
}

static bool is_rolled(struct window *window) {
	return window->rolled;
}

static bool is_on_top(struct window *window) {
	return window->on_top;
}

static bool is_on_bottom(struct window *window) {
	return window->on_bottom;
}

static bool is_everywhere(struct window *window) {
	return window_root(window)->everywhere;
}

static bool is_aside(struct window *window) {
	return window_root(window)->aside;
}

static bool is_arranged(struct window *window) {
	return window->tile.on;
}

static bool is_dialog(struct window *window) {
	return window->parent != NULL || !window_can_resize(window);
}

static bool is_titled(struct window *window) {
	return window_is_titled(window);
}

static bool is_used(struct window *window) {
	return window->active;
}

static bool is_seen(struct window *window) {
	return window_is_drawn(window);
}

// The only one of its program.
static bool is_alone(struct window *window) {
	const char *program = window->kind->program(window);
	const struct window *other;
	wl_list_for_each(other, &window->server->windows, link) {
		const char *its = other->kind->program(other);
		if (other != window && program != NULL && its != NULL && strcasecmp(program, its) == 0) {
			return false;
		}
	}
	return true;
}

static bool matches(const char *pattern, const char *text) {
	return fnmatch(pattern, text != NULL ? text : "", FNM_CASEFOLD) == 0;
}

static bool has_program(struct server *server, struct window *window, const char *text) {
	return window != NULL && matches(text, window->kind->program(window));
}

static bool has_title(struct server *server, struct window *window, const char *text) {
	return window != NULL && matches(text, window->kind->title(window));
}

static const struct space *space_of(struct server *server, const struct window *window) {
	const struct screen *screen = screens_used(server);
	return window != NULL ? window->space : screen != NULL ? screen->space : NULL;
}

static bool on_workspace(struct server *server, struct window *window, const char *text) {
	const struct space *space = space_of(server, window);
	int number;
	return space != NULL && words_number(text, 1, SPACES_MOST, &number) && screens_number(space) == (unsigned)number;
}

static bool can_be_workspace(const char *text) {
	int number;
	return words_number(text, 1, SPACES_MOST, &number);
}

static bool on_screen(struct server *server, struct window *window, const char *text) {
	const struct space *space = space_of(server, window);
	return space != NULL && matches(text, space->screen->output->name);
}

static bool fills_part(struct server *server, struct window *window, const char *text) {
	return window != NULL && !window->maximized && !window->fullscreen && window->side == bounds_part(text);
}

static const struct {
	const char *name;
	bool (*is)(struct window *window);
	// Or this, with what is behind the name.
	bool (*fits)(struct server *server, struct window *window, const char *text);
	bool (*can_read)(const char *text); // or NULL when everything makes sense
	const char *example;
} all[] = {
	{"window", .is = is_there},
	{"maximized", .is = is_maximized},
	{"maximized across", .is = is_maximized_across},
	{"maximized down", .is = is_maximized_down},
	{"fullscreen", .is = is_fullscreen},
	{"filling", .fits = fills_part, .can_read = bounds_can_fill, .example = "up-left"},
	{"hidden", .is = is_hidden},
	{"rolled", .is = is_rolled},
	{"on-top", .is = is_on_top},
	{"on-bottom", .is = is_on_bottom},
	{"everywhere", .is = is_everywhere},
	{"aside", .is = is_aside},
	{"arranged", .is = is_arranged},
	{"dialog", .is = is_dialog},
	{"titled", .is = is_titled},
	{"used", .is = is_used},
	{"seen", .is = is_seen},
	{"alone", .is = is_alone},
	{"program", .fits = has_program, .example = "fire*"},
	{"title", .fits = has_title, .example = "*mail*"},
	{"workspace", .fits = on_workspace, .can_read = can_be_workspace, .example = "2"},
	{"screen", .fits = on_screen, .example = "HDMI-A-1"},
};

enum { COUNT = sizeof(all) / sizeof(all[0]) };

// Which one it is, or COUNT.
static int find(const char *text, const char **rest) {
	for (int at = 0; at < COUNT; at++) {
		if (all[at].is != NULL ? strcasecmp(text, all[at].name) == 0 :
				words_begin(text, all[at].name, rest) && (*rest)[0] != '\0') {
			return at;
		}
	}
	return COUNT;
}

// One of the words, perhaps with a "not".
static bool one(struct server *server, struct window *window, const char *text, bool *known) {
	const char *rest;
	bool wanted = true;
	while (words_begin(text, "not", &rest)) {
		text = rest;
		wanted = !wanted;
	}
	const int at = find(text, &rest);
	*known = at < COUNT && (all[at].can_read == NULL || all[at].can_read(rest));
	if (!*known || server == NULL) {
		return false;
	}
	return (all[at].is != NULL ? window != NULL && all[at].is(window) : all[at].fits(server, window, rest)) == wanted;
}

// Cuts the text off before this word, and returns what comes after it, or NULL.
static char *cut(char *text, const char *word) {
	char *at = strcasestr(text, word);
	if (at == NULL) {
		return NULL;
	}
	*at = '\0';
	return at + strlen(word);
}

// Without a server it only looks at the words.
static bool read_all(struct server *server, struct window *window, const char *text, bool *known) {
	char *copy = strdup(text);
	bool any = false;
	*known = copy != NULL;
	for (char *either = copy, *next; either != NULL; either = next) {
		next = cut(either, " or ");
		bool so = true;
		for (char *part = either, *more; part != NULL; part = more) {
			bool is_known;
			more = cut(part, " and ");
			so = one(server, window, words_trim(part), &is_known) && so;
			*known = *known && is_known;
		}
		any = any || so;
	}
	free(copy);
	return any;
}

bool which_can_read(const char *text) {
	bool known;
	read_all(NULL, NULL, text, &known);
	return known;
}

bool which_fits(struct server *server, struct window *window, const char *text) {
	bool known;
	return read_all(server, window, text, &known) && known;
}

void which_print(FILE *file) {
	for (int at = 0; at < COUNT; at++) {
		fprintf(file, "%s %s%s%s", at > 0 ? "," : "", all[at].name, all[at].example != NULL ? " " : "",
			all[at].example != NULL ? all[at].example : "");
	}
	fputs("\n", file);
}
