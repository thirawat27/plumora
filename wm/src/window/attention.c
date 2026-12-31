#include "window/attention.h"

#include <wlr/types/wlr_compositor.h>
#include <wlr/types/wlr_xdg_activation_v1.h>
#include <wlr/types/wlr_xdg_shell.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "window/aside.h"
#include "window/window.h"

static struct {
	struct server *server;
	struct wl_listener new_token;
	struct wl_listener request_activate;
} parts;

void attention_call(struct window *window, bool calls) {
	if (window->calls != calls && !(calls && window->active)) {
		window->calls = calls;
		wl_signal_emit_mutable(&window->events.change, window);
	}
}

// What was used then is only compared, so it may be gone by now.
static void on_new_token(struct wl_listener *listener, void *data) {
	struct wlr_xdg_activation_token_v1 *token = data;
	token->data = parts.server->active;
}

static void on_request_activate(struct wl_listener *listener, void *data) {
	const struct wlr_xdg_activation_v1_request_activate_event *event = data;
	const struct wlr_xdg_toplevel *toplevel =
		wlr_xdg_toplevel_try_from_wlr_surface(wlr_surface_get_root_surface(event->surface));
	struct window *window = toplevel != NULL ? toplevel->base->data : NULL;
	if (window == NULL || !window->shown) {
		return;
	}
	// With a seat it came from a key or a button that the program has seen, which wlroots has looked at.
	if (event->token->seat != NULL && event->token->data == parts.server->active && !window->deaf) {
		aside_use(window);
	} else {
		attention_call(window, true);
	}
}

void attention_start(struct server *server) {
	parts.server = server;
	struct wlr_xdg_activation_v1 *activation = wlr_xdg_activation_v1_create(server->display);
	if (activation == NULL) {
		wlr_log(WLR_ERROR, "Programs cannot ask to be looked at");
		wl_list_init(&parts.new_token.link);
		wl_list_init(&parts.request_activate.link);
		return;
	}
	parts.new_token.notify = on_new_token;
	wl_signal_add(&activation->events.new_token, &parts.new_token);
	parts.request_activate.notify = on_request_activate;
	wl_signal_add(&activation->events.request_activate, &parts.request_activate);
}

void attention_finish(struct server *server) {
	wl_list_remove(&parts.new_token.link);
	wl_list_remove(&parts.request_activate.link);
}
