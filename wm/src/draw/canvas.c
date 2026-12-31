#include "draw/canvas.h"

#include <drm_fourcc.h>
#include <math.h>
#include <stdlib.h>
#include <wlr/interfaces/wlr_buffer.h>

struct canvas {
	struct wlr_buffer buffer;
	double scale;
	uint32_t pixels[]; // with the strength already in each color
};

static void destroy(struct wlr_buffer *buffer) {
	struct canvas *canvas = wl_container_of(buffer, canvas, buffer);
	wlr_buffer_finish(buffer);
	free(canvas);
}

static bool begin_access(struct wlr_buffer *buffer, uint32_t flags, void **data, uint32_t *format, size_t *stride) {
	struct canvas *canvas = wl_container_of(buffer, canvas, buffer);
	*data = canvas->pixels;
	*format = DRM_FORMAT_ARGB8888;
	*stride = (size_t)buffer->width * sizeof(canvas->pixels[0]);
	return (flags & WLR_BUFFER_DATA_PTR_ACCESS_WRITE) == 0;
}

static void end_access(struct wlr_buffer *buffer) {
}

static const struct wlr_buffer_impl impl = {
	.destroy = destroy,
	.begin_data_ptr_access = begin_access,
	.end_data_ptr_access = end_access,
};

struct canvas *canvas_create(int width, int height, double scale) {
	const int across = (int)ceil(width * scale), down = (int)ceil(height * scale);
	if (across <= 0 || down <= 0 || across > 1 << 15 || down > 1 << 12) {
		return NULL;
	}
	struct canvas *canvas = calloc(1, sizeof(*canvas) + (size_t)across * (size_t)down * sizeof(canvas->pixels[0]));
	if (canvas != NULL) {
		canvas->scale = scale;
		wlr_buffer_init(&canvas->buffer, &impl, across, down);
	}
	return canvas;
}

struct wlr_buffer *canvas_finish(struct canvas *canvas) {
	return &canvas->buffer;
}

// Lays the color over the pixel. The strength of it is from 0 to 1.
static void put(uint32_t *pixel, uint32_t color, double strength) {
	uint32_t mixed = 0;
	for (int shift = 0; shift < 32; shift += 8) {
		const double over = shift == 24 ? 255 : color >> shift & 0xff, under = *pixel >> shift & 0xff;
		mixed |= (uint32_t)lround(over * strength + under * (1 - strength)) << shift;
	}
	*pixel = mixed;
}

// How far a point is outside of the shape, in points. Inside it is less than 0.
typedef double (*far_from)(const double shape[6], double x, double y);

static void fill(struct canvas *canvas, far_from far, const double shape[6], const double box[4], struct paint paint) {
	const int left = (int)fmax(0, floor(box[0] * canvas->scale - 1));
	const int right = (int)fmin(canvas->buffer.width, ceil(box[2] * canvas->scale + 1));
	const int top = (int)fmax(0, floor(box[1] * canvas->scale - 1));
	const int bottom = (int)fmin(canvas->buffer.height, ceil(box[3] * canvas->scale + 1));
	for (int y = top; y < bottom; y++) {
		for (int x = left; x < right; x++) {
			const double away = far(shape, (x + 0.5) / canvas->scale, (y + 0.5) / canvas->scale) * canvas->scale;
			const double covered = fmin(1, fmax(0, 0.5 - away));
			if (covered > 0) {
				put(&canvas->pixels[y * canvas->buffer.width + x], paint.color, covered * paint.strength);
			}
		}
	}
}

// The middle, half of the width and of the height, how round it is, and half of its line or 0.
static double far_from_round(const double shape[6], double x, double y) {
	const double across = fabs(x - shape[0]) - shape[2] + shape[4], down = fabs(y - shape[1]) - shape[3] + shape[4];
	const double away = hypot(fmax(across, 0), fmax(down, 0)) + fmin(fmax(across, down), 0) - shape[4];
	return shape[5] > 0 ? fabs(away) - shape[5] : away;
}

void canvas_round(struct canvas *canvas, double x, double y, double width, double height, double round, double line,
		struct paint paint) {
	const double out = line / 2, shape[6] = {x + width / 2, y + height / 2, width / 2, height / 2, round, out};
	const double box[4] = {x - out, y - out, x + width + out, y + height + out};
	fill(canvas, far_from_round, shape, box, paint);
}

// Both ends, and half of its line.
static double far_from_line(const double shape[6], double x, double y) {
	const double across = shape[2] - shape[0], down = shape[3] - shape[1];
	const double whole = across * across + down * down;
	const double part = whole > 0 ? ((x - shape[0]) * across + (y - shape[1]) * down) / whole : 0;
	const double at = fmin(1, fmax(0, part));
	return hypot(x - shape[0] - at * across, y - shape[1] - at * down) - shape[4];
}

void canvas_line(struct canvas *canvas, double x, double y, double to_x, double to_y, double line, struct paint paint) {
	const double shape[6] = {x, y, to_x, to_y, line / 2}, out = line / 2;
	const double box[4] = {fmin(x, to_x) - out, fmin(y, to_y) - out, fmax(x, to_x) + out, fmax(y, to_y) + out};
	fill(canvas, far_from_line, shape, box, paint);
}
