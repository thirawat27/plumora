#include "screen/space.h"

#include <stdio.h>
#include <wlr/types/wlr_ext_workspace_v1.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "screen/screen.h"
#include "window/desk.h"
#include "window/window.h"
#include "window/windows.h"

static struct {
	struct server *server;
	struct wlr_ext_workspace_manager_v1 *manager;
	struct wl_listener commit;
	struct wl_listener change;
	struct wl_listener space_gone;
	struct wl_listener screen_gone;
} parts;

// The keys

static struct space *numbered(struct server *server, uint32_t number) {
	const struct screen *screen = screens_used(server);
	return screen != NULL && number <= (uint32_t)wl_list_length(&screen->spaces) ? screens_space(screen, number) : NULL;
}

// After the last one comes the first one again.
static struct space *beside(struct server *server, bool right) {
	const struct screen *screen = screens_used(server);
	if (screen == NULL) {
		return NULL;
	}
	const struct wl_list *link = right ? screen->space->link.next : screen->space->link.prev;
	if (link == &screen->spaces) {
		link = right ? link->next : link->prev;
	}
	struct space *space = wl_container_of(link, space, link);
	return space;
}

static void go(struct space *space) {
	if (space != NULL) {
		desk_show(space);
	}
}

static void take(struct server *server, struct space *space) {
	struct window *window = server->active;
	if (space != NULL && window != NULL && window->space != space) {
		windows_send(window, space);
		desk_use(server, window);
	}
}

void space_go(struct server *server, uint32_t number) {
	go(numbered(server, number));
}

void space_go_left(struct server *server, uint32_t value) {
	go(beside(server, false));
}

void space_go_right(struct server *server, uint32_t value) {
	go(beside(server, true));
}

void space_take(struct server *server, uint32_t number) {
	take(server, numbered(server, number));
}

void space_take_left(struct server *server, uint32_t value) {
	take(server, beside(server, false));
}

void space_take_right(struct server *server, uint32_t value) {
	take(server, beside(server, true));
}

// More and fewer

static struct space *add(struct screen *screen, const char *name) {
	return wl_list_length(&screen->spaces) < SPACES_MOST ? screens_add_space(screen, name) : NULL;
}

struct space *spaces_reach(struct screen *screen, unsigned number) {
	bool more = false;
	while ((unsigned)wl_list_length(&screen->spaces) < number && add(screen, NULL) != NULL) {
		more = true;
	}
	if (more) {
		wl_signal_emit_mutable(&parts.server->events.spaces_change, NULL);
	}
	return screens_space(screen, number);
}

static void drop(struct space *space) {
	struct server *server = parts.server;
	struct screen *screen = space->screen;
	if (screen->spaces.next == screen->spaces.prev) {
		return;
	}
	struct wl_list *link = space->link.prev != &screen->spaces ? space->link.prev : space->link.next;
	struct space *other = wl_container_of(link, other, link);
	struct window *window;
	wl_list_for_each(window, &server->windows, link) {
		if (window->space == space) {
			desk_put(window, other);
		}
	}
	if (screen->space == space) {
		desk_show(other);
	}
	screens_remove_space(space);
	wl_signal_emit_mutable(&server->events.spaces_change, NULL);
}

void space_add(struct server *server, uint32_t value) {
	struct screen *screen = screens_used(server);
	if (screen != NULL) {
		go(add(screen, NULL));
	}
}

void space_remove(struct server *server, uint32_t value) {
	const struct screen *screen = screens_used(server);
	if (screen != NULL) {
		drop(screen->space);
	}
}

// What other programs see

static void show_space(struct space *space, uint32_t at) {
	if (space->handle == NULL) {
		space->handle = wlr_ext_workspace_handle_v1_create(parts.manager, NULL,
			EXT_WORKSPACE_HANDLE_V1_WORKSPACE_CAPABILITIES_ACTIVATE | EXT_WORKSPACE_HANDLE_V1_WORKSPACE_CAPABILITIES_REMOVE);
		if (space->handle == NULL) {
			wlr_log_errno(WLR_ERROR, "Cannot tell of a workspace");
			return;
		}
		space->handle->data = space;
	}
	char number[16];
	snprintf(number, sizeof(number), "%u", (unsigned)at + 1);
	wlr_ext_workspace_handle_v1_set_name(space->handle, space->name != NULL ? space->name : number);
	wlr_ext_workspace_handle_v1_set_coordinates(space->handle, &at, 1);
	wlr_ext_workspace_handle_v1_set_active(space->handle, space->screen->space == space);
	wlr_ext_workspace_handle_v1_set_group(space->handle, space->screen->group);
}

static void on_change(struct wl_listener *listener, void *data) {
	struct screen *screen;
	wl_list_for_each(screen, &parts.server->screens, link) {
		if (screen->group == NULL) {
			screen->group = wlr_ext_workspace_group_handle_v1_create(parts.manager,
				EXT_WORKSPACE_GROUP_HANDLE_V1_GROUP_CAPABILITIES_CREATE_WORKSPACE);
			if (screen->group == NULL) {
				wlr_log_errno(WLR_ERROR, "Cannot tell of the workspaces of a screen");
				continue;
			}
			screen->group->data = screen;
			wlr_ext_workspace_group_handle_v1_output_enter(screen->group, screen->output);
		}
		uint32_t at = 0;
		struct space *space;
		wl_list_for_each(space, &screen->spaces, link) {
			show_space(space, at++);
		}
	}
}

static void on_space_gone(struct wl_listener *listener, void *data) {
	struct space *space = data;
	wlr_ext_workspace_handle_v1_destroy(space->handle);
	space->handle = NULL;
}

static void on_screen_gone(struct wl_listener *listener, void *data) {
	struct screen *screen = data;
	wlr_ext_workspace_group_handle_v1_destroy(screen->group);
	screen->group = NULL;
}

static void on_commit(struct wl_listener *listener, void *data) {
	const struct wlr_ext_workspace_v1_commit_event *event = data;
	struct wlr_ext_workspace_v1_request *request, *next;
	wl_list_for_each_safe(request, next, event->requests, link) {
		if (request->type == WLR_EXT_WORKSPACE_V1_REQUEST_CREATE_WORKSPACE) {
			if (request->create_workspace.group != NULL) {
				add(request->create_workspace.group->data, request->create_workspace.name);
				wl_signal_emit_mutable(&parts.server->events.spaces_change, NULL);
			}
		} else if (request->type == WLR_EXT_WORKSPACE_V1_REQUEST_ACTIVATE) {
			if (request->activate.workspace != NULL) {
				desk_show(request->activate.workspace->data);
			}
		} else if (request->type == WLR_EXT_WORKSPACE_V1_REQUEST_REMOVE && request->remove.workspace != NULL) {
			drop(request->remove.workspace->data);
		}
	}
}

static void listen(struct wl_signal *signal, struct wl_listener *listener, wl_notify_func_t notify) {
	listener->notify = notify;
	wl_signal_add(signal, listener);
}

void spaces_start(struct server *server) {
	parts.server = server;
	parts.manager = wlr_ext_workspace_manager_v1_create(server->display, 1);
	listen(&parts.manager->events.commit, &parts.commit, on_commit);
	listen(&server->events.spaces_change, &parts.change, on_change);
	listen(&server->events.space_gone, &parts.space_gone, on_space_gone);
	listen(&server->events.screen_gone, &parts.screen_gone, on_screen_gone);
}

void spaces_finish(struct server *server) {
	wl_list_remove(&parts.commit.link);
	wl_list_remove(&parts.change.link);
	wl_list_remove(&parts.space_gone.link);
	wl_list_remove(&parts.screen_gone.link);
}
