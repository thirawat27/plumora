#include "settings/action.h"

#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "base/near.h"
#include "base/run.h"
#include "base/server.h"
#include "base/words.h"
#include "programs/desktop.h"
#include "programs/state.h"
#include "screen/space.h"
#include "settings/deed.h"
#include "settings/table.h"
#include "settings/which.h"
#include "window/desk.h"
#include "window/window.h"

#define ELSE " else "
#define THEN " then "
#define DO " do "

// What a part of a line inside of another one has wrong, as long as somebody reads it. Otherwise it is empty.
static char deeper[WORDS_MESSAGE];

static bool can_do(const char *text) {
	char wrong[WORDS_MESSAGE];
	struct orders *orders = orders_read(text, wrong);
	snprintf(deeper, sizeof(deeper), "%s", wrong);
	orders_free(orders);
	return orders != NULL;
}

static void do_all(struct server *server, const char *text) {
	char wrong[WORDS_MESSAGE];
	struct orders *orders = orders_read(text, wrong);
	if (orders != NULL) {
		orders_do(server, orders);
		orders_free(orders);
	}
}

// Ends the text before the first such word, and returns what comes after it, or NULL.
static char *cut(char *text, const char *word) {
	char *at = strstr(text, word);
	if (at != NULL) {
		*at = '\0';
		at += strlen(word);
	}
	return at;
}

// "firefox", or "firefox else run firefox"
static void do_use(struct server *server, const char *text) {
	char *which = strdup(text), *other = which != NULL ? cut(which, ELSE) : NULL;
	if (which != NULL && !state_use(server, which) && other != NULL) {
		do_all(server, other);
	}
	free(which);
}

static bool can_use(const char *text) {
	const char *other = strstr(text, ELSE);
	return other != text && (other == NULL || can_do(other + strlen(ELSE)));
}

// "maximized then back", or "maximized then back else maximize". With "each" it is " do " in the place of " then ".
struct either {
	char *which, *then, *other; // the last one may be NULL. Only the first one is freed
};

static bool read_either(const char *text, const char *word, struct either *either) {
	char *copy = strdup(text);
	*either = (struct either){.which = copy};
	if (copy != NULL) {
		either->then = cut(copy, word);
		either->other = either->then != NULL ? cut(either->then, ELSE) : NULL;
	}
	return either->then != NULL;
}

static bool can_either(const char *text, const char *word) {
	struct either either;
	bool can = read_either(text, word, &either);
	if (can && !which_can_read(either.which)) {
		snprintf(deeper, sizeof(deeper), "No window can be \"%.60s\". \"luminus actions\" ends with what they can be",
			either.which);
		can = false;
	}
	can = can && can_do(either.then) && (either.other == NULL || can_do(either.other));
	free(either.which);
	return can;
}

static bool can_if(const char *text) {
	return can_either(text, THEN);
}

static void do_if(struct server *server, const char *text) {
	struct either either;
	if (read_either(text, THEN, &either)) {
		const char *what = which_fits(server, window_meant(server), either.which) ? either.then : either.other;
		if (what != NULL) {
			do_all(server, what);
		}
	}
	free(either.which);
}

static bool can_each(const char *text) {
	return can_either(text, DO);
}

static bool is_listed(const struct server *server, const struct window *window) {
	const struct window *other;
	wl_list_for_each(other, &server->windows, link) {
		if (other == window) {
			return true;
		}
	}
	return false;
}

// What is done with one of them may change the list, or take another one away.
static void do_each(struct server *server, const char *text) {
	struct window *window, *before = server->meant;
	const int count = wl_list_length(&server->windows);
	struct window **windows = calloc((size_t)count + 1, sizeof(struct window *));
	struct either either;
	bool any = false;
	if (windows != NULL && read_either(text, DO, &either)) {
		int at = 0;
		wl_list_for_each(window, &server->windows, link) {
			windows[at++] = window;
		}
		for (at = 0; at < count; at++) {
			if (is_listed(server, windows[at]) && which_fits(server, windows[at], either.which)) {
				any = true;
				server->meant = windows[at];
				do_all(server, either.then);
			}
		}
		server->meant = before != NULL && is_listed(server, before) ? before : NULL;
		if (!any && either.other != NULL) {
			do_all(server, either.other);
		}
		free(either.which);
	}
	free(windows);
}

static const struct {
	bool (*can)(const char *text);
	void (*does)(struct server *server, const char *text);
} within[] = {
	[WITHIN_USE] = {can_use, do_use},
	[WITHIN_IF] = {can_if, do_if},
	[WITHIN_EACH] = {can_each, do_each},
};

enum {
	MOST = 16, // things to do with one key
	DEEPEST = 8, // so many "if" inside of each other
	HIGHEST = 99,
};

struct orders {
	int count;
	struct order {
		const struct action *action;
		uint32_t value;
		char *text; // or NULL
	} list[MOST];
};

// Its name without the number, or NULL when it has none.
static const char *number_of(const char *name) {
	const size_t length = strlen(name);
	return name[length - 1] == '#' ? name + length - 1 : NULL;
}

static bool read_change(const char *text, uint32_t *change) {
	bool on;
	if (text[0] != '\0' && !words_yes(text, &on)) {
		return false;
	}
	*change = text[0] == '\0' ? CHANGE_OTHER : on ? CHANGE_ON : CHANGE_OFF;
	return true;
}

static bool has_text(const struct action *action) {
	return action->says != NULL || action->within != WITHIN_NOTHING;
}

static bool fits(const struct action *action, const char *text, struct order *order) {
	const char *rest, *place = number_of(action->name);
	int number;
	*order = (struct order){.action = action, .value = action->value};
	if (place != NULL) {
		const size_t before = (size_t)(place - action->name);
		if (strncasecmp(action->name, text, before) != 0 || !words_number(text + before, 1, HIGHEST, &number)) {
			return false;
		}
		order->value = (uint32_t)number;
		return true;
	}
	if (action->turns != NULL) {
		return words_begin(text, action->name, &rest) && read_change(rest, &order->value);
	}
	if (has_text(action)) {
		bool (*can)(const char *text) = action->within != WITHIN_NOTHING ? within[action->within].can : action->can_say;
		if (!words_begin(text, action->name, &rest) || rest[0] == '\0' || (can != NULL && !can(rest))) {
			return false;
		}
		order->text = strdup(rest);
		return order->text != NULL;
	}
	return strcasecmp(action->name, text) == 0;
}

static bool read_one(struct orders *orders, const char *text) {
	deeper[0] = '\0';
	for (int at = 0; table[at].name != NULL; at++) {
		if (fits(&table[at], text, &orders->list[orders->count])) {
			orders->count++;
			return true;
		}
	}
	return false;
}

static void complain(const char *text, char wrong[]) {
	struct near near = near_to(text);
	const struct action *known = NULL; // one that is right as far as its name
	for (int at = 0; table[at].name != NULL; at++) {
		const char *rest;
		near_try(&near, table[at].name);
		if ((table[at].turns != NULL || has_text(&table[at])) && words_begin(text, table[at].name, &rest)) {
			known = &table[at];
		}
	}
	if (deeper[0] != '\0') {
		snprintf(wrong, WORDS_MESSAGE, "%s", deeper);
	} else if (text[0] == '\0') {
		snprintf(wrong, WORDS_MESSAGE, "It does not say what to do");
	} else if (near.best != NULL && strcasecmp(near.best, text) == 0) {
		snprintf(wrong, WORDS_MESSAGE, "\"%.60s\" does not say what", text);
	} else if (known != NULL) {
		snprintf(wrong, WORDS_MESSAGE, "\"%.60s\" makes no sense. %s", text, known->help);
	} else if (near.best != NULL) {
		snprintf(wrong, WORDS_MESSAGE, "Nothing is called \"%.60s\". Perhaps it is \"%s\"", text, near.best);
	} else {
		snprintf(wrong, WORDS_MESSAGE, "Nothing is called \"%.60s\". For a program write \"run %.60s\"", text, text);
	}
}

bool orders_take_all(const char *text) {
	const char *rest, *comma = strchr(text, ',');
	if (words_begin(text, "use", &rest)) {
		const char *other = strstr(text, ELSE);
		return other != NULL && (comma == NULL || other < comma);
	}
	// The shell also knows commas.
	return words_begin(text, "run", &rest) || words_begin(text, "if", &rest) || words_begin(text, "each", &rest);
}

struct orders *orders_read(const char *text, char wrong[]) {
	static int depth;
	struct orders *orders = calloc(1, sizeof(*orders));
	char *copy = strdup(text), *rest = copy;
	wrong[0] = '\0';
	if (orders == NULL || copy == NULL) {
		snprintf(wrong, WORDS_MESSAGE, "There is no memory left");
	}
	if (++depth > DEEPEST) {
		snprintf(wrong, WORDS_MESSAGE, "These are more than %d inside of each other", DEEPEST);
	}
	while (wrong[0] == '\0' && rest != NULL) {
		char *part = words_trim(rest);
		if (orders_take_all(part)) {
			rest = NULL;
		} else {
			part = words_tidy(words_next(&rest));
		}
		if (orders->count == MOST) {
			snprintf(wrong, WORDS_MESSAGE, "These are more than %d things to do", MOST);
		} else if (!read_one(orders, part)) {
			complain(part, wrong);
		}
	}
	depth--;
	free(copy);
	if (wrong[0] != '\0') {
		orders_free(orders);
		return NULL;
	}
	return orders;
}

bool orders_known(const char *text) {
	struct orders one = {0};
	const bool known = read_one(&one, text);
	free(one.list[0].text);
	return known;
}

void orders_free(struct orders *orders) {
	for (int at = 0; orders != NULL && at < orders->count; at++) {
		free(orders->list[at].text);
	}
	free(orders);
}

bool orders_give_keys_back(const struct orders *orders) {
	for (int at = 0; at < orders->count; at++) {
		if (orders->list[at].action->turns == deed_all_keys) {
			return true;
		}
	}
	return false;
}

// What "maximize" without "on" or "off" means now, also inside of an "if".
static uint32_t bare = CHANGE_OTHER;

static void do_one(struct server *server, const struct order *order) {
	const struct action *action = order->action;
	if (action->line != NULL) {
		if (!desktop_ask(action->name)) {
			run(action->line);
		}
	} else if (action->within != WITHIN_NOTHING) {
		within[action->within].does(server, order->text);
	} else if (action->says != NULL) {
		action->says(server, order->text);
	} else if (action->turns != NULL) {
		action->turns(server, order->value == CHANGE_OTHER ? bare : order->value);
	} else {
		action->does(server, order->value);
	}
}

void orders_do(struct server *server, const struct orders *orders) {
	for (int at = 0; at < orders->count; at++) {
		do_one(server, &orders->list[at]);
	}
}

void orders_do_new(struct server *server, const struct orders *orders) {
	bare = CHANGE_ON;
	orders_do(server, orders);
	bare = CHANGE_OTHER;
}

// The keyboard, to a window that may be gone by now.
static void give_back(struct server *server, const struct window *last) {
	struct window *window;
	wl_list_for_each(window, &server->windows, link) {
		if (window == last && window->seen) {
			desk_use_behind(server, window);
			return;
		}
	}
}

bool orders_do_held(struct server *server, struct window *window, const struct orders *orders) {
	for (int at = 0; window == NULL && at < orders->count; at++) {
		if (orders->list[at].action->holds != NULL) {
			return false;
		}
	}
	// What is meant for a window is not for one that is somewhere else.
	const struct window *last = server->active;
	if (window == NULL) {
		desk_use(server, NULL);
	}
	for (int at = 0; at < orders->count; at++) {
		const struct order *order = &orders->list[at];
		if (order->action->holds == NULL) {
			do_one(server, order);
		} else if (server->active == window) {
			order->action->holds(window);
		}
	}
	if (window == NULL && server->active == NULL) {
		give_back(server, last);
	}
	return true;
}

int orders_way(const struct orders *orders) {
	if (orders->count != 1) {
		return 0;
	}
	const struct order *order = &orders->list[0];
	const bool goes = order->action->does == space_go;
	return goes && order->value == SPACE_NEXT ? 1 : goes && order->value == SPACE_PREVIOUS ? -1 : 0;
}

void actions_print(FILE *file) {
	for (int at = 0; table[at].name != NULL; at++) {
		char name[64];
		snprintf(name, sizeof(name), "%s%s", table[at].name, table[at].turns != NULL ? " [on|off]" : "");
		fprintf(file, "%-24s %s\n", name, table[at].help);
	}
	fputs("\nBehind \"if\" and \"each\", with \"not\", \"and\" and \"or\":", file);
	which_print(file);
}
