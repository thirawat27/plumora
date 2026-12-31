#include "window/choice.h"

#include <string.h>

#include "base/server.h"
#include "screen/screen.h"
#include "window/aside.h"
#include "window/window.h"

static struct {
	struct window *window; // or NULL while nobody chooses
	bool same; // only windows of its program
	uint32_t where; // CHOICE_ALL, CHOICE_HERE, or neither
	struct wl_listener hidden;
} choice;

static bool is_same_program(const struct window *one, const struct window *other) {
	const char *names[] = {one->kind->program(one), other->kind->program(other)};
	return names[0] != NULL && names[1] != NULL && strcmp(names[0], names[1]) == 0;
}

// Windows of the workspaces that a screen shows, and those that were put away there, but not aside. Of a window and its
// dialogs only the one that was used last.
static bool can_be_chosen(struct window *window) {
	struct window *other, *root = window_root(window);
	if (!window->shown || window->space == NULL || root->passed_over || (root->aside && !window->seen)) {
		return false;
	}
	const struct screen *screen = window->space->screen;
	if ((choice.where != CHOICE_ALL && screen->space != window->space) ||
			(choice.where == CHOICE_HERE && screen != screens_used(window->server))) {
		return false;
	}
	wl_list_for_each(other, &window->server->windows, link) {
		if (other == window) {
			return true;
		}
		if (window_root(other) == root) {
			return false;
		}
	}
	return false;
}

static void on_hidden(struct wl_listener *listener, void *data);

static void choose(struct server *server, struct window *window) {
	const bool was_open = choice.window != NULL;
	if (was_open) {
		wl_list_remove(&choice.hidden.link);
	}
	choice.window = window;
	if (window != NULL) {
		choice.hidden.notify = on_hidden;
		wl_signal_add(&window->events.hidden, &choice.hidden);
	}
	if (window != NULL || was_open) {
		wl_signal_emit_mutable(&server->events.choice_change, NULL);
	}
}

// The windows are in the order of their use, and stay in it while somebody chooses.
static struct window *beside(struct server *server, struct window *window, bool back) {
	struct wl_list *all = &server->windows, *link = window != NULL ? &window->link : all;
	for (int left = wl_list_length(all) + 1; left > 0; left--) {
		link = back ? link->prev : link->next;
		if (link == all) {
			continue;
		}
		struct window *next = wl_container_of(link, next, link);
		if (can_be_chosen(next) && (!choice.same || window == NULL || is_same_program(next, window))) {
			return next;
		}
	}
	return NULL;
}

static void on_hidden(struct wl_listener *listener, void *data) {
	struct window *window = choice.window, *next = beside(window->server, window, false);
	choose(window->server, next != window ? next : NULL);
}

void choice_step(struct server *server, uint32_t ways) {
	choice.same = (ways & CHOICE_SAME) != 0;
	if (choice.window == NULL) {
		choice.where = ways & (CHOICE_ALL | CHOICE_HERE);
	}
	struct window *from = choice.window != NULL ? choice.window : server->active;
	if (choice.same && from == NULL) {
		return;
	}
	choose(server, beside(server, from, (ways & CHOICE_BACK) != 0));
}

void choice_go(struct server *server, uint32_t ways) {
	choice_cancel();
	choice.same = false;
	choice.where = 0;
	struct window *window = beside(server, server->active, (ways & CHOICE_BACK) != 0);
	if (window != NULL && window != server->active) {
		aside_use(window);
	}
}

bool choice_is_open(void) {
	return choice.window != NULL;
}

struct window *choice_window(void) {
	return choice.window;
}

bool choice_has(struct window *window) {
	return choice.window != NULL && can_be_chosen(window) && (!choice.same || is_same_program(window, choice.window));
}

void choice_cancel(void) {
	if (choice.window != NULL) {
		choose(choice.window->server, NULL);
	}
}

void choice_end(void) {
	struct window *window = choice.window;
	choice_cancel();
	if (window != NULL) {
		aside_use(window);
	}
}

bool choice_press(xkb_keysym_t sign, bool shift) {
	struct window *window = choice.window;
	if (window == NULL) {
		return false;
	}
	struct server *server = window->server;
	switch (sign) {
	case XKB_KEY_Tab:
	case XKB_KEY_ISO_Left_Tab:
		choice_step(server, shift ? CHOICE_BACK : 0);
		break;
	case XKB_KEY_grave:
		choice_step(server, CHOICE_SAME | (shift ? CHOICE_BACK : 0));
		break;
	case XKB_KEY_Right:
	case XKB_KEY_Down:
		choice_step(server, 0);
		break;
	case XKB_KEY_Left:
	case XKB_KEY_Up:
		choice_step(server, CHOICE_BACK);
		break;
	case XKB_KEY_Return:
	case XKB_KEY_space:
		choice_end();
		break;
	case XKB_KEY_F4:
	case XKB_KEY_Delete:
		window->kind->close(window);
		break;
	case XKB_KEY_Escape:
		choice_cancel();
		break;
	default:
		break;
	}
	return true;
}
