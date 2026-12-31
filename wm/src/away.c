#include "away.h"

#include <stdlib.h>
#include <string.h>

#include "screen.h"

enum {
	MOST = 16, // screens, as many as anybody meets
};

struct away {
	struct wl_list link; // all, the last one first
	char name[SCREEN_NAME];
	struct setup setup;
	struct wl_list spaces;
	unsigned shown; // the number of the workspace
};

static struct wl_list all;

static void forget(struct away *away) {
	struct space *space, *next;
	wl_list_for_each_safe(space, next, &away->spaces, link) {
		wl_list_remove(&space->link);
		free(space->name);
		free(space);
	}
	wl_list_remove(&away->link);
	free(away);
}

void away_keep(struct screen *screen) {
	struct away *away = calloc(1, sizeof(*away));
	if (away == NULL) {
		return;
	}
	if (all.next == NULL) {
		wl_list_init(&all);
	}
	memcpy(away->name, screen->name, sizeof(away->name));
	away->setup = screen->setup;
	away->shown = screens_number(screen->space);
	wl_list_init(&away->spaces);
	wl_list_insert_list(&away->spaces, &screen->spaces);
	wl_list_init(&screen->spaces);
	wl_list_insert(&all, &away->link);
	if (wl_list_length(&all) > MOST) {
		struct away *oldest = wl_container_of(all.prev, oldest, link);
		forget(oldest);
	}
}

bool away_return(struct screen *screen) {
	struct away *away;
	if (all.next == NULL) {
		return false;
	}
	wl_list_for_each(away, &all, link) {
		if (strcmp(away->name, screen->name) != 0) {
			continue;
		}
		screen->setup = away->setup;
		wl_list_insert_list(&screen->spaces, &away->spaces);
		wl_list_init(&away->spaces);
		struct space *space;
		wl_list_for_each(space, &screen->spaces, link) {
			space->screen = screen;
		}
		screen->space = screens_space(screen, away->shown);
		forget(away);
		return true;
	}
	return false;
}

void away_finish(void) {
	struct away *away, *next;
	if (all.next != NULL) {
		wl_list_for_each_safe(away, next, &all, link) {
			forget(away);
		}
	}
}
