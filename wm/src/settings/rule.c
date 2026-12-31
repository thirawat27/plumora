#define _GNU_SOURCE
#include "settings/rule.h"

#include <fnmatch.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_output.h>

#include "base/server.h"
#include "base/words.h"
#include "screen/space.h"
#include "settings/action.h"
#include "window/desk.h"
#include "window/window.h"
#include "window/windows.h"

struct rule {
	struct wl_list link;
	char *program, *title; // patterns, or NULL for any
	char *screen; // its name, or NULL
	int space; // the number of the workspace, or 0
	bool stays_behind; // it does not get the keyboard
	struct orders *orders; // everything else, or NULL
};

static struct wl_list all;
static struct wl_listener window_ready;

static void drop(struct rule *rule) {
	free(rule->program);
	free(rule->title);
	free(rule->screen);
	orders_free(rule->orders);
	free(rule);
}

void rules_reset(void) {
	if (all.next == NULL) {
		wl_list_init(&all);
	}
	struct rule *rule, *next;
	wl_list_for_each_safe(rule, next, &all, link) {
		wl_list_remove(&rule->link);
		drop(rule);
	}
}

// "firefox", "title *Private*" or "firefox title *Private*"
static void read_which(struct rule *rule, const char *which) {
	const char *title;
	if (words_begin(which, "title", &title) && title[0] != '\0') {
		rule->title = strdup(title);
		return;
	}
	const char *between = strstr(which, " title ");
	rule->program = between != NULL ? strndup(which, (size_t)(between - which)) : strdup(which);
	rule->title = between != NULL ? strdup(between + strlen(" title ")) : NULL;
}

// What only means something for a window that comes. Here the person stays where they are, and the window goes.
static bool read_own(struct rule *rule, const char *order) {
	const char *rest;
	if (words_begin(order, "workspace", &rest) && words_number(rest, 1, SPACES_MOST, &rule->space)) {
		return true;
	}
	if (words_begin(order, "screen", &rest) && rest[0] != '\0' && !orders_known(order)) {
		free(rule->screen);
		rule->screen = strdup(rest);
		return true;
	}
	if (words_begin(order, "behind", &rest) && rest[0] == '\0') {
		rule->stays_behind = true;
		return true;
	}
	return false;
}

void rule_add(const char *which, const char *orders, char wrong[]) {
	struct rule *rule = calloc(1, sizeof(*rule));
	char *copy = strdup(orders), *others = calloc(1, strlen(orders) + 2), *rest = copy;
	wrong[0] = '\0';
	if (which[0] == '\0') {
		snprintf(wrong, WORDS_MESSAGE, "It does not say which program. \"window *\" is all of them");
	}
	while (wrong[0] == '\0' && rest != NULL) {
		const char *line;
		if (words_begin(words_trim(rest), "run", &line)) {
			strcat(strcat(others, others[0] != '\0' ? "," : ""), rest);
			break;
		}
		char *order = words_tidy(words_next(&rest));
		if (!read_own(rule, order)) {
			strcat(strcat(others, others[0] != '\0' ? "," : ""), order);
		}
	}
	const bool has_own = rule->space != 0 || rule->screen != NULL || rule->stays_behind;
	if (wrong[0] == '\0' && (others[0] != '\0' || !has_own)) {
		rule->orders = orders_read(others, wrong);
	}
	free(copy);
	free(others);
	if (wrong[0] != '\0') {
		drop(rule);
		return;
	}
	read_which(rule, which);
	wl_list_insert(all.prev, &rule->link);
}

static bool fits(const char *pattern, const char *text) {
	return pattern == NULL || fnmatch(pattern, text != NULL ? text : "", FNM_CASEFOLD) == 0;
}

static struct screen *screen_named(const struct server *server, const char *name) {
	struct screen *screen;
	wl_list_for_each(screen, &server->screens, link) {
		if (strcasecmp(screen->output->name, name) == 0) {
			return screen;
		}
	}
	return NULL;
}

// The window that was used before this one, and is still seen.
static struct window *one_before(const struct window *window) {
	struct window *other;
	wl_list_for_each(other, &window->server->windows, link) {
		if (other != window && other->seen && window_root(other) != window) {
			return other;
		}
	}
	return NULL;
}

static void on_window_ready(struct wl_listener *listener, void *data) {
	struct window *window = data;
	struct server *server = window->server;
	const struct rule *rule;
	const char *screen = NULL;
	int space = 0;
	bool behind = false;
	wl_list_for_each(rule, &all, link) {
		if (!fits(rule->program, window->kind->program(window)) || !fits(rule->title, window->kind->title(window))) {
			continue;
		}
		screen = rule->screen != NULL ? rule->screen : screen;
		space = rule->space != 0 ? rule->space : space;
		behind = behind || rule->stays_behind;
		// Everything else is done with the window that is used, and by now this is the one.
		if (rule->orders != NULL && server->active == window) {
			orders_do_new(server, rule->orders);
		}
	}
	if (window->space == NULL || window->parent != NULL) {
		return; // A dialog stays with its window.
	}
	struct screen *there = screen != NULL ? screen_named(server, screen) : NULL;
	there = there != NULL ? there : window->space->screen;
	struct space *to = space != 0 ? spaces_reach(there, (unsigned)space) :
		there != window->space->screen ? there->space : window->space;
	if (to != window->space) {
		windows_send(window, to);
	}
	if (behind && server->active == window) {
		struct window *before = one_before(window);
		if (before != NULL) {
			desk_use(server, before);
		}
	}
}

void rules_start(struct server *server) {
	window_ready.notify = on_window_ready;
	wl_signal_add(&server->events.window_ready, &window_ready);
}

void rules_finish(struct server *server) {
	wl_list_remove(&window_ready.link);
	rules_reset();
}
