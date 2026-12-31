#include "window/title.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wlr/types/wlr_buffer.h>
#include <wlr/types/wlr_output.h>
#include <wlr/util/log.h>

#include "base/server.h"
#include "draw/effects.h"
#include "draw/scene.h"
#include "luminus-shell-v1-protocol.h"
#include "programs/trust.h"
#include "screen/screen.h"
#include "settings/settings.h"
#include "window/plain.h"
#include "window/strip.h"
#include "window/tabs.h"
#include "window/window.h"

struct title {
	struct wl_list link; // parts.titles
	struct window *window;
	struct wl_resource *resource; // NULL while nobody draws it
	struct wlr_scene_tree *tree;
	struct wlr_scene_rect *ground;
	struct strip strip;

	// What the program knows.
	char *told_title, *told_program;
	char *told_tabs; // all of them in one text
	uint32_t told_state, told_scale;
	int told_width;
	enum title_button told_button;
	int told_tab;
	bool told_down;
	struct plain_look look; // of the picture that is our own, with a height of 0 for none
};

static struct {
	struct server *server;
	struct wl_global *global;
	struct wl_resource *drawer; // of the program that draws them, or NULL
	struct wl_list titles;
	float ground[4], line[4];
	struct wl_listener settings_change;
} parts;

const float *titles_line(void) {
	return parts.line;
}

bool titles_hides(const struct wl_client *client, const struct wl_global *global) {
	return global == parts.global && !parts.server->trusts_all && !trust_has(client);
}

enum title_button title_button_at(const struct title *title, double x) {
	return (enum title_button)strip_button_at(&title->strip, title->window->box.width, x);
}

int title_tab_at(const struct title *title, double x) {
	const int tab = strip_tab_at(&title->strip, title->window->box.width, x);
	return tab <= tabs_count(title->window) ? tab : 0;
}

static void show_picture(struct title *title, struct wlr_buffer *buffer, int left, int name, int right) {
	strip_show(&title->strip, buffer, (const int[STRIP_PIECES]){left, name, right}, parts.server->title_height);
	strip_put(&title->strip, title->window->box.width);
}

// Of the screen on which it is, or 0.
static double scale_of(const struct title *title) {
	const struct wlr_box *box = &title->window->box;
	const struct screen *screen = screens_at(title->window->server, box->x + box->width / 2.0, box->y);
	return screen != NULL ? screen->output->scale : 0;
}

// Our own picture

static bool draws_itself(void) {
	return parts.server->draws_titles && settings()->titles && parts.drawer == NULL;
}

static void draw(struct title *title) {
	const struct window *window = title->window, *other;
	const double scale = scale_of(title);
	if (!draws_itself() || scale <= 0) {
		return;
	}
	struct plain_look look = {.width = window->box.width, .height = parts.server->title_height, .scale = scale,
		.signs = settings()->title_signs, .active = window->active, .filled = window->maximized, .calls = window->calls,
		.tabs = tabs_count(window), .own = tabs_number(window), .button = title->told_button, .tab = title->told_tab,
		.down = title->told_down};
	for (int tab = 0; (other = tabs_window(window, tab)) != NULL; tab++) {
		look.calling |= other->calls ? 1u << tab : 0;
	}
	if (plain_same(&look, &title->look)) {
		return;
	}
	title->look = look;
	const struct plain_picture picture = plain_draw(&look);
	if (picture.buffer == NULL) {
		return;
	}
	for (int button = TITLE_HIDE; button <= TITLE_CLOSE; button++) {
		title->strip.next_buttons[button] = picture.buttons[button - 1];
	}
	for (int tab = 0; tab < look.tabs && tab < TABS_MOST; tab++) {
		title->strip.next_tabs[tab] = (struct strip_place){picture.left + tab * picture.tab, picture.tab};
	}
	show_picture(title, picture.buffer, picture.left, picture.name, picture.right);
	wlr_buffer_drop(picture.buffer);
}

// Telling the program

// Nobody can read more of a name, and a message has only so much room. It ends with a whole letter of UTF-8.
static int length_of(const char *text) {
	const int most = 512;
	int length = (int)strnlen(text, most);
	while (length > most - 4 && ((unsigned char)text[length] & 0xc0) == 0x80) {
		length--;
	}
	return length;
}

// Whether it was something else.
static bool keep(char **told, const char *text) {
	text = text != NULL ? text : "";
	const size_t length = (size_t)length_of(text);
	if (*told != NULL && strlen(*told) == length && strncmp(*told, text, length) == 0) {
		return false;
	}
	free(*told);
	*told = strndup(text, length);
	return *told != NULL;
}

// A line for each of two texts.
static void write_tabs(FILE *file, const struct window *window) {
	const struct window *other;
	fprintf(file, "%d", tabs_number(window));
	for (int number = 0; (other = tabs_window(window, number)) != NULL; number++) {
		const char *name = other->kind->title(other), *program = other->kind->program(other);
		name = name != NULL ? name : "";
		program = program != NULL ? program : "";
		fprintf(file, "\n%d%.*s\n%.*s", other->calls, length_of(name), name, length_of(program), program);
	}
}

static bool tell_tabs(struct title *title) {
	const struct window *window = title->window, *other;
	char *now = NULL, *name = NULL, *program = NULL;
	size_t size;
	FILE *file = open_memstream(&now, &size);
	if (file == NULL) {
		return false;
	}
	write_tabs(file, window);
	if (fclose(file) != 0 || now == NULL || (title->told_tabs != NULL && strcmp(title->told_tabs, now) == 0)) {
		free(now);
		return false;
	}
	free(title->told_tabs);
	title->told_tabs = now;
	const int count = tabs_count(window);
	luminus_frame_v1_send_tabs(title->resource, (uint32_t)count, count > 0 ? (uint32_t)tabs_number(window) + 1 : 0);
	for (int number = 0; (other = tabs_window(window, number)) != NULL; number++) {
		keep(&name, other->kind->title(other));
		keep(&program, other->kind->program(other));
		luminus_frame_v1_send_tab(title->resource, name != NULL ? name : "", program != NULL ? program : "",
			other->calls ? 1 : 0);
	}
	free(name);
	free(program);
	return true;
}

static void tell(struct title *title) {
	const struct window *window = title->window;
	struct wl_resource *resource = title->resource;
	if (resource == NULL) {
		return;
	}
	bool news = false;
	if (keep(&title->told_title, window->kind->title(window))) {
		luminus_frame_v1_send_title(resource, title->told_title);
		news = true;
	}
	if (keep(&title->told_program, window->kind->program(window))) {
		luminus_frame_v1_send_program(resource, title->told_program);
		news = true;
	}
	news = tell_tabs(title) || news;
	uint32_t state = (window->active ? LUMINUS_FRAME_V1_STATE_ACTIVE : 0) |
		(window->maximized ? LUMINUS_FRAME_V1_STATE_FILLED : 0) | (window->calls ? LUMINUS_FRAME_V1_STATE_CALLS : 0);
	if (state != title->told_state) {
		luminus_frame_v1_send_state(resource, title->told_state = state);
		news = true;
	}
	if (window->box.width != title->told_width) {
		luminus_frame_v1_send_width(resource, title->told_width = window->box.width);
		news = true;
	}
	const double real = scale_of(title);
	const uint32_t scale = real > 0 ? (uint32_t)lround(real * 120.0) : title->told_scale;
	if (scale != title->told_scale && scale != 0) {
		luminus_frame_v1_send_scale(resource, title->told_scale = scale);
		news = true;
	}
	if (news) {
		luminus_frame_v1_send_done(resource);
	}
}

void title_point(struct title *title, enum title_button button, int tab, bool down) {
	if (title->told_button == button && title->told_tab == tab && title->told_down == down) {
		return;
	}
	title->told_button = button;
	title->told_tab = tab;
	title->told_down = down;
	if (title->resource != NULL) {
		luminus_frame_v1_send_pointer(title->resource, button, down ? 1 : 0, (uint32_t)tab);
		luminus_frame_v1_send_done(title->resource);
	}
	draw(title);
}

// What the program says about one title

static void destroy(struct wl_client *client, struct wl_resource *resource) {
	wl_resource_destroy(resource);
}

static void set_button(struct wl_client *client, struct wl_resource *resource, uint32_t button, int32_t x,
		int32_t width) {
	struct title *title = wl_resource_get_user_data(resource);
	if (button <= TITLE_NONE || button >= TITLE_BUTTONS) {
		wl_resource_post_error(resource, LUMINUS_FRAME_V1_ERROR_BAD_BUTTON, "there is no button %u", button);
	} else if (title != NULL) {
		title->strip.next_buttons[button] = (struct strip_place){x, width};
	}
}

static void set_tab(struct wl_client *client, struct wl_resource *resource, uint32_t tab, int32_t x, int32_t width) {
	struct title *title = wl_resource_get_user_data(resource);
	if (tab == 0) {
		wl_resource_post_error(resource, LUMINUS_FRAME_V1_ERROR_BAD_TAB, "the first tab is number 1");
	} else if (title != NULL && tab <= TABS_MOST) {
		title->strip.next_tabs[tab - 1] = (struct strip_place){x, width};
	}
}

static void show(struct wl_client *client, struct wl_resource *resource, struct wl_resource *picture, int32_t left,
		int32_t name, int32_t right) {
	const int most = 1 << 14;
	struct title *title = wl_resource_get_user_data(resource);
	struct wlr_buffer *buffer = wlr_buffer_try_from_resource(picture);
	bool fits = left >= 0 && name >= 0 && right >= 0 && left <= most && name <= most && right <= most;
	if (buffer == NULL || !fits || left + name + right == 0) {
		wl_resource_post_error(resource, LUMINUS_FRAME_V1_ERROR_BAD_PICTURE, "the picture has no size");
	} else if (title != NULL) {
		show_picture(title, buffer, left, name, right);
	}
	wlr_buffer_unlock(buffer);
}

static const struct luminus_frame_v1_interface title_impl = {
	.destroy = destroy,
	.set_button = set_button,
	.set_tab = set_tab,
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
		wl_resource_create(client, &luminus_frame_v1_interface, wl_resource_get_version(parts.drawer), 0);
	if (title->resource == NULL) {
		wl_client_post_no_memory(client);
		return;
	}
	wl_resource_set_implementation(title->resource, &title_impl, title, on_title_resource_destroy);
	luminus_frames_v1_send_frame(parts.drawer, title->resource);
	// This one knows nothing yet.
	free(title->told_title);
	free(title->told_program);
	free(title->told_tabs);
	title->told_title = title->told_program = title->told_tabs = NULL;
	title->told_state = UINT32_MAX;
	title->told_scale = 0;
	title->told_width = -1;
	if (title->told_button != TITLE_NONE || title->told_tab != 0) {
		luminus_frame_v1_send_pointer(title->resource, title->told_button, title->told_down ? 1 : 0,
			(uint32_t)title->told_tab);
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

static void use_style(int height, uint32_t ground, uint32_t line) {
	struct server *server = parts.server;
	read_color(ground, parts.ground);
	read_color(line, parts.line);
	struct title *title;
	wl_list_for_each(title, &parts.titles, link) {
		if (height != server->title_height) {
			strip_clear(&title->strip);
			title->look.height = 0;
		}
		wlr_scene_rect_set_color(title->ground, parts.ground);
	}
	server->title_height = height;
	wl_signal_emit_mutable(&server->events.titles_change, NULL);
}

static void set_style(struct wl_client *client, struct wl_resource *resource, int32_t height, uint32_t ground,
		uint32_t line) {
	if (height < 1 || height > 200) {
		wl_resource_post_error(resource, LUMINUS_FRAMES_V1_ERROR_BAD_STYLE, "no title is %d high", height);
		return;
	}
	use_style(height, ground, line);
}

static const struct luminus_frames_v1_interface drawer_impl = {
	.destroy = destroy,
	.set_style = set_style,
};

static void use_own_style(void) {
	const struct settings *now = settings();
	if (draws_itself()) {
		use_style(now->title_height, now->title_color, now->line_color);
	} else if (parts.server->draws_titles && parts.drawer == NULL) {
		use_style(0, 0, 0);
	}
}

static void on_settings_change(struct wl_listener *listener, void *data) {
	use_own_style();
}

static void on_drawer_destroy(struct wl_resource *resource) {
	if (parts.drawer == resource) {
		parts.drawer = NULL;
		use_own_style();
	}
}

static void on_bind(struct wl_client *client, void *data, uint32_t version, uint32_t id) {
	struct wl_resource *resource = wl_resource_create(client, &luminus_frames_v1_interface, (int)version, id);
	if (resource == NULL) {
		wl_client_post_no_memory(client);
		return;
	}
	wl_resource_set_implementation(resource, &drawer_impl, NULL, on_drawer_destroy);
	if (parts.drawer != NULL) {
		wl_resource_post_error(resource, LUMINUS_FRAMES_V1_ERROR_TAKEN, "another program draws the titles");
		return;
	}
	parts.drawer = resource;
	struct title *title;
	wl_list_for_each(title, &parts.titles, link) {
		title->look.height = 0;
		ask_for(title);
	}
}

void titles_start(struct server *server) {
	parts.server = server;
	wl_list_init(&parts.titles);
	parts.global = wl_global_create(server->display, &luminus_frames_v1_interface, 1, NULL, on_bind);
	parts.settings_change.notify = on_settings_change;
	wl_signal_add(&server->events.settings_change, &parts.settings_change);
	use_own_style();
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
	strip_create(&title->strip, title->tree);
	wl_list_insert(&parts.titles, &title->link);
	ask_for(title);
	return title;
}

void title_destroy(struct title *title) {
	if (title->resource != NULL) {
		luminus_frame_v1_send_gone(title->resource);
		wl_resource_set_user_data(title->resource, NULL);
	}
	wlr_scene_node_destroy(&title->tree->node);
	wl_list_remove(&title->link);
	free(title->told_title);
	free(title->told_program);
	free(title->told_tabs);
	free(title);
}

void title_update(struct title *title, int above, int below) {
	int width = title->window->box.width, height = parts.server->title_height;
	wlr_scene_node_set_enabled(&title->tree->node, !title->window->fullscreen);
	if (title->window->fullscreen) {
		return;
	}
	wlr_scene_node_set_position(&title->tree->node, 0, -height);
	wlr_scene_rect_set_size(title->ground, width, height);
	effects_round_rect(title->ground, (struct corners){above, above, below, below});
	strip_put(&title->strip, width);
	draw(title);
	tell(title);
}
