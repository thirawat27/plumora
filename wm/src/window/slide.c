#include "window/slide.h"

#include <math.h>
#include <stdint.h>
#include <time.h>

#include "base/server.h"
#include "screen/screen.h"
#include "window/desk.h"
#include "window/window.h"

enum {
	ENOUGH = 120, // points of the fingers that mean another workspace
	WHOLE = 400, // that move by a whole screen
	GLIDE = 180, // milliseconds that the rest of the way takes
	STEP = 8, // between two pictures of it
};
static const double RESISTANCE = 0.1; // at the end of the row

static struct {
	struct screen *screen; // NULL while nothing moves
	struct space *here; // the one that it shows
	struct space *beside; // another one that is seen as well, or NULL
	bool before, next; // where it may go
	bool still; // it does not follow, as there are screens beside it that would show a part of it
	bool goes; // it changes the workspace itself just now
	double across; // of the fingers
	double from; // where it was when the fingers left, as a part of the screen
	int64_t left_at; // milliseconds

	struct wl_event_source *timer;
	struct wl_listener spaces_change;
	struct wl_listener space_gone;
	struct wl_listener screens_change;
	struct wl_listener lock_change;
} slide;

static int64_t now(void) {
	struct timespec time;
	clock_gettime(CLOCK_MONOTONIC, &time);
	return (int64_t)time.tv_sec * 1000 + time.tv_nsec / 1000000;
}

static struct space *space_beside(bool next) {
	const struct wl_list *link = next ? slide.here->link.next : slide.here->link.prev;
	struct space *space = wl_container_of(link, space, link);
	return link != &slide.screen->spaces ? space : NULL;
}

static void put_all(struct server *server) {
	struct window *window;
	wl_list_for_each(window, &server->windows, link) {
		window_slide(window);
	}
}

// The windows of the workspace lie so many screens to the right of their places.
static void place(double part) {
	struct server *server = slide.screen->server;
	const int width = screens_box(server, slide.screen).width;
	struct space *beside = part != 0 ? space_beside(part < 0) : NULL;
	const bool other = beside != slide.beside;
	if (other && slide.beside != NULL) {
		slide.beside->passes = false;
		slide.beside->away = 0;
	}
	slide.beside = beside;
	slide.here->away = (int)lround(part * width);
	if (beside != NULL) {
		beside->passes = true;
		beside->away = slide.here->away + (part < 0 ? width : -width);
	}
	if (other) {
		desk_arrange(server);
	}
	put_all(server);
}

// Everything is where it belongs, at once.
static void stop(void) {
	if (slide.screen == NULL) {
		return;
	}
	struct server *server = slide.screen->server;
	const struct space *beside = slide.beside;
	place(0);
	wl_event_source_timer_update(slide.timer, 0);
	slide.screen = NULL;
	struct window *window;
	wl_list_for_each(window, &server->windows, link) {
		if (beside != NULL && window->space == beside) {
			window_tell(window); // Nobody sees it any more.
		}
	}
}

static int on_step(void *data) {
	// Another timer that was due at the same moment, such as that of the settings, may have ended it just now.
	if (slide.screen == NULL) {
		return 0;
	}
	const double done = (double)(now() - slide.left_at) / GLIDE, left = 1 - done;
	if (done >= 1) {
		stop();
	} else {
		place(slide.from * left * left * left); // It gets slower towards the end.
		wl_event_source_timer_update(slide.timer, STEP);
	}
	return 0;
}

static bool has_screens_beside(const struct screen *screen) {
	const struct wlr_box box = screens_box(screen->server, screen);
	const struct wlr_box around = {box.x - box.width, box.y, 3 * box.width, box.height};
	const struct screen *other;
	wl_list_for_each(other, &screen->server->screens, link) {
		const struct wlr_box its = screens_box(screen->server, other);
		struct wlr_box both;
		if (other != screen && wlr_box_intersection(&both, &around, &its)) {
			return true;
		}
	}
	return false;
}

void slide_begin(struct server *server, bool before, bool next) {
	stop();
	struct screen *screen = screens_used(server);
	if (screen == NULL) {
		return;
	}
	slide.screen = screen;
	slide.here = screen->space;
	slide.before = before;
	slide.next = next;
	slide.still = has_screens_beside(screen);
	slide.across = 0;
}

void slide_follow(double across) {
	if (slide.screen == NULL) {
		return;
	}
	const bool may = across < 0 ? slide.next : slide.before;
	slide.across = may ? across : 0;
	double part = fmax(-1, fmin(1, slide.across / WHOLE));
	if (space_beside(across < 0) == NULL) {
		part *= RESISTANCE;
	}
	if (!slide.still) {
		place(part);
	}
	slide.from = slide.still ? 0 : part;
}

void slide_let_go(bool cancelled) {
	if (slide.screen == NULL) {
		return;
	}
	const bool next = slide.across < 0;
	struct space *space = !cancelled && fabs(slide.across) >= ENOUGH ? space_beside(next) : NULL;
	if (space != NULL) {
		// It is used from now on, and what is left of the way is only to look at. The one before lies on its other side.
		struct space *last = slide.here;
		last->passes = !slide.still;
		slide.goes = true;
		desk_show(space);
		slide.goes = false;
		space->passes = false;
		slide.here = space;
		slide.beside = slide.still ? NULL : last;
		slide.from += slide.still ? 0 : next ? 1 : -1;
	}
	if (slide.from == 0) {
		stop();
		return;
	}
	slide.left_at = now();
	on_step(NULL);
}

// Somebody else has changed something about it, such as with a key.
static void on_change(struct wl_listener *listener, void *data) {
	if (!slide.goes) {
		stop();
	}
}

static void listen(struct wl_signal *signal, struct wl_listener *listener) {
	listener->notify = on_change;
	wl_signal_add(signal, listener);
}

void slides_start(struct server *server) {
	slide.timer = wl_event_loop_add_timer(server->loop, on_step, NULL);
	listen(&server->events.spaces_change, &slide.spaces_change);
	listen(&server->events.space_gone, &slide.space_gone);
	listen(&server->events.screens_change, &slide.screens_change);
	listen(&server->events.lock_change, &slide.lock_change);
}

void slides_finish(struct server *server) {
	stop();
	wl_event_source_remove(slide.timer);
	wl_list_remove(&slide.spaces_change.link);
	wl_list_remove(&slide.space_gone.link);
	wl_list_remove(&slide.screens_change.link);
	wl_list_remove(&slide.lock_change.link);
}
