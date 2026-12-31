#include "programs/watch.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "base/server.h"
#include "base/text.h"
#include "programs/state.h"
#include "window/window.h"

struct seen {
	struct wl_list link;
	struct window *window;
	char *last; // what was told of it, or NULL
	char id[64]; // as it was told. The window itself has none any more once it is gone
	struct wl_listener change;
	struct wl_listener placed;
	struct wl_listener hidden;
};

static struct {
	struct server *server;
	watch_hear hear; // NULL while nobody does
	struct wl_event_source *soon; // or NULL
	struct wl_list windows;
	char *last_screens;
	struct wl_listener window_shown;
	struct wl_listener spaces_change;
	struct wl_listener screens_change;
	struct wl_listener settings_change;
} parts;

static void add_window(struct text *text, struct window *window) {
	text_add(text, "{\"event\":\"window\",\"window\":");
	state_add_window(text, window);
	text_add(text, "}");
}

static void add_screens(struct text *text) {
	text_add(text, "{\"event\":\"screens\",\"screens\":");
	state_add_screens(text, parts.server);
	text_add(text, "}");
}

// Only when it is not what everybody knows. Whoever hears it may stop to listen.
static void tell(char **last, struct text *text) {
	if (!text->failed && text->bytes != NULL && (*last == NULL || strcmp(*last, text->bytes) != 0)) {
		free(*last);
		*last = text->bytes;
		*text = (struct text){0};
		if (parts.hear != NULL) {
			parts.hear(*last);
		}
	}
	text_finish(text);
}

static void look(void) {
	struct text text = {0};
	add_screens(&text);
	tell(&parts.last_screens, &text);
	struct seen *seen;
	wl_list_for_each_reverse(seen, &parts.windows, link) {
		snprintf(seen->id, sizeof(seen->id), "%s", seen->window->identifier != NULL ? seen->window->identifier : "");
		add_window(&text, seen->window);
		tell(&seen->last, &text);
	}
}

static void tell_all(void *data) {
	parts.soon = NULL;
	look();
}

// After everything that happens at once.
static void tell_soon(void) {
	if (parts.hear != NULL && parts.soon == NULL) {
		parts.soon = wl_event_loop_add_idle(parts.server->loop, tell_all, NULL);
	}
}

static void on_any(struct wl_listener *listener, void *data) {
	tell_soon();
}

static void on_settings_change(struct wl_listener *listener, void *data) {
	if (parts.hear != NULL) {
		parts.hear("{\"event\":\"settings\"}");
	}
}

static void forget(struct seen *seen) {
	wl_list_remove(&seen->link);
	wl_list_remove(&seen->change.link);
	wl_list_remove(&seen->placed.link);
	wl_list_remove(&seen->hidden.link);
	free(seen->last);
	free(seen);
}

static void on_hidden(struct wl_listener *listener, void *data) {
	struct seen *seen = wl_container_of(listener, seen, hidden);
	if (parts.hear != NULL && seen->last != NULL) {
		struct text text = {0};
		text_add(&text, "{\"event\":\"gone\",\"id\":");
		text_add_quoted(&text, seen->id);
		text_add(&text, "}");
		if (!text.failed) {
			parts.hear(text.bytes);
		}
		text_finish(&text);
	}
	forget(seen);
	tell_soon();
}

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

static void on_window_shown(struct wl_listener *listener, void *data) {
	struct window *window = data;
	struct seen *seen = calloc(1, sizeof(*seen));
	if (seen == NULL) {
		return;
	}
	seen->window = window;
	wl_list_insert(&parts.windows, &seen->link);
	listen(&window->events.change, &seen->change, on_any);
	listen(&window->events.placed, &seen->placed, on_any);
	listen(&window->events.hidden, &seen->hidden, on_hidden);
	tell_soon();
}

void watch_start(struct server *server) {
	parts.server = server;
	wl_list_init(&parts.windows);
	listen(&server->events.window_shown, &parts.window_shown, on_window_shown);
	listen(&server->events.spaces_change, &parts.spaces_change, on_any);
	listen(&server->events.screens_change, &parts.screens_change, on_any);
	listen(&server->events.settings_change, &parts.settings_change, on_settings_change);
}

void watch_finish(struct server *server) {
	watch_end();
	struct seen *seen, *next;
	wl_list_for_each_safe(seen, next, &parts.windows, link) {
		forget(seen);
	}
	wl_list_remove(&parts.window_shown.link);
	wl_list_remove(&parts.spaces_change.link);
	wl_list_remove(&parts.screens_change.link);
	wl_list_remove(&parts.settings_change.link);
}

void watch_begin(watch_hear hear) {
	if (parts.hear == NULL) {
		look(); // They have heard it all from watch_tell.
	}
	parts.hear = hear;
}

void watch_end(void) {
	parts.hear = NULL;
	if (parts.soon != NULL) {
		wl_event_source_remove(parts.soon);
		parts.soon = NULL;
	}
	free(parts.last_screens);
	parts.last_screens = NULL;
	struct seen *seen;
	wl_list_for_each(seen, &parts.windows, link) {
		free(seen->last);
		seen->last = NULL;
	}
}

void watch_tell(struct text *text) {
	add_screens(text);
	text_add(text, "\n");
	const struct seen *seen;
	wl_list_for_each_reverse(seen, &parts.windows, link) {
		add_window(text, seen->window);
		text_add(text, "\n");
	}
}
