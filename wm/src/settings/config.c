#define _XOPEN_SOURCE 700 // for realpath
#include "settings/config.h"

#include <errno.h>
#include <fcntl.h>
#include <libgen.h>
#include <limits.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/inotify.h>
#include <sys/stat.h>
#include <unistd.h>
#include <wlr/util/log.h>

#include "base/near.h"
#include "base/run.h"
#include "base/server.h"
#include "base/words.h"
#include "screen/wanted.h"
#include "settings/rule.h"
#include "settings/settings.h"
#include "settings/shortcut.h"
#include "settings/trigger.h"

enum {
	PROGRAMS = 64, // that are started at the beginning
	SOON = 50, // milliseconds: some editors write a file in several steps
};

static struct {
	struct server *server;
	char *path; // or NULL
	char *programs[PROGRAMS];
	int count;

	int watch; // inotify, or -1
	char *names[2]; // of the file, and of what it is a link to, or NULL
	struct wl_event_source *changed;
	struct wl_event_source *soon;
	struct wl_listener reload;
} parts = {.watch = -1};

// Reading

static void forget_programs(void) {
	while (parts.count > 0) {
		free(parts.programs[--parts.count]);
	}
}

static void start(const char *line, char wrong[]) {
	if (parts.count == PROGRAMS) {
		snprintf(wrong, WORDS_MESSAGE, "These are more than %d programs", PROGRAMS);
	} else {
		parts.programs[parts.count++] = strdup(line);
	}
}

static void set_variable(const char *name, const char *value, char wrong[]) {
	if (name[0] == '\0' || strchr(name, ' ') != NULL || setenv(name, value, 1) != 0) {
		snprintf(wrong, WORDS_MESSAGE, "\"%.60s\" cannot be the name of a variable", name);
	}
}

static void complain(const char *what, char wrong[]) {
	static const char *const words[] = {"key", "window", "screen", "start", "environment", "mouse", "swipe", "pinch", "corner",
		"touch"};
	const char *room = strchr(what, ' ');
	char first[32];
	snprintf(first, sizeof(first), "%.*s", room != NULL ? (int)(room - what) : 31, what);
	struct near near = near_to(what), word = near_to(first);
	settings_suggest(&near);
	for (size_t at = 0; at < sizeof(words) / sizeof(words[0]); at++) {
		near_try(&word, words[at]);
	}
	const char *best = near.best != NULL ? near.best : word.best;
	if (best != NULL) {
		snprintf(wrong, WORDS_MESSAGE, "There is no setting \"%.60s\". Perhaps it is \"%s\"", what, best);
	} else {
		snprintf(wrong, WORDS_MESSAGE, "There is no setting \"%.60s\"", what);
	}
}

static void read_line(char *line, char wrong[]) {
	words_cut_remark(line);
	line = words_trim(line);
	if (line[0] == '\0') {
		return;
	}
	char *equal = strchr(line, '=');
	if (equal == NULL) {
		snprintf(wrong, WORDS_MESSAGE, "This needs a = between the name and what it is");
		return;
	}
	*equal = '\0';
	const char *what = words_tidy(line), *value = words_trim(equal + 1), *rest;
	if (words_begin(what, "key", &rest)) {
		shortcut_set(rest, value, wrong);
	} else if (words_begin(what, "window", &rest)) {
		rule_add(rest, value, wrong);
	} else if (words_begin(what, "screen", &rest)) {
		wanted_add(rest, value, wrong);
	} else if (words_begin(what, "environment", &rest)) {
		set_variable(rest, value, wrong);
	} else if (strcasecmp(what, "start") == 0) {
		start(value, wrong);
	} else if (!settings_set(what, value, wrong) && !trigger_set(what, value, wrong)) {
		complain(what, wrong);
	}
}

bool config_read(const char *path, config_say say) {
	settings_reset();
	shortcuts_reset();
	triggers_reset();
	rules_reset();
	wanted_reset();
	forget_programs();
	FILE *file = path != NULL ? fopen(path, "re") : NULL;
	if (file == NULL) {
		if (path != NULL) {
			say(0, strerror(errno));
		}
		return path == NULL;
	}
	char *line = NULL;
	size_t size = 0;
	for (int number = 1; getline(&line, &size, file) >= 0; number++) {
		static const char mark[] = "\xef\xbb\xbf"; // Some editors of Windows begin a file with this.
		char wrong[WORDS_MESSAGE] = "";
		read_line(number == 1 && strncmp(line, mark, 3) == 0 ? line + 3 : line, wrong);
		if (wrong[0] != '\0') {
			say(number, wrong);
		}
	}
	const bool good = ferror(file) == 0;
	if (!good) {
		say(0, "It cannot be read to its end");
	}
	free(line);
	fclose(file);
	if (!settings()->usual_keys) {
		shortcuts_drop_usual();
		triggers_drop_usual();
	}
	return good;
}

// While the window manager runs

static void say(int line, const char *message) {
	if (line > 0) {
		wlr_log(WLR_ERROR, "%s:%d: %s", parts.path, line, message);
	} else {
		wlr_log(WLR_ERROR, "%s: %s", parts.path, message);
	}
}

static int on_soon(void *data) {
	// Without the file everything stays as it is: it may be written anew just now.
	if (access(parts.path, R_OK) == 0) {
		config_read(parts.path, say);
		wlr_log(WLR_INFO, "%s has been read again", parts.path);
		wl_signal_emit_mutable(&parts.server->events.settings_change, NULL);
		// Every window looks for its place again.
		wl_signal_emit_mutable(&parts.server->events.screen_free, NULL);
	}
	return 0;
}

static void on_reload(struct wl_listener *listener, void *data) {
	if (parts.path != NULL) {
		wl_event_source_timer_update(parts.soon, 1);
	}
}

static bool is_named(const struct inotify_event *event, const char *name) {
	return name != NULL && strcmp(event->name, name) == 0;
}

static int on_changed(int file, uint32_t mask, void *data) {
	char events[4096] __attribute__((aligned(__alignof__(struct inotify_event))));
	ssize_t got;
	while ((got = read(file, events, sizeof(events))) > 0) {
		const struct inotify_event *event;
		for (const char *at = events; at < events + got; at += sizeof(*event) + event->len) {
			event = (const struct inotify_event *)at;
			if (event->len > 0 && (is_named(event, parts.names[0]) || is_named(event, parts.names[1]))) {
				wl_event_source_timer_update(parts.soon, SOON);
			}
		}
	}
	return 0;
}

// The folder, as many editors put a new file in the place of the old one. The file itself may be a link to another
// folder, where somebody keeps all such files. Returns the name of the file alone.
static char *watch_folder(const char *path) {
	char copy[PATH_MAX];
	if (path == NULL) {
		return NULL;
	}
	snprintf(copy, sizeof(copy), "%s", path);
	inotify_add_watch(parts.watch, dirname(copy), IN_CLOSE_WRITE | IN_MOVED_TO);
	const char *slash = strrchr(path, '/');
	return strdup(slash != NULL ? slash + 1 : path);
}

static void watch(void) {
	parts.watch = inotify_init1(IN_CLOEXEC | IN_NONBLOCK);
	if (parts.watch < 0) {
		wlr_log_errno(WLR_ERROR, "New settings are only used after \"reload\"");
		return;
	}
	char real[PATH_MAX];
	parts.names[0] = watch_folder(parts.path);
	if (realpath(parts.path, real) != NULL) {
		parts.names[1] = watch_folder(real);
	}
	parts.changed = wl_event_loop_add_fd(parts.server->loop, parts.watch, WL_EVENT_READABLE, on_changed, NULL);
}

bool config_usual_path(char path[], size_t size) {
	const char *config = getenv("XDG_CONFIG_HOME"), *home = getenv("HOME");
	const int length = config != NULL && config[0] == '/' ? snprintf(path, size, "%s/luminus/luminus.conf", config) :
		home != NULL ? snprintf(path, size, "%s/.config/luminus/luminus.conf", home) : 0;
	return length > 0 && (size_t)length < size;
}

// Somebody who has none gets one to look at.
static void write_example(const char *path) {
	char folder[PATH_MAX];
	snprintf(folder, sizeof(folder), "%s", path);
	for (char *slash = strchr(folder + 1, '/'); slash != NULL; slash = strchr(slash + 1, '/')) {
		*slash = '\0';
		mkdir(folder, 0755);
		*slash = '/';
	}
	const int number = open(path, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0644);
	FILE *file = number >= 0 ? fdopen(number, "w") : NULL;
	if (file != NULL) {
		config_print_example(file);
		fclose(file);
	}
}

bool config_start(struct server *server, const char *path) {
	char usual[PATH_MAX];
	parts.server = server;
	parts.reload.notify = on_reload;
	wl_signal_add(&server->events.reload, &parts.reload);
	parts.soon = wl_event_loop_add_timer(server->loop, on_soon, NULL);
	if (path != NULL && path[0] == '\0' && config_usual_path(usual, sizeof(usual))) {
		write_example(usual);
		path = usual;
	}
	parts.path = path != NULL && path[0] != '\0' ? strdup(path) : NULL;
	config_read(parts.path, say);
	if (parts.path != NULL) {
		watch();
	}
	return parts.soon != NULL;
}

void config_finish(struct server *server) {
	forget_programs();
	wl_list_remove(&parts.reload.link);
	wl_event_source_remove(parts.soon);
	if (parts.changed != NULL) {
		wl_event_source_remove(parts.changed);
	}
	if (parts.watch >= 0) {
		close(parts.watch);
	}
	free(parts.names[0]);
	free(parts.names[1]);
	free(parts.path);
	parts.path = NULL;
}

void config_begin(void) {
	for (int at = 0; at < parts.count; at++) {
		run(parts.programs[at]);
	}
}

void config_print_example(FILE *file) {
	fputs("# The settings of Luminus. Take the # away from the beginning of a line and change what is behind the =.\n"
		"# It counts as soon as this file is saved. \"luminus check\" says what is wrong with it.\n"
		"# \"luminus actions\" has everything that a key can do.\n"
		"\n"
		"# A key and what it does. Several things have commas between them, and \"none\" takes a key away.\n"
		"#key super+b = run firefox\n"
		"#key super+m = maximize\n"
		"\n"
		"# A mouse, a touchpad, a touchscreen and the corners do the same things: a button with keys beside it, three or\n"
		"# four fingers on a touchpad, the pointer that rests in a corner, and a finger that comes from an edge.\n"
		"#mouse super+middle = close\n"
		"#mouse super+scroll-up = volume up\n"
		"#swipe 3 up = windows next\n"
		"#pinch 4 in = show-desktop\n"
		"#corner top-left = show-desktop\n"
		"#touch left = workspace previous\n"
		"\n"
		"# What happens to the windows of a program as they come. A * stands for any letters. \"workspace 2\" sends the\n"
		"# window there, \"screen HDMI-A-1\" to that screen, and with \"behind\" it does not get the keyboard.\n"
		"#window firefox = workspace 2, maximize\n"
		"#window foot title *notes* = size 40%x50%, place 100% 0%, on-top\n"
		"\n"
		"# How a screen is: off, size, rate, scale, turn (left, right, over or none), place and adaptive.\n"
		"# \"luminus get screens\" has their names, and what stands here for all of them is *.\n"
		"#screen eDP-1 = scale 1.5, place 0 0\n"
		"#screen HDMI-A-1 = size 2560x1440, rate 144, turn left, place 1280 0\n"
		"\n"
		"# Programs that begin together with Luminus, one in each line\n"
		"#start = waybar\n"
		"\n"
		"# Variables for all programs\n"
		"#environment MOZ_ENABLE_WAYLAND = 1\n"
		"\n", file);
	settings_print(file);
	fputs("# These keys are there from the beginning. Behind \"repeat\" they go on as long as they are held.\n", file);
	shortcuts_print(file);
	fputs("\n# And so are these. \"none\" gives them back to the programs.\n", file);
	triggers_print(file);
}
