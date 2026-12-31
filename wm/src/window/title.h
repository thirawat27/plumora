// The title of a window. plumora-frames draws it, and here its pieces are put where they belong.
#ifndef LUMINUS_TITLE_H
#define LUMINUS_TITLE_H

#include <stdbool.h>
#include <stdint.h>

struct server;
struct title;
struct window;
struct wl_client;
struct wl_global;
struct wlr_scene_tree;

// The numbers are those of luminus_frame_v1.
enum title_button {
	TITLE_NONE,
	TITLE_HIDE,
	TITLE_FILL,
	TITLE_CLOSE,
	TITLE_BUTTONS,
};

void titles_start(struct server *server);
// Whether this program must not see that it could draw titles.
bool titles_hides(const struct wl_client *client, const struct wl_global *global);
// The color of the line around windows.
const float *titles_line(void);

// It lies in this tree, and ends before it. NULL when there is no memory for it.
struct title *title_create(struct window *window, struct wlr_scene_tree *tree);
void title_destroy(struct title *title);
// The window has changed. This is how round the corners of the title are, the upper and the lower ones.
void title_update(struct title *title, int above, int below);

// Counted from the left end of the window.
enum title_button title_button_at(const struct title *title, double x);
// The number of a tab from 1 on, or 0.
int title_tab_at(const struct title *title, double x);
void title_point(struct title *title, enum title_button button, int tab, bool down);

#endif
