#include "title.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <wlr/types/wlr_buffer.h>
#include <wlr/types/wlr_output.h>
#include <wlr/util/log.h>

#include "effects.h"
#include "plumora-shell-v1-protocol.h"
#include "scene.h"
#include "screen.h"
#include "server.h"
#include "trust.h"
#include "window.h"

enum piece {
	PIECE_LEFT,
	PIECE_NAME,
	PIECE_RIGHT,
	PIECES,
};

struct place {
	int x, width;
};

struct title {
	struct wl_list link; // parts.titles
	struct window *window;
	struct wl_resource *resource; // NULL while nobody draws it
	struct wlr_scene_tree *tree;
	struct wlr_scene_rect *ground;
	struct wlr_scene_buffer *pieces[PIECES];

	int pixels[2]; // the size of the picture
	double scale; // how many of them a point has
	int widths[PIECES];
	struct place buttons[TITLE_BUTTONS], next_buttons[TITLE_BUTTONS];

	// What the program knows.
	char *told_title, *told_program;
	uint32_t told_state, told_scale;
	int told_width;
	enum title_button told_button;
	bool told_down;
};

static struct {
	struct server *server;
	struct wl_global *global;
	struct wl_resource *drawer; // of the program that draws them, or NULL
	struct wl_list titles;
	float ground[4], line[4];
} parts;

const float *titles_line(void) {
	return parts.line;
}

bool titles_hides(const struct wl_client *client, const struct wl_global *global) {
	return global == parts.global && !parts.server->trusts_all && !trust_has(client);
}

// Putting it together

static int total(const struct title *title) {
	return title->widths[PIECE_LEFT] + title->widths[PIECE_NAME] + title->widths[PIECE_RIGHT];
}

static void show_piece(struct title *title, enum piece piece, int x, int width) {
	struct wlr_scene_buffer *buffer = title->pieces[piece];
	wlr_scene_node_set_enabled(&buffer->node, width > 0 && title->window->box.width >= x + width && x >= 0);
	if (width <= 0) {
		return;
	}
	int begin = 0;
	for (int before = 0; before < (int)piece; before++) {
		begin += title->widths[before];
	}
	// No rounding may lead beyond its end.
	struct wlr_fbox part = {.x = begin * title->scale};
	part.width = fmin(width * title->scale, title->pixels[0] - part.x);
	part.height = fmin(parts.server->title_height * title->scale, title->pixels[1]);
	wlr_scene_buffer_set_source_box(buffer, &part);
	wlr_scene_buffer_set_dest_size(buffer, width, parts.server->title_height);
	wlr_scene_node_set_position(&buffer->node, x, 0);
}

static void put_together(struct title *title) {
	int width = title->window->box.width;
	int left = title->widths[PIECE_LEFT], right = title->widths[PIECE_RIGHT], name = title->widths[PIECE_NAME];
	int room = width - left - right;
	// The buttons at the right are the last ones to go.
	show_piece(title, PIECE_LEFT, 0, room >= 0 ? left : 0);
	show_piece(title, PIECE_NAME, left, name < room ? name : room);
	show_piece(title, PIECE_RIGHT, width - right, right);
}

static void clear_picture(struct title *title) {
	for (int piece = 0; piece < PIECES; piece++) {
		title->widths[piece] = 0;
		wlr_scene_buffer_set_buffer(title->pieces[piece], NULL);
		wlr_scene_node_set_enabled(&title->pieces[piece]->node, false);
	}
	memset(title->buttons, 0, sizeof(title->buttons));
}

enum title_button title_button_at(const struct title *title, double x) {
	int width = title->window->box.width;
	int left = title->widths[PIECE_LEFT], right = title->widths[PIECE_RIGHT];
	if (x >= width - right) {
		x += total(title) - width;
	} else if (x >= left) {
		return TITLE_NONE;
	}
	for (int button = TITLE_NONE + 1; button < TITLE_BUTTONS; button++) {
		const struct place *place = &title->buttons[button];
		if (x >= place->x && x < place->x + place->width) {
			return (enum title_button)button;
		}
	}
	return TITLE_NONE;
}

// Telling the program

// Whether it was something else.
static bool keep(char **told, const char *text) {
	text = text != NULL ? text : "";
	if (*told != NULL && strcmp(*told, text) == 0) {
		return false;
	}
	free(*told);
	*told = strdup(text);
	return *told != NULL;
}

static void tell(struct title *title) {
	const struct window *window = title->window;
	struct wl_resource *resource = title->resource;
	if (resource == NULL) {
		return;
	}
	bool news = false;
	if (keep(&title->told_title, window->kind->title(window))) {
		plumora_frame_v1_send_title(resource, title->told_title);
		news = true;
	}
	if (keep(&title->told_program, window->kind->program(window))) {
		plumora_frame_v1_send_program(resource, title->told_program);
		news = true;
	}
	uint32_t state = (window->active ? PLUMORA_FRAME_V1_STATE_ACTIVE : 0) |
		(window->maximized ? PLUMORA_FRAME_V1_STATE_FILLED : 0);
	if (state != title->told_state) {
		plumora_frame_v1_send_state(resource, title->told_state = state);
		news = true;
	}
	if (window->box.width != title->told_width) {
		plumora_frame_v1_send_width(resource, title->told_width = window->box.width);
		news = true;
	}
	const struct screen *screen =
		screens_at(window->server, window->box.x + window->box.width / 2.0, window->box.y);
	uint32_t scale = screen != NULL ? (uint32_t)lround(screen->output->scale * 120.0) : title->told_scale;
	if (scale != title->told_scale && scale != 0) {
		plumora_frame_v1_send_scale(resource, title->told_scale = scale);
		news = true;
	}
	if (news) {
		plumora_frame_v1_send_done(resource);
	}
}

void title_point(struct title *title, enum title_button button, bool down) {
	if (title->told_button == button && title->told_down == down) {
		return;
	}
	title->told_button = button;
	title->told_down = down;
	if (title->resource != NULL) {
		plumora_frame_v1_send_pointer(title->resource, button, down ? 1 : 0);
		plumora_frame_v1_send_done(title->resource);
	}
}

// What the program says about one title

static void destroy(struct wl_client *client, struct wl_resource *resource) {
	wl_resource_destroy(resource);
}

static void set_button(struct wl_client *client, struct wl_resource *resource, uint32_t button, int32_t x,
		int32_t width) {
	struct title *title = wl_resource_get_user_data(resource);
	if (button <= TITLE_NONE || button >= TITLE_BUTTONS) {
		wl_resource_post_error(resource, PLUMORA_FRAME_V1_ERROR_BAD_BUTTON, "there is no button %u", button);
	} else if (title != NULL) {
		title->next_buttons[button] = (struct place){x, width};
	}
}

static void show(struct wl_client *client, struct wl_resource *resource, struct wl_resource *picture, int32_t left,
		int32_t name, int32_t right) {
	const int most = 1 << 14;
	struct title *title = wl_resource_get_user_data(resource);
	struct wlr_buffer *buffer = wlr_buffer_try_from_resource(picture);
	bool fits = left >= 0 && name >= 0 && right >= 0 && left <= most && name <= most && right <= most;
	if (buffer == NULL || !fits || left + name + right == 0) {
		wl_resource_post_error(resource, PLUMORA_FRAME_V1_ERROR_BAD_PICTURE, "the picture has no size");
	} else if (title != NULL) {
		title->widths[PIECE_LEFT] = left;
		title->widths[PIECE_NAME] = name;
		title->widths[PIECE_RIGHT] = right;
		title->pixels[0] = buffer->width;
		title->pixels[1] = buffer->height;
		title->scale = (double)buffer->width / total(title);
		// A picture for another height would reach beyond its end.
		double highest = (double)buffer->height / parts.server->title_height;
		title->scale = title->scale < highest ? title->scale : highest;
		memcpy(title->buttons, title->next_buttons, sizeof(title->buttons));
		memset(title->next_buttons, 0, sizeof(title->next_buttons));
		for (int piece = 0; piece < PIECES; piece++) {
			wlr_scene_buffer_set_buffer(title->pieces[piece], buffer);
		}
		put_together(title);
	}
	wlr_buffer_unlock(buffer);
}

static const struct plumora_frame_v1_interface title_impl = {
	.destroy = destroy,
	.set_button = set_button,
	.show = show,
};

static void on_title_resource_destroy(struct wl_resource *resource) {
	struct title *title = wl_resource_get_user_data(resource);
	if (title != NULL) {
		title->resource = NULL;
	}
}

static void ask_for(struct title *title) {
	if (parts.drawer == NULL || title->resource != NULL) {
		return;
	}
	struct wl_client *client = wl_resource_get_client(parts.drawer);
	title->resource =
		wl_resource_create(client, &plumora_frame_v1_interface, wl_resource_get_version(parts.drawer), 0);
	if (title->resource == NULL) {
		wl_client_post_no_memory(client);
		return;
	}
	wl_resource_set_implementation(title->resource, &title_impl, title, on_title_resource_destroy);
	plumora_frames_v1_send_frame(parts.drawer, title->resource);
	// This one knows nothing yet.
	free(title->told_title);
	free(title->told_program);
	title->told_title = title->told_program = NULL;
	title->told_state = UINT32_MAX;
	title->told_scale = 0;
	title->told_width = -1;
	if (title->told_button != TITLE_NONE) {
		plumora_frame_v1_send_pointer(title->resource, title->told_button, title->told_down ? 1 : 0);
	}
	tell(title);
}

// What it says about all of them

static void read_color(uint32_t color, float parts_of_it[4]) {
	parts_of_it[0] = (float)(color >> 16 & 0xff) / 255.0f;
	parts_of_it[1] = (float)(color >> 8 & 0xff) / 255.0f;
	parts_of_it[2] = (float)(color & 0xff) / 255.0f;
	parts_of_it[3] = 1.0f;
}

static void set_style(struct wl_client *client, struct wl_resource *resource, int32_t height, uint32_t ground,
		uint32_t line) {
	struct server *server = parts.server;
	if (height < 1 || height > 200) {
		wl_resource_post_error(resource, PLUMORA_FRAMES_V1_ERROR_BAD_STYLE, "no title is %d high", height);
		return;
	}
	read_color(ground, parts.ground);
	read_color(line, parts.line);
	struct title *title;
	wl_list_for_each(title, &parts.titles, link) {
		if (height != server->title_height) {
			clear_picture(title);
		}
		wlr_scene_rect_set_color(title->ground, parts.ground);
	}
	server->title_height = height;
	wl_signal_emit_mutable(&server->events.titles_change, NULL);
}

static const struct plumora_frames_v1_interface drawer_impl = {
	.destroy = destroy,
	.set_style = set_style,
};

static void on_drawer_destroy(struct wl_resource *resource) {
	if (parts.drawer == resource) {
		parts.drawer = NULL;
	}
}

static void on_bind(struct wl_client *client, void *data, uint32_t version, uint32_t id) {
	struct wl_resource *resource = wl_resource_create(client, &plumora_frames_v1_interface, (int)version, id);
	if (resource == NULL) {
		wl_client_post_no_memory(client);
		return;
	}
	wl_resource_set_implementation(resource, &drawer_impl, NULL, on_drawer_destroy);
	if (parts.drawer != NULL) {
		wl_resource_post_error(resource, PLUMORA_FRAMES_V1_ERROR_TAKEN, "another program draws the titles");
		return;
	}
	parts.drawer = resource;
	struct title *title;
	wl_list_for_each(title, &parts.titles, link) {
		ask_for(title);
	}
}

void titles_start(struct server *server) {
	parts.server = server;
	wl_list_init(&parts.titles);
	parts.global = wl_global_create(server->display, &plumora_frames_v1_interface, 1, NULL, on_bind);
}

// The title of one window

struct title *title_create(struct window *window, struct wlr_scene_tree *tree) {
	struct title *title = calloc(1, sizeof(*title));
	if (title == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot keep the title of a window");
		return NULL;
	}
	title->window = window;
	title->tree = wlr_scene_tree_create(tree);
	title->ground = wlr_scene_rect_create(title->tree, 0, 0, parts.ground);
	for (int piece = 0; piece < PIECES; piece++) {
		title->pieces[piece] = wlr_scene_buffer_create(title->tree, NULL);
		wlr_scene_node_set_enabled(&title->pieces[piece]->node, false);
	}
	wl_list_insert(&parts.titles, &title->link);
	ask_for(title);
	return title;
}

void title_destroy(struct title *title) {
	if (title->resource != NULL) {
		plumora_frame_v1_send_gone(title->resource);
		wl_resource_set_user_data(title->resource, NULL);
	}
	wlr_scene_node_destroy(&title->tree->node);
	wl_list_remove(&title->link);
	free(title->told_title);
	free(title->told_program);
	free(title);
}

void title_update(struct title *title, int radius) {
	int width = title->window->box.width, height = parts.server->title_height;
	wlr_scene_node_set_enabled(&title->tree->node, !title->window->fullscreen);
	if (title->window->fullscreen) {
		return;
	}
	wlr_scene_node_set_position(&title->tree->node, 0, -height);
	wlr_scene_rect_set_size(title->ground, width, height);
	effects_round_rect(title->ground, (struct corners){.top_left = radius, .top_right = radius});
	put_together(title);
	tell(title);
}
