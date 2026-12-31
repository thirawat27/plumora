#define _GNU_SOURCE
#include "programs/talk.h"

#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <unistd.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "base/text.h"
#include "base/words.h"
#include "programs/state.h"
#include "programs/watch.h"
#include "settings/action.h"

enum {
	LONGEST = 4096, // that somebody may ask
	BEHIND = 1 << 20, // bytes that somebody has not read yet: after that nobody waits for them
	GUESTS = 64, // at once
};

struct guest {
	struct wl_list link;
	int file;
	struct wl_event_source *source;
	char asked[LONGEST];
	size_t length;
	struct text answer; // what was not written yet
	bool watches;
	bool ends; // once it has its answer
};

static struct {
	struct server *server;
	int file;
	struct wl_event_source *source; // or NULL while there is no socket
	char path[sizeof(((struct sockaddr_un *)NULL)->sun_path)];
	struct wl_list guests;
} parts;

bool talk_path(char path[], size_t size) {
	const char *given = getenv("LUMINUS_SOCKET");
	const char *folder = getenv("XDG_RUNTIME_DIR"), *display = getenv("WAYLAND_DISPLAY");
	int length = 0;
	if (given != NULL && given[0] != '\0') {
		length = snprintf(path, size, "%s", given);
	} else if (folder != NULL && display != NULL && strchr(display, '/') == NULL) {
		length = snprintf(path, size, "%s/luminus-%s.sock", folder, display);
	}
	return length > 0 && (size_t)length < size;
}

static void leave(struct guest *guest) {
	wl_event_source_remove(guest->source);
	close(guest->file);
	text_finish(&guest->answer);
	wl_list_remove(&guest->link);
	free(guest);
}

// False when it is gone.
static bool answer(struct guest *guest) {
	struct text *text = &guest->answer;
	while (text->length > 0) {
		const ssize_t sent = send(guest->file, text->bytes, text->length, MSG_NOSIGNAL | MSG_DONTWAIT);
		if (sent < 0 && errno == EINTR) {
			continue;
		}
		if (sent < 0 && errno == EAGAIN && text->length <= BEHIND) {
			wl_event_source_fd_update(guest->source, WL_EVENT_READABLE | WL_EVENT_WRITABLE);
			return true;
		}
		if (sent < 0) {
			leave(guest);
			return false;
		}
		text->length -= (size_t)sent;
		memmove(text->bytes, text->bytes + sent, text->length);
	}
	if (guest->ends) {
		leave(guest);
		return false;
	}
	wl_event_source_fd_update(guest->source, WL_EVENT_READABLE);
	return true;
}

static void hear(const char *line) {
	struct guest *guest, *next;
	bool any = false;
	wl_list_for_each_safe(guest, next, &parts.guests, link) {
		if (guest->watches) {
			text_add(&guest->answer, "%s\n", line);
			any = answer(guest) || any;
		}
	}
	if (!any) {
		watch_end();
	}
}

static void do_it(struct guest *guest, const char *what) {
	char wrong[WORDS_MESSAGE];
	struct orders *orders = orders_read(what, wrong);
	if (orders == NULL) {
		text_add(&guest->answer, "wrong %s\n", wrong);
		return;
	}
	// Whatever happens now, this one hears of it first.
	text_add(&guest->answer, "done\n");
	orders_do(parts.server, orders);
	orders_free(orders);
}

static void ask(struct guest *guest, const char *line) {
	const char *what;
	guest->ends = true;
	if (words_begin(line, "do", &what)) {
		do_it(guest, what);
	} else if (words_begin(line, "get", &what) && strcmp(what, "windows") == 0) {
		state_add_windows(&guest->answer, parts.server);
		text_add(&guest->answer, "\n");
	} else if (words_begin(line, "get", &what) && strcmp(what, "screens") == 0) {
		state_add_screens(&guest->answer, parts.server);
		text_add(&guest->answer, "\n");
	} else if (strcmp(line, "watch") == 0) {
		guest->ends = false;
		guest->watches = true;
		watch_tell(&guest->answer);
		watch_begin(hear);
	} else {
		text_add(&guest->answer, "wrong Nobody can ask for \"%.60s\"\n", line);
	}
}

static int on_guest(int file, uint32_t mask, void *data) {
	struct guest *guest = data;
	if ((mask & WL_EVENT_WRITABLE) != 0 && !answer(guest)) {
		return 0;
	}
	if ((mask & (WL_EVENT_READABLE | WL_EVENT_HANGUP | WL_EVENT_ERROR)) == 0) {
		return 0;
	}
	char *place = guest->asked + guest->length;
	const ssize_t got = recv(file, place, sizeof(guest->asked) - guest->length, MSG_DONTWAIT);
	if (got < 0 && (errno == EAGAIN || errno == EINTR)) {
		return 0;
	}
	if (got <= 0) {
		leave(guest);
		return 0;
	}
	if (guest->watches || guest->ends) {
		return 0; // It has asked, and whatever comes now means nothing.
	}
	guest->length += (size_t)got;
	char *end = memchr(guest->asked, '\n', guest->length);
	if (end != NULL) {
		*end = '\0';
		ask(guest, guest->asked);
		answer(guest);
	} else if (guest->length == sizeof(guest->asked)) {
		leave(guest);
	}
	return 0;
}

static bool is_same_person(int file) {
	struct ucred who;
	socklen_t size = sizeof(who);
	return getsockopt(file, SOL_SOCKET, SO_PEERCRED, &who, &size) == 0 && who.uid == getuid();
}

static int on_socket(int file, uint32_t mask, void *data) {
	const int next = accept4(file, NULL, NULL, SOCK_CLOEXEC | SOCK_NONBLOCK);
	if (next < 0) {
		return 0;
	}
	struct guest *guest = NULL;
	if (is_same_person(next) && wl_list_length(&parts.guests) < GUESTS) {
		guest = calloc(1, sizeof(*guest));
	}
	if (guest == NULL) {
		close(next);
		return 0;
	}
	guest->file = next;
	guest->source = wl_event_loop_add_fd(parts.server->loop, next, WL_EVENT_READABLE, on_guest, guest);
	wl_list_insert(&parts.guests, &guest->link);
	return 0;
}

static bool open_socket(void) {
	struct sockaddr_un place = {.sun_family = AF_UNIX};
	if (!talk_path(place.sun_path, sizeof(place.sun_path))) {
		return false;
	}
	parts.file = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC | SOCK_NONBLOCK, 0);
	if (parts.file < 0) {
		return false;
	}
	// The display of this name is ours, so what lies there is left from a window manager that has crashed.
	unlink(place.sun_path);
	const mode_t last = umask(0177);
	const bool done = bind(parts.file, (struct sockaddr *)&place, sizeof(place)) == 0 && listen(parts.file, 16) == 0;
	umask(last);
	if (!done) {
		close(parts.file);
		return false;
	}
	memcpy(parts.path, place.sun_path, sizeof(parts.path));
	return true;
}

void talk_start(struct server *server) {
	parts.server = server;
	wl_list_init(&parts.guests);
	unsetenv("LUMINUS_SOCKET"); // That of the window manager in whose window this one runs.
	if (!open_socket()) {
		wlr_log_errno(WLR_ERROR, "Scripts cannot ask for anything");
		return;
	}
	setenv("LUMINUS_SOCKET", parts.path, 1);
	parts.source = wl_event_loop_add_fd(server->loop, parts.file, WL_EVENT_READABLE, on_socket, NULL);
}

void talk_finish(struct server *server) {
	if (parts.source == NULL) {
		return;
	}
	struct guest *guest, *next;
	wl_list_for_each_safe(guest, next, &parts.guests, link) {
		leave(guest);
	}
	watch_end();
	wl_event_source_remove(parts.source);
	parts.source = NULL;
	close(parts.file);
	unlink(parts.path);
}
