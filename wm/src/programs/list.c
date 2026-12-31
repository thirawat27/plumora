#include "programs/list.h"

#include <stdio.h>
#include <stdlib.h>
#include <wlr/types/wlr_ext_foreign_toplevel_list_v1.h>
#include <wlr/types/wlr_ext_image_capture_source_v1.h>
#include <wlr/types/wlr_foreign_toplevel_management_v1.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "draw/picture.h"
#include "window/aside.h"
#include "window/choice.h"
#include "window/desk.h"
#include "window/window.h"
#include "window/windows.h"

struct entry {
	struct window *window;
	struct wlr_foreign_toplevel_handle_v1 *handle; // NULL while bars do not hear of it, as the next one
	struct wlr_ext_foreign_toplevel_handle_v1 *name;
	struct wlr_output *output; // where it is, or NULL
	char identifier[64]; // which stays while it is not on the list
	struct picture *picture; // NULL until somebody asks for it

	struct wl_listener change;
	struct wl_listener hidden;
	struct wl_listener request_activate;
	struct wl_listener request_maximize;
	struct wl_listener request_minimize;
	struct wl_listener request_fullscreen;
	struct wl_listener request_close;
};

static struct {
	struct wlr_foreign_toplevel_manager_v1 *handles;
	struct wlr_ext_foreign_toplevel_list_v1 *names;
	struct wl_listener window_shown;
	struct wl_listener picture_request;
} parts;

static void show(struct entry *entry) {
	const struct window *window = entry->window;
	const char *title = window->kind->title(window);
	const char *program = window->kind->program(window);
	title = title != NULL ? title : "";
	program = program != NULL ? program : "";
	wlr_foreign_toplevel_handle_v1_set_title(entry->handle, title);
	wlr_foreign_toplevel_handle_v1_set_app_id(entry->handle, program);
	wlr_foreign_toplevel_handle_v1_set_activated(entry->handle, window->active);
	wlr_foreign_toplevel_handle_v1_set_maximized(entry->handle, window->maximized);
	wlr_foreign_toplevel_handle_v1_set_minimized(entry->handle, window->minimized);
	wlr_foreign_toplevel_handle_v1_set_fullscreen(entry->handle, window->fullscreen);
	struct wlr_output *output = window->space != NULL ? window->space->screen->output : NULL;
	if (entry->output != output) {
		if (entry->output != NULL) {
			wlr_foreign_toplevel_handle_v1_output_leave(entry->handle, entry->output);
		}
		if (output != NULL) {
			wlr_foreign_toplevel_handle_v1_output_enter(entry->handle, output);
		}
		entry->output = output;
	}
	const struct wlr_ext_foreign_toplevel_handle_v1_state state = {.title = title, .app_id = program};
	wlr_ext_foreign_toplevel_handle_v1_update_state(entry->name, &state);
}

static void leave(struct entry *entry) {
	if (entry->handle == NULL) {
		return;
	}
	wl_list_remove(&entry->request_activate.link);
	wl_list_remove(&entry->request_maximize.link);
	wl_list_remove(&entry->request_minimize.link);
	wl_list_remove(&entry->request_fullscreen.link);
	wl_list_remove(&entry->request_close.link);
	wlr_foreign_toplevel_handle_v1_destroy(entry->handle);
	wlr_ext_foreign_toplevel_handle_v1_destroy(entry->name);
	entry->handle = NULL;
	entry->name = NULL;
	entry->output = NULL;
}

static void on_hidden(struct wl_listener *listener, void *data) {
	struct entry *entry = wl_container_of(listener, entry, hidden);
	wl_list_remove(&entry->change.link);
	wl_list_remove(&entry->hidden.link);
	if (entry->picture != NULL) {
		picture_destroy(entry->picture);
	}
	entry->window->identifier = NULL;
	leave(entry);
	free(entry);
}

static void on_request_activate(struct wl_listener *listener, void *data) {
	struct entry *entry = wl_container_of(listener, entry, request_activate);
	choice_cancel();
	aside_use(entry->window);
}

static void on_request_maximize(struct wl_listener *listener, void *data) {
	struct entry *entry = wl_container_of(listener, entry, request_maximize);
	const struct wlr_foreign_toplevel_handle_v1_maximized_event *event = data;
	windows_maximize(entry->window, event->maximized);
}

static void on_request_minimize(struct wl_listener *listener, void *data) {
	struct entry *entry = wl_container_of(listener, entry, request_minimize);
	const struct wlr_foreign_toplevel_handle_v1_minimized_event *event = data;
	desk_minimize(entry->window, event->minimized);
}

static void on_request_fullscreen(struct wl_listener *listener, void *data) {
	struct entry *entry = wl_container_of(listener, entry, request_fullscreen);
	const struct wlr_foreign_toplevel_handle_v1_fullscreen_event *event = data;
	windows_fullscreen(entry->window, event->fullscreen, event->output);
}

static void on_request_close(struct wl_listener *listener, void *data) {
	struct entry *entry = wl_container_of(listener, entry, request_close);
	entry->window->kind->close(entry->window);
}

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

static bool enter(struct entry *entry) {
	const struct wlr_ext_foreign_toplevel_handle_v1_state state = {.title = "", .app_id = ""};
	entry->handle = wlr_foreign_toplevel_handle_v1_create(parts.handles);
	entry->name = entry->handle != NULL ? wlr_ext_foreign_toplevel_handle_v1_create(parts.names, &state) : NULL;
	if (entry->name == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot put a window on the list");
		if (entry->handle != NULL) {
			wlr_foreign_toplevel_handle_v1_destroy(entry->handle);
			entry->handle = NULL;
		}
		return false;
	}
	entry->name->data = entry;
	snprintf(entry->identifier, sizeof(entry->identifier), "%s", entry->name->identifier);
	listen(&entry->handle->events.request_activate, &entry->request_activate, on_request_activate);
	listen(&entry->handle->events.request_maximize, &entry->request_maximize, on_request_maximize);
	listen(&entry->handle->events.request_minimize, &entry->request_minimize, on_request_minimize);
	listen(&entry->handle->events.request_fullscreen, &entry->request_fullscreen, on_request_fullscreen);
	listen(&entry->handle->events.request_close, &entry->request_close, on_request_close);
	return true;
}

static void on_change(struct wl_listener *listener, void *data) {
	struct entry *entry = wl_container_of(listener, entry, change);
	if (entry->window->unlisted) {
		leave(entry);
	} else if (entry->handle != NULL || enter(entry)) {
		show(entry);
	}
}

static void on_window_shown(struct wl_listener *listener, void *data) {
	struct window *window = data;
	struct entry *entry = calloc(1, sizeof(*entry));
	if (entry == NULL || !enter(entry)) {
		free(entry);
		return;
	}
	entry->window = window;
	window->identifier = entry->identifier;
	listen(&window->events.change, &entry->change, on_change);
	listen(&window->events.hidden, &entry->hidden, on_hidden);
	show(entry);
}

static void on_picture_request(struct wl_listener *listener, void *data) {
	struct wlr_ext_foreign_toplevel_image_capture_source_manager_v1_request *request = data;
	struct entry *entry = request->toplevel_handle->data;
	if (entry == NULL) {
		return;
	}
	if (entry->picture == NULL) {
		entry->picture = picture_create(entry->window);
	}
	if (entry->picture != NULL) {
		wlr_ext_foreign_toplevel_image_capture_source_manager_v1_request_accept(request,
			picture_source(entry->picture));
	}
}

void list_start(struct server *server) {
	parts.handles = wlr_foreign_toplevel_manager_v1_create(server->display);
	parts.names = wlr_ext_foreign_toplevel_list_v1_create(server->display, 1);
	listen(&server->events.window_shown, &parts.window_shown, on_window_shown);
	wl_list_init(&parts.picture_request.link);
	if (server->trusts_all) {
		struct wlr_ext_foreign_toplevel_image_capture_source_manager_v1 *pictures =
			wlr_ext_foreign_toplevel_image_capture_source_manager_v1_create(server->display, 1);
		listen(&pictures->events.new_request, &parts.picture_request, on_picture_request);
	}
}

void list_finish(struct server *server) {
	wl_list_remove(&parts.window_shown.link);
	wl_list_remove(&parts.picture_request.link);
}
