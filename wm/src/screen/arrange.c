#include "screen/arrange.h"

#include <stdbool.h>
#include <stdlib.h>
#include <wlr/backend.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/types/wlr_output_management_v1.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "screen/screen.h"
#include "screen/space.h"
#include "screen/wanted.h"
#include "settings/settings.h"

static struct {
	struct server *server;
	struct wlr_output_manager_v1 *manager;
	struct wl_listener apply;
	struct wl_listener test;
	struct wl_listener change;
	struct wl_listener settings_change;
} parts;

static void tell_of(struct wlr_output_configuration_v1 *all, const struct wl_list *screens) {
	const struct screen *screen;
	wl_list_for_each(screen, screens, link) {
		struct wlr_output_configuration_head_v1 *head = wlr_output_configuration_head_v1_create(all, screen->output);
		if (head != NULL) {
			head->state.x = screen->setup.x;
			head->state.y = screen->setup.y;
		}
	}
}

static void on_change(struct wl_listener *listener, void *data) {
	struct wlr_output_configuration_v1 *all = wlr_output_configuration_v1_create();
	if (all == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot tell of the screens");
		return;
	}
	tell_of(all, &parts.server->screens);
	tell_of(all, &parts.server->screens_off);
	wlr_output_manager_v1_set_configuration(parts.manager, all);
}

static bool can_do(struct wlr_output_configuration_v1 *all) {
	const struct wlr_output_configuration_head_v1 *head;
	bool any = false;
	wl_list_for_each(head, &all->heads, link) {
		any = any || head->state.enabled;
		// Buttons have to fit on it, and be larger than a dot.
		if (head->state.enabled && (head->state.scale < 0.5f || head->state.scale > 8)) {
			return false;
		}
	}
	if (!any) {
		// Nobody could see how to turn one on again.
		return false;
	}
	size_t count;
	struct wlr_backend_output_state *states = wlr_output_configuration_v1_build_state(all, &count);
	const bool can = states != NULL && wlr_backend_test(parts.server->backend, states, count);
	for (size_t at = 0; states != NULL && at < count; at++) {
		wlr_output_state_finish(&states[at].base);
	}
	free(states);
	return can;
}

static struct setup setup_of(const struct wlr_output_head_v1_state *state) {
	const bool listed = state->mode != NULL;
	return (struct setup){
		.on = state->enabled,
		.width = listed ? state->mode->width : state->custom_mode.width,
		.height = listed ? state->mode->height : state->custom_mode.height,
		.refresh = listed ? state->mode->refresh : state->custom_mode.refresh,
		.scale = state->scale,
		.transform = state->transform,
		.adaptive = state->adaptive_sync_enabled,
		.placed = true,
		.x = state->x,
		.y = state->y,
	};
}

// Those that go off come first, because a card has only so many lines to screens.
static bool set_all(struct wlr_output_configuration_v1 *all) {
	const struct wlr_output_configuration_head_v1 *head;
	for (int on = 0; on < 2; on++) {
		wl_list_for_each(head, &all->heads, link) {
			struct screen *screen = screens_any(parts.server, head->state.output);
			const struct setup setup = setup_of(&head->state);
			if (setup.on == (on == 1) && (screen == NULL || !screens_set(screen, &setup))) {
				return false;
			}
		}
	}
	return true;
}

static void on_apply(struct wl_listener *listener, void *data) {
	struct wlr_output_configuration_v1 *all = data;
	struct wlr_output_configuration_v1 *before = wlr_output_configuration_v1_create();
	bool done = before != NULL && can_do(all);
	if (done) {
		tell_of(before, &parts.server->screens);
		tell_of(before, &parts.server->screens_off);
		done = set_all(all);
		if (!done) {
			wlr_log(WLR_ERROR, "The screens cannot do this. They stay as they were");
			set_all(before);
		}
	}
	if (done) {
		wlr_output_configuration_v1_send_succeeded(all);
	} else {
		wlr_output_configuration_v1_send_failed(all);
	}
	if (before != NULL) {
		wlr_output_configuration_v1_destroy(before);
	}
	wlr_output_configuration_v1_destroy(all);
	// Not all that has changed moves a screen.
	on_change(NULL, NULL);
}

static void on_test(struct wl_listener *listener, void *data) {
	struct wlr_output_configuration_v1 *all = data;
	if (can_do(all)) {
		wlr_output_configuration_v1_send_succeeded(all);
	} else {
		wlr_output_configuration_v1_send_failed(all);
	}
	wlr_output_configuration_v1_destroy(all);
}

// The settings

static struct screen *next_to_change(const struct wl_list *screens, bool on, struct setup *wanted) {
	struct screen *screen;
	wl_list_for_each(screen, screens, link) {
		*wanted = screen->first;
		wanted_apply(screen->output, screen->name, wanted);
		if (wanted->on == on && !mode_same(wanted, &screen->wanted)) {
			return screen;
		}
	}
	return NULL;
}

// Every screen for which the lines say something else than before. What was changed in another way since then stays.
static void on_settings_change(struct wl_listener *listener, void *data) {
	struct server *server = parts.server;
	struct setup wanted;
	struct screen *screen;
	// Those that go on come first, so that there is always one to look at.
	for (int off = 0; off < 2; off++) {
		while ((screen = next_to_change(&server->screens, off == 0, &wanted)) != NULL ||
				(screen = next_to_change(&server->screens_off, off == 0, &wanted)) != NULL) {
			screen->wanted = wanted;
			const bool last = screen->scene_output != NULL && wl_list_length(&server->screens) == 1;
			if ((off == 1 && last) || !screens_set(screen, &wanted)) {
				wlr_log(WLR_ERROR, "The screen %s %s", screen->output->name,
					off == 1 && last ? "stays on, as there is no other one" : "cannot do what the settings say");
			}
		}
	}
	wl_list_for_each(screen, &server->screens, link) {
		spaces_reach(screen, (unsigned)settings()->workspaces);
	}
	on_change(NULL, NULL);
}

void arrange_start(struct server *server) {
	parts.server = server;
	parts.manager = wlr_output_manager_v1_create(server->display);
	parts.apply.notify = on_apply;
	wl_signal_add(&parts.manager->events.apply, &parts.apply);
	parts.test.notify = on_test;
	wl_signal_add(&parts.manager->events.test, &parts.test);
	parts.change.notify = on_change;
	wl_signal_add(&server->events.screens_change, &parts.change);
	parts.settings_change.notify = on_settings_change;
	wl_signal_add(&server->events.settings_change, &parts.settings_change);
}

void arrange_finish(struct server *server) {
	wl_list_remove(&parts.apply.link);
	wl_list_remove(&parts.test.link);
	wl_list_remove(&parts.change.link);
	wl_list_remove(&parts.settings_change.link);
}
