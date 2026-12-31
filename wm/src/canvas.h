// Draws round shapes into a picture, for what the window manager shows when no other program does.
#ifndef LUMINUS_CANVAS_H
#define LUMINUS_CANVAS_H

#include <stdint.h>

struct canvas;
struct wlr_buffer;

struct paint {
	uint32_t color; // 0xrrggbb
	double strength; // from 0 to 1
};

// So many points wide and high, with this many pixels for each. NULL when there is no memory for it.
struct canvas *canvas_create(int width, int height, double scale);
// The picture that has become of it. Whoever gets it drops it.
struct wlr_buffer *canvas_finish(struct canvas *canvas);

// All lengths are in points. With a line only the edge is drawn, this thick, and with 0 the whole shape is filled.
void canvas_round(struct canvas *canvas, double x, double y, double width, double height, double round, double line,
	struct paint paint);
void canvas_line(struct canvas *canvas, double x, double y, double to_x, double to_y, double line, struct paint paint);

#endif
