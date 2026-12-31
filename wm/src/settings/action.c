#include "settings/action.h"

#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <wlr/util/edges.h>

#include "base/near.h"
#include "base/run.h"
#include "base/server.h"
#include "base/words.h"
#include "input/across.h"
#include "programs/desktop.h"
#include "programs/state.h"
#include "screen/space.h"
#include "screen/stage.h"
#include "settings/deed.h"
#include "settings/layout.h"
#include "window/adjust.h"
#include "window/aside.h"
#include "window/choice.h"
#include "window/desk.h"
#include "window/rearrange.h"
#include "window/tabs.h"

#define ELSE " else "

static void show_desktop(struct server *server, uint32_t value) {
	desk_clear(server);
}

// Not here and now: a key that does this would take itself away.
static void reload(struct server *server, uint32_t value) {
	wl_signal_emit_mutable(&server->events.reload, NULL);
}

static void end(struct server *server, uint32_t value) {
	wl_display_terminate(server->display);
}

static void do_run(struct server *server, const char *text) {
	run(text);
}

// "firefox", or "firefox else run firefox"
static void do_use(struct server *server, const char *text) {
	const char *other = strstr(text, ELSE);
	char *which = other != NULL ? strndup(text, (size_t)(other - text)) : strdup(text);
	const bool found = which != NULL && state_use(server, which);
	free(which);
	if (!found && other != NULL) {
		char wrong[WORDS_MESSAGE];
		struct orders *orders = orders_read(other + strlen(ELSE), wrong);
		if (orders != NULL) {
			orders_do(server, orders);
			orders_free(orders);
		}
	}
}

static bool can_use(const char *text) {
	const char *other = strstr(text, ELSE);
	char wrong[WORDS_MESSAGE];
	struct orders *orders = other != NULL ? orders_read(other + strlen(ELSE), wrong) : NULL;
	orders_free(orders);
	return other != text && (other == NULL || orders != NULL);
}

static void do_ask(struct server *server, const char *text) {
	desktop_ask(text);
}

static void do_nothing(struct server *server, uint32_t value) {
}

// The first of some programs that is installed.
#define FIRST "h() { [ \"$1\" ] && command -v \"$1\" >/dev/null && exec \"$@\"; }; "
#define TERMINAL FIRST "h $TERMINAL; h foot; h kitty; h alacritty; h ghostty; h wezterm; h konsole; h ptyxis; h kgx; " \
	"h gnome-terminal; h xfce4-terminal; h xterm"
#define LAUNCHER FIRST "h fuzzel; h wofi --show drun; h rofi -show drun; h wmenu-run; h bemenu-run"
#define PICTURE \
	"d=$(xdg-user-dir PICTURES 2>/dev/null || echo ~/Pictures); mkdir -p \"$d\" && " \
	"exec grim \"$d/$(date +%Y-%m-%d-%H%M%S).png\""

static const struct action {
	const char *name; // a # stands for a number from 1 on
	void (*does)(struct server *server, uint32_t value);
	void (*turns)(struct server *server, uint32_t change); // or this, with "on", "off" or nothing behind its name
	void (*says)(struct server *server, const char *text); // or this, with what is behind its name
	bool (*can_say)(const char *text); // whether that makes sense, or NULL when everything does
	const char *line; // or this, for the shell, when no desktop knows the action
	uint32_t value;
	const char *help;
} all[] = {
	{"windows next", .does = choice_step, .value = 0,
		.help = "Choose a window as long as the key beside it is held, such as Alt"},
	{"windows previous", .does = choice_step, .value = CHOICE_BACK, .help = "The same backwards"},
	{"windows same next", .does = choice_step, .value = CHOICE_SAME,
		.help = "Choose among the windows of the same program"},
	{"windows same previous", .does = choice_step, .value = CHOICE_SAME | CHOICE_BACK, .help = "The same backwards"},
	{"close", .does = deed_close, .value = 0, .help = "Close the window"},
	{"menu", .does = deed_menu, .value = 0, .help = "Show the menu of the window"},
	{"move", .does = deed_adjust, .value = ADJUST_PLACE,
		.help = "Move the window with the arrows. Enter keeps it, Escape takes it back"},
	{"resize", .does = deed_adjust, .value = ADJUST_SIZE, .help = "Change the size of the window with the arrows"},
	{"show-desktop", .does = show_desktop, .value = 0, .help = "Put all windows away, or bring them back"},
	{"on-top", .turns = deed_on_top, .help = "Keep the window in front of all others, or no longer"},
	{"everywhere", .turns = deed_everywhere, .help = "Show the window on every workspace, or no longer"},
	{"roll", .does = deed_roll, .value = 1, .help = "Show only the title of the window"},
	{"unroll", .does = deed_roll, .value = 0, .help = "Show all of the window again"},
	{"snap left", .does = deed_snap, .value = WLR_EDGE_LEFT, .help = "Put the window on the left half of the screen"},
	{"snap right", .does = deed_snap, .value = WLR_EDGE_RIGHT, .help = "On the right half"},
	{"snap up", .does = deed_snap, .value = WLR_EDGE_TOP, .help = "On the upper half, or the whole screen"},
	{"snap down", .does = deed_snap, .value = WLR_EDGE_BOTTOM, .help = "On the lower half, or back to where it was"},
	{"arrange next", .does = rearrange_next_way, .value = 0,
		.help = "Let the windows of the workspace arrange themselves in another way, or not at all"},
	{"float", .turns = deed_float, .help = "Let the window go free, or arrange it again"},
	{"widen", .does = rearrange_widen, .value = 0,
		.help = "Give the window another width among those that arrange themselves"},
	{"join", .does = rearrange_join, .value = 0, .help = "Put the window into the column beside it, or take it out"},
	{"look left", .does = rearrange_look_toward, .value = WLR_EDGE_LEFT,
		.help = "Use the window to the left of this one"},
	{"look right", .does = rearrange_look_toward, .value = WLR_EDGE_RIGHT, .help = "To the right"},
	{"look up", .does = rearrange_look_toward, .value = WLR_EDGE_TOP, .help = "Above"},
	{"look down", .does = rearrange_look_toward, .value = WLR_EDGE_BOTTOM, .help = "Below"},
	{"aside show", .does = aside_show, .value = 0, .help = "Call the windows that were put aside, or send them away"},
	{"aside", .turns = deed_aside, .help = "Put the window aside, or take it back"},
	{"tabs", .does = tabs_change, .value = 0,
		.help = "Put the window into the tabs of the one behind it, or take it out"},
	{"tab next", .does = tabs_go, .value = 0, .help = "Go to the next tab"},
	{"tab previous", .does = tabs_go, .value = 1, .help = "To the one before"},
	{"tab take next", .does = tabs_carry, .value = 0, .help = "Move the tab to the right"},
	{"tab take previous", .does = tabs_carry, .value = 1, .help = "To the left"},
	{"workspace previous", .does = space_go_left, .value = 0, .help = "Go to the workspace on the left"},
	{"workspace next", .does = space_go_right, .value = 0, .help = "To the one on the right"},
	{"workspace take previous", .does = space_take_left, .value = 0,
		.help = "Take the window along to the workspace on the left"},
	{"workspace take next", .does = space_take_right, .value = 0, .help = "To the one on the right"},
	{"workspace add", .does = space_add, .value = 0, .help = "Make another workspace"},
	{"workspace remove", .does = space_remove, .value = 0,
		.help = "Remove the workspace. Its windows go to the one before it"},
	{"screen next", .does = across_go, .value = 0, .help = "Go to the next screen"},
	{"screen take next", .does = across_take, .value = 0, .help = "Take the window to the next screen"},
	{"screen swap", .does = across_swap, .value = 0, .help = "Swap the windows of two screens"},
	{"screen take previous", .does = across_take, .value = 1, .help = "Take the window to the screen before"},
	{"stage", .does = stage_change, .value = 0, .help = "Make the screen a stage for others to look at, or no longer"},
	{"stage hold", .does = stage_hold, .value = 0, .help = "Hold the picture of the stage still, or no longer"},
	{"maximize", .turns = deed_maximize, .help = "Let the window fill the screen, or not"},
	{"fullscreen", .turns = deed_fullscreen, .help = "Without the bars and its title, or not"},
	{"hide", .turns = deed_hide, .help = "Put the window away"},
	{"title", .turns = deed_title, .help = "Let the window have a title, or none"},
	{"use", .says = do_use, .can_say = can_use,
		.help = "Go to a window of this program. \"use firefox else run firefox\" starts it when there is none"},
	{"center", .does = deed_center, .help = "Put the window into the middle of the screen"},
	{"size", .says = deed_size, .can_say = deed_can_size,
		.help = "Give the window a size, such as \"size 800x600\" or \"size 50%x100%\""},
	{"place", .says = deed_place, .can_say = deed_can_place,
		.help = "Put the window there, such as \"place 0 0\" or \"place 100% 50%\""},
	{"workspace #", .does = space_go, .help = "Go to the workspace with this number"},
	{"workspace take #", .does = space_take, .help = "Take the window along to the workspace with this number"},
	{"layout next", .does = layout_go, .value = 1, .help = "Type with the next layout of the keyboard"},
	{"layout previous", .does = layout_go, .value = 0, .help = "With the one before"},
	{"terminal", .line = TERMINAL, .help = "Open a terminal: that of $TERMINAL, or the first one that is installed"},
	{"launcher", .line = LAUNCHER, .help = "Open a list of all programs"},
	{"picture", .line = PICTURE, .help = "Keep a picture of the screen in the folder Pictures. This needs grim"},
	{"volume up", .line = "wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+", .help = "Make it louder"},
	{"volume down", .line = "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-", .help = "Less loud"},
	{"volume mute", .line = "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle", .help = "Turn the sound off or on"},
	{"microphone mute", .line = "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle", .help = "The microphone off or on"},
	{"brightness up", .line = "brightnessctl set 5%+", .help = "Make the screen brighter"},
	{"brightness down", .line = "brightnessctl -n set 5%-", .help = "Less bright"},
	{"play", .line = "playerctl play-pause", .help = "Let the music play, or pause"},
	{"play next", .line = "playerctl next", .help = "Play what comes next"},
	{"play previous", .line = "playerctl previous", .help = "Or what was before"},
	{"run", .says = do_run, .help = "Start a program: everything to the end of the line belongs to it"},
	{"ask", .says = do_ask, .help = "Ask the programs of the desktop for something that they know, such as Plumora"},
	{"reload", .does = reload, .help = "Read the settings again, which also happens whenever they are saved"},
	{"end", .does = end, .help = "End Luminus and all programs in it"},
	{"none", .does = do_nothing, .help = "Nothing: this takes a usual key away"},
};

enum {
	COUNT = sizeof(all) / sizeof(all[0]),
	MOST = 16, // things to do with one key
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
	if (action->says != NULL) {
		if (!words_begin(text, action->name, &rest) || rest[0] == '\0' ||
				(action->can_say != NULL && !action->can_say(rest))) {
			return false;
		}
		order->text = strdup(rest);
		return order->text != NULL;
	}
	return strcasecmp(action->name, text) == 0;
}

static bool read_one(struct orders *orders, const char *text) {
	for (int at = 0; at < COUNT; at++) {
		if (fits(&all[at], text, &orders->list[orders->count])) {
			orders->count++;
			return true;
		}
	}
	return false;
}

static void complain(const char *text, char wrong[]) {
	struct near near = near_to(text);
	const struct action *known = NULL; // one that is right as far as its name
	for (int at = 0; at < COUNT; at++) {
		const char *rest;
		near_try(&near, all[at].name);
		known = (all[at].turns != NULL || all[at].says != NULL) && words_begin(text, all[at].name, &rest) ? &all[at] : known;
	}
	if (text[0] == '\0') {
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

struct orders *orders_read(const char *text, char wrong[]) {
	struct orders *orders = calloc(1, sizeof(*orders));
	char *copy = strdup(text), *rest = copy;
	wrong[0] = '\0';
	if (orders == NULL || copy == NULL) {
		snprintf(wrong, WORDS_MESSAGE, "There is no memory left");
	}
	while (wrong[0] == '\0' && rest != NULL) {
		const char *after;
		char *part = words_trim(rest);
		// The shell also knows commas.
		const char *comma = strchr(part, ','), *other = strstr(part, ELSE);
		if (words_begin(part, "run", &after) ||
				(words_begin(part, "use", &after) && other != NULL && (comma == NULL || other < comma))) {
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

static void do_one(struct server *server, const struct order *order, uint32_t bare) {
	const struct action *action = order->action;
	if (action->line != NULL) {
		if (!desktop_ask(action->name)) {
			run(action->line);
		}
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
		do_one(server, &orders->list[at], CHANGE_OTHER);
	}
}

void orders_do_new(struct server *server, const struct orders *orders) {
	for (int at = 0; at < orders->count; at++) {
		do_one(server, &orders->list[at], CHANGE_ON);
	}
}

void actions_print(FILE *file) {
	for (int at = 0; at < COUNT; at++) {
		char name[64];
		snprintf(name, sizeof(name), "%s%s", all[at].name, all[at].turns != NULL ? " [on|off]" : "");
		fprintf(file, "%-24s %s\n", name, all[at].help);
	}
}
