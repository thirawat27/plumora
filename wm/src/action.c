#include "action.h"

#include <stdint.h>
#include <string.h>
#include <wlr/util/edges.h>

#include "across.h"
#include "adjust.h"
#include "aside.h"
#include "choice.h"
#include "desk.h"
#include "desktop.h"
#include "rearrange.h"
#include "server.h"
#include "snap.h"
#include "space.h"
#include "stage.h"
#include "tabs.h"
#include "window.h"
#include "windows.h"

static void close(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		server->active->kind->close(server->active);
	}
}

static void snap(struct server *server, uint32_t direction) {
	if (server->active != NULL) {
		snap_toward(server->active, direction);
	}
}

static void keep_on_top(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		desk_keep_on_top(server->active, !server->active->on_top);
	}
}

static void keep_everywhere(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		desk_keep_everywhere(server->active, !window_root(server->active)->everywhere);
	}
}

static void roll(struct server *server, uint32_t rolled) {
	if (server->active != NULL) {
		desk_roll(server->active, rolled != 0);
	}
}

static void adjust(struct server *server, uint32_t what) {
	if (server->active != NULL) {
		adjust_begin(server->active, (enum adjust)what);
	}
}

static void ask_menu(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		desktop_ask_menu(server->active, server->active->box.x, server->active->box.y);
	}
}

static void show_desktop(struct server *server, uint32_t value) {
	desk_clear(server);
}

static void maximize(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		windows_maximize(server->active, !server->active->maximized);
	}
}

static void fullscreen(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		windows_fullscreen(server->active, !server->active->fullscreen, NULL);
	}
}

static void hide(struct server *server, uint32_t value) {
	if (server->active != NULL) {
		desk_minimize(server->active, true);
	}
}

static const struct action {
	const char *name;
	void (*does)(struct server *server, uint32_t value);
	uint32_t value;
} all[] = {
	{"windows next", choice_step, 0},
	{"windows previous", choice_step, CHOICE_BACK},
	{"windows same next", choice_step, CHOICE_SAME},
	{"windows same previous", choice_step, CHOICE_SAME | CHOICE_BACK},
	{"close", close, 0},
	{"menu", ask_menu, 0},
	{"move", adjust, ADJUST_PLACE},
	{"resize", adjust, ADJUST_SIZE},
	{"show-desktop", show_desktop, 0},
	{"on-top", keep_on_top, 0},
	{"everywhere", keep_everywhere, 0},
	{"roll", roll, 1},
	{"unroll", roll, 0},
	{"snap left", snap, WLR_EDGE_LEFT},
	{"snap right", snap, WLR_EDGE_RIGHT},
	{"snap up", snap, WLR_EDGE_TOP},
	{"snap down", snap, WLR_EDGE_BOTTOM},
	{"arrange next", rearrange_next_way, 0},
	{"float", rearrange_loosen, 0},
	{"widen", rearrange_widen, 0},
	{"join", rearrange_join, 0},
	{"look left", rearrange_look_toward, WLR_EDGE_LEFT},
	{"look right", rearrange_look_toward, WLR_EDGE_RIGHT},
	{"look up", rearrange_look_toward, WLR_EDGE_TOP},
	{"look down", rearrange_look_toward, WLR_EDGE_BOTTOM},
	{"aside show", aside_show, 0},
	{"aside", aside_change, 0},
	{"tabs", tabs_change, 0},
	{"tab next", tabs_go, 0},
	{"tab previous", tabs_go, 1},
	{"tab take next", tabs_carry, 0},
	{"tab take previous", tabs_carry, 1},
	{"workspace previous", space_go_left, 0},
	{"workspace next", space_go_right, 0},
	{"workspace take previous", space_take_left, 0},
	{"workspace take next", space_take_right, 0},
	{"workspace add", space_add, 0},
	{"workspace remove", space_remove, 0},
	{"screen next", across_go, 0},
	{"screen take next", across_take, 0},
	{"screen swap", across_swap, 0},
	{"screen take previous", across_take, 1},
	{"stage", stage_change, 0},
	{"stage hold", stage_hold, 0},
	{"maximize", maximize, 0},
	{"fullscreen", fullscreen, 0},
	{"hide", hide, 0},
	{"workspace 1", space_go, 1},
	{"workspace 2", space_go, 2},
	{"workspace 3", space_go, 3},
	{"workspace 4", space_go, 4},
	{"workspace 5", space_go, 5},
	{"workspace 6", space_go, 6},
	{"workspace 7", space_go, 7},
	{"workspace 8", space_go, 8},
	{"workspace 9", space_go, 9},
	{"workspace take 1", space_take, 1},
	{"workspace take 2", space_take, 2},
	{"workspace take 3", space_take, 3},
	{"workspace take 4", space_take, 4},
	{"workspace take 5", space_take, 5},
	{"workspace take 6", space_take, 6},
	{"workspace take 7", space_take, 7},
	{"workspace take 8", space_take, 8},
	{"workspace take 9", space_take, 9},
};

const struct action *action_find(const char *name) {
	for (size_t at = 0; at < sizeof(all) / sizeof(all[0]); at++) {
		if (strcmp(all[at].name, name) == 0) {
			return &all[at];
		}
	}
	return NULL;
}

void action_do(struct server *server, const struct action *action) {
	action->does(server, action->value);
}

void action_ask(struct server *server, const char *name) {
	const struct action *action = action_find(name);
	if (action != NULL) {
		action_do(server, action);
	} else {
		desktop_ask(name);
	}
}
