#include "settings/table.h"

#include <stdlib.h>
#include <string.h>
#include <wlr/util/edges.h>

#include "base/run.h"
#include "base/server.h"
#include "base/words.h"
#include "input/across.h"
#include "input/grab.h"
#include "programs/desktop.h"
#include "screen/extra.h"
#include "screen/space.h"
#include "screen/stage.h"
#include "screen/zoom.h"
#include "settings/bounds.h"
#include "settings/deed.h"
#include "settings/layout.h"
#include "window/adjust.h"
#include "window/aside.h"
#include "window/choice.h"
#include "window/desk.h"
#include "window/rearrange.h"
#include "window/tabs.h"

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
// "1280x720"
static bool read_size(const char *text, int *width, int *height) {
	char *copy = strdup(text), *down = copy != NULL ? strchr(copy, 'x') : NULL;
	if (down != NULL) {
		*down++ = '\0';
	}
	const bool can = down != NULL && words_number(copy, 64, 8192, width) && words_number(down, 64, 8192, height);
	free(copy);
	return can;
}

static bool can_add_screen(const char *text) {
	int width, height;
	return read_size(text, &width, &height);
}

static void do_add_screen(struct server *server, const char *text) {
	int width, height;
	if (read_size(text, &width, &height)) {
		extra_add(server, width, height);
	}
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

const struct action table[] = {
	{"windows next", .does = choice_step, .value = 0,
		.help = "Choose a window as long as the key beside it is held, such as Alt"},
	{"windows previous", .does = choice_step, .value = CHOICE_BACK, .help = "The same backwards"},
	{"windows same next", .does = choice_step, .value = CHOICE_SAME,
		.help = "Choose among the windows of the same program"},
	{"windows same previous", .does = choice_step, .value = CHOICE_SAME | CHOICE_BACK, .help = "The same backwards"},
	{"windows all next", .does = choice_step, .value = CHOICE_ALL,
		.help = "Choose among the windows of all workspaces"},
	{"windows all previous", .does = choice_step, .value = CHOICE_ALL | CHOICE_BACK, .help = "The same backwards"},
	{"windows here next", .does = choice_step, .value = CHOICE_HERE, .help = "Choose among those of this screen"},
	{"windows here previous", .does = choice_step, .value = CHOICE_HERE | CHOICE_BACK, .help = "The same backwards"},
	{"close", .does = deed_close, .value = 0, .help = "Close the window"},
	{"kill", .does = deed_kill, .help = "End the program of the window at once. What is not saved is lost"},
	{"menu", .does = deed_menu, .value = 0, .help = "Show the menu of the window"},
	{"move", .does = deed_adjust, .value = ADJUST_PLACE, .holds = grab_move,
		.help = "Move the window with the arrows, or the mouse. Enter keeps it, Escape takes it back"},
	{"resize", .does = deed_adjust, .value = ADJUST_SIZE, .holds = grab_resize_nearest,
		.help = "Change the size of the window with the arrows, or the mouse"},
	{"show-desktop", .does = show_desktop, .value = 0, .help = "Put all windows away, or bring them back"},
	{"on-top", .turns = deed_on_top, .help = "Keep the window in front of all others, or no longer"},
	{"on-bottom", .turns = deed_on_bottom, .help = "Keep the window behind all others, or no longer"},
	{"raise", .does = deed_raise, .help = "Put the window in front of the others, until another one is used"},
	{"lower", .does = deed_lower, .help = "Put it behind the others. It keeps the keyboard"},
	{"everywhere", .turns = deed_everywhere, .help = "Show the window on every workspace, or no longer"},
	{"roll", .does = deed_roll, .value = 1, .help = "Show only the title of the window"},
	{"unroll", .does = deed_roll, .value = 0, .help = "Show all of the window again"},
	{"snap left", .does = deed_snap, .value = WLR_EDGE_LEFT, .help = "Put the window on the left half of the screen"},
	{"snap right", .does = deed_snap, .value = WLR_EDGE_RIGHT, .help = "On the right half"},
	{"snap up", .does = deed_snap, .value = WLR_EDGE_TOP, .help = "On the upper half, or the whole screen"},
	{"snap down", .does = deed_snap, .value = WLR_EDGE_BOTTOM, .help = "On the lower half, or back to where it was"},
	{"fill", .says = bounds_fill, .can_say = bounds_can_fill,
		.help = "Put the window on a half or a quarter of the screen, such as \"fill left\" or \"fill up-right\""},
	{"back", .does = deed_back, .help = "Take the window back to where it was before it filled something"},
	{"go", .says = bounds_go, .can_say = bounds_can_go,
		.help = "Move the window up to the next edge, such as \"go left\", past all windows with \"go left far\", or "
			"by \"go left 50\" points or \"go up 10%\" of the screen"},
	{"grow", .says = bounds_grow, .can_say = bounds_can_change,
		.help = "Move one side of the window out to the next edge, such as \"grow left\", or by \"grow down 50\""},
	{"shrink", .says = bounds_shrink, .can_say = bounds_can_change,
		.help = "Move one side of the window in, such as \"shrink left\" or \"shrink down 10%\""},
	{"fit", .does = bounds_fit, .help = "Make a window that is larger than the screen fit on it"},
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
	{"look next", .does = choice_go, .value = CHOICE_BACK,
		.help = "Use the window that has waited longest, so that all have their turn"},
	{"look previous", .does = choice_go, .value = 0, .help = "The one that was used before"},
	{"look pointer", .does = deed_look_at_pointer, .help = "The one below the pointer"},
	{"look nowhere", .does = deed_look_nowhere, .help = "No window, so that none gets what is typed"},
	{"aside show", .does = aside_show, .value = 0, .help = "Call the windows that were put aside, or send them away"},
	{"aside", .turns = deed_aside, .help = "Put the window aside, or take it back"},
	{"tabs", .does = tabs_change, .value = 0,
		.help = "Put the window into the tabs of the one behind it, or take it out"},
	{"tab next", .does = tabs_go, .value = 0, .help = "Go to the next tab"},
	{"tab previous", .does = tabs_go, .value = 1, .help = "To the one before"},
	{"tab take next", .does = tabs_carry, .value = 0, .help = "Move the tab to the right"},
	{"tab take previous", .does = tabs_carry, .value = 1, .help = "To the left"},
	{"workspace previous", .does = space_go, .value = SPACE_PREVIOUS, .help = "Go to the workspace on the left"},
	{"workspace next", .does = space_go, .value = SPACE_NEXT, .help = "To the one on the right"},
	{"workspace take previous", .does = space_take, .value = SPACE_PREVIOUS,
		.help = "Take the window along to the workspace on the left"},
	{"workspace take next", .does = space_take, .value = SPACE_NEXT, .help = "To the one on the right"},
	{"workspace previous used", .does = space_go, .value = SPACE_PREVIOUS_USED,
		.help = "Go to the next one on the left that has windows"},
	{"workspace next used", .does = space_go, .value = SPACE_NEXT_USED, .help = "On the right"},
	{"workspace last", .does = space_go, .value = SPACE_LAST, .help = "Go back to the workspace that was shown before"},
	{"workspace take last", .does = space_take, .value = SPACE_LAST, .help = "Take the window along there"},
	{"workspace send previous", .does = space_send, .value = SPACE_PREVIOUS,
		.help = "Send the window to the workspace on the left, and stay here"},
	{"workspace send next", .does = space_send, .value = SPACE_NEXT, .help = "To the one on the right"},
	{"workspace send last", .does = space_send, .value = SPACE_LAST, .help = "To the one that was shown before"},
	{"workspace add", .does = space_add, .value = 0, .help = "Make another workspace"},
	{"workspace remove", .does = space_remove, .value = 0,
		.help = "Remove the workspace. Its windows go to the one before it"},
	{"screen next", .does = across_go, .value = 0, .help = "Go to the next screen"},
	{"screen take next", .does = across_take, .value = 0, .help = "Take the window to the next screen"},
	{"screen swap", .does = across_swap, .value = 0, .help = "Swap the windows of two screens"},
	{"screen take previous", .does = across_take, .value = 1, .help = "Take the window to the screen before"},
	{"screen go", .says = across_go_to,
		.help = "Go to the screen \"left\", \"right\", \"up\" or \"down\" from here, or \"screen go HDMI-A-1\""},
	{"screen take", .says = across_take_to, .help = "Take the window there, such as \"screen take right\""},
	{"screen add", .says = do_add_screen, .can_say = can_add_screen,
		.help = "Add a screen that only programs see, to send its picture away, such as \"screen add 1280x720\""},
	{"screen remove", .does = extra_remove, .help = "Remove the one that was added last"},
	{"stage", .does = stage_change, .value = 0, .help = "Make the screen a stage for others to look at, or no longer"},
	{"stage hold", .does = stage_hold, .value = 0, .help = "Hold the picture of the stage still, or no longer"},
	{"maximize", .turns = deed_maximize, .help = "Let the window fill the screen, or not"},
	{"maximize across", .turns = deed_maximize_across, .help = "Only from the left to the right, or not"},
	{"maximize down", .turns = deed_maximize_down, .help = "Only from the top to the bottom, or not"},
	{"fullscreen", .turns = deed_fullscreen, .help = "Without the bars and its title, or not"},
	{"hide", .turns = deed_hide, .help = "Put the window away"},
	{"title", .turns = deed_title, .help = "Let the window have a title, or none"},
	{"fixed", .turns = deed_fixed, .help = "Let neither the pointer nor a bar move the window, or no longer"},
	{"wishes", .turns = deed_wishes,
		.help = "Let the program itself bring the window to the front or move it, or not"},
	{"listed", .turns = deed_listed, .help = "Let bars show the window, or not"},
	{"choosable", .turns = deed_choosable, .help = "Let Alt+Tab come to the window, or not"},
	{"all-keys", .turns = deed_all_keys,
		.help = "Give all keys and buttons to the window, such as one with another computer in it, except for the key of "
			"this"},
	{"pointer hide", .does = deed_hide_pointer, .help = "Hide the pointer until it moves"},
	{"pointer scroll", .turns = deed_wheel, .help = "Let the mouse scroll in place of moving the pointer, or not"},
	{"pointer", .says = bounds_point, .can_say = bounds_can_point,
		.help = "Put the pointer into the middle with \"pointer window\" or \"pointer screen\", or somewhere else in "
			"it, such as \"pointer window 100% 0%\" or \"pointer screen 10 -10\""},
	{"zoom in", .does = zoom_step, .value = 0, .help = "Show what is near the pointer larger"},
	{"zoom out", .does = zoom_step, .value = 1, .help = "Less large, and in the end as usual"},
	{"zoom", .turns = deed_zoom, .help = "As large as the last time, or as usual"},
	{"if", .within = WITHIN_IF,
		.help = "Do something when the window is so: \"if maximized then back else fill left\""},
	{"each", .within = WITHIN_EACH,
		.help = "Do something with all windows that are so: \"each program foot and not used do hide\". Behind \"else\" "
			"is what to do when there are none"},
	{"use", .within = WITHIN_USE,
		.help = "Go to a window of this program. \"use firefox else run firefox\" starts it when there is none"},
	{"center", .does = bounds_center, .help = "Put the window into the middle of the screen"},
	{"size", .says = bounds_size, .can_say = bounds_can_size,
		.help = "Give the window a size, such as \"size 800x600\" or \"size 50%x100%\""},
	{"place", .says = bounds_place, .can_say = bounds_can_place,
		.help = "Put the window there, such as \"place 0 0\" or \"place 100% 50%\", below the pointer with "
			"\"place pointer\", where it covers the least with \"place free\", or \"place usual\" as a new one"},
	{"workspace #", .does = space_go, .help = "Go to the workspace with this number"},
	{"workspace take #", .does = space_take, .help = "Take the window along to the workspace with this number"},
	{"workspace send #", .does = space_send, .help = "Send the window to this workspace, and stay here"},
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
	{0},
};
