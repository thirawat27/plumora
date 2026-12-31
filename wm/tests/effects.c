// Blur, shadows and round corners: effects <plumora-wm>
#include "ext-background-effect-v1-client.h"
#include "program.h"
#include "wlr-layer-shell-unstable-v1-client.h"
#include "xdg-decoration-unstable-v1-client.h"
#include "xdg-shell-client.h"

static bool is_mixed(uint32_t dot) {
	unsigned red = dot >> 16 & 0xff, blue = dot & 0xff;
	return red > 40 && blue > 40;
}

// The blur next to something that changes is drawn again, whatever else changes at the same time.
static void blurs_again(struct program *program) {
	enum {
		LEFT = ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT,
		RIGHT = ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT,
		TOP = ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP,
		BOTTOM = ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM,
	};
	struct sheet *ground = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_BOTTOM, LEFT | RIGHT | TOP | BOTTOM, 0, 0, -1,
		0xff0000ff);
	struct sheet *stain = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_BOTTOM, LEFT, 400, 590, -1, 0xffff0000);
	struct sheet *corner = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_BOTTOM, LEFT | TOP, 10, 10, -1, 0xff0000ff);
	struct sheet *other = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_BOTTOM, RIGHT | BOTTOM, 10, 10, -1, 0xff0000ff);
	struct sheet *bar = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_TOP, LEFT | BOTTOM, 400, 60, -1, 0x10101010);
	struct ext_background_effect_surface_v1 *effect =
		ext_background_effect_manager_v1_get_background_effect(program->effects, bar->surface);
	struct wl_region *region = wl_compositor_create_region(program->compositor);
	wl_region_add(region, 0, 0, 400, 60);
	ext_background_effect_surface_v1_set_blur_region(effect, region);
	wl_region_destroy(region);
	sheet_paint(bar);
	program_settle(program);
	struct shot shot = shot_screen(program);
	CHECK(is_mixed(shot_dot(&shot, 200, 662)));

	stain->color = 0xff0000ff;
	sheet_paint(stain);
	sheet_paint(corner);
	sheet_paint(other);
	program_settle(program);
	shot = shot_screen(program);
	CHECK(!is_mixed(shot_dot(&shot, 200, 662)));

	ext_background_effect_surface_v1_destroy(effect);
	struct sheet *all[] = {bar, other, corner, stain, ground};
	for (size_t at = 0; at < sizeof(all) / sizeof(all[0]); at++) {
		sheet_close(all[at]);
	}
}

static void blurs(struct program *program) {
	CHECK(program->effects != NULL);
	const uint32_t left = ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT | ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP |
		ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM;
	// One half of the screen is red and the other one blue.
	layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_BACKGROUND, left | ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT, 0, 0, -1,
		0xff0000ff);
	layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_BOTTOM, left, 640, 0, -1, 0xffff0000);
	// In front of it lies a pane that is nearly clear.
	struct sheet *pane = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_TOP, 0, 400, 400, 0, 0x10101010);

	struct shot shot = shot_screen(program);
	CHECK(!is_mixed(shot_dot(&shot, 635, 360)) && !is_mixed(shot_dot(&shot, 645, 360)));

	struct ext_background_effect_surface_v1 *effect =
		ext_background_effect_manager_v1_get_background_effect(program->effects, pane->surface);
	struct wl_region *region = wl_compositor_create_region(program->compositor);
	wl_region_add(region, 0, 0, 400, 200); // only its upper half
	ext_background_effect_surface_v1_set_blur_region(effect, region);
	wl_region_destroy(region);
	sheet_paint(pane);
	program_settle(program);
	shot = shot_screen(program);
	CHECK(is_mixed(shot_dot(&shot, 635, 260)) && is_mixed(shot_dot(&shot, 645, 260)));
	CHECK(!is_mixed(shot_dot(&shot, 635, 460)) && !is_mixed(shot_dot(&shot, 645, 460)));
	CHECK(!is_mixed(shot_dot(&shot, 635, 100)) && !is_mixed(shot_dot(&shot, 645, 100)));

	// A circle, whose left edge lies where the colors meet, and then two boxes that lie apart. The pane begins at 440, 160.
	struct wl_region *circle = wl_compositor_create_region(program->compositor);
	for (int row = 0; row < 200; row++) {
		int high = 100 - (row < 100 ? row : 199 - row), away = 0;
		while ((100 - away) * (100 - away) + high * high > 100 * 100) {
			away++;
		}
		wl_region_add(circle, 190 + away, row, 200 - 2 * away, 1);
	}
	ext_background_effect_surface_v1_set_blur_region(effect, circle);
	wl_region_destroy(circle);
	sheet_paint(pane);
	program_settle(program);
	shot = shot_screen(program);
	CHECK(is_mixed(shot_dot(&shot, 635, 260)) && is_mixed(shot_dot(&shot, 645, 260)));
	CHECK(!is_mixed(shot_dot(&shot, 645, 165)) && !is_mixed(shot_dot(&shot, 645, 355)));

	struct wl_region *boxes = wl_compositor_create_region(program->compositor);
	wl_region_add(boxes, 0, 0, 400, 100);
	wl_region_add(boxes, 0, 300, 400, 100);
	ext_background_effect_surface_v1_set_blur_region(effect, boxes);
	wl_region_destroy(boxes);
	sheet_paint(pane);
	program_settle(program);
	shot = shot_screen(program);
	CHECK(is_mixed(shot_dot(&shot, 635, 165)) && is_mixed(shot_dot(&shot, 645, 555)));
	CHECK(!is_mixed(shot_dot(&shot, 635, 360)) && !is_mixed(shot_dot(&shot, 645, 360)));

	ext_background_effect_surface_v1_destroy(effect);
	sheet_paint(pane);
	program_settle(program);
	shot = shot_screen(program);
	CHECK(!is_mixed(shot_dot(&shot, 635, 260)) && !is_mixed(shot_dot(&shot, 645, 260)));

	// At the edge of the screen there is nothing beyond from which the blur could take colors.
	struct sheet *bar = layer_open(program, ZWLR_LAYER_SHELL_V1_LAYER_TOP, ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM, 400, 60, 0,
		0x10101010);
	effect = ext_background_effect_manager_v1_get_background_effect(program->effects, bar->surface);
	region = wl_compositor_create_region(program->compositor);
	wl_region_add(region, 0, 0, 400, 60);
	ext_background_effect_surface_v1_set_blur_region(effect, region);
	wl_region_destroy(region);
	sheet_paint(bar);
	program_settle(program);
	shot = shot_screen(program);
	CHECK(is_mixed(shot_dot(&shot, 635, 665)) && is_mixed(shot_dot(&shot, 645, 665)));
	CHECK(is_mixed(shot_dot(&shot, 635, 718)) && is_mixed(shot_dot(&shot, 645, 718)));
	ext_background_effect_surface_v1_destroy(effect);
	sheet_close(bar);

	// The surface goes before the wish.
	effect = ext_background_effect_manager_v1_get_background_effect(program->effects, pane->surface);
	sheet_close(pane);
	ext_background_effect_surface_v1_destroy(effect);
	program_settle(program);
}

static unsigned blue_of(uint32_t dot) {
	return dot & 0xff;
}

// The background is blue here.
static void rounds_and_shades(struct program *program) {
	const uint32_t green = 0xff00ff00;
	struct sheet *own = window_open(program, 400, 300, green, "with a frame of its own");
	struct shot shot = shot_screen(program);
	int box[4];
	CHECK(shot_find(&shot, green, box));
	CHECK(shot_dot(&shot, box[0], box[1]) == green && shot_dot(&shot, box[2], box[3]) == green);
	CHECK(blue_of(shot_dot(&shot, box[2] + 3, 360)) == 0xff);
	sheet_close(own);

	program->wants_frames = true;
	struct sheet *framed = window_open(program, 400, 300, green, "with our frame");
	CHECK(framed->framed);
	shot = shot_screen(program);
	CHECK(shot_find(&shot, green, box) && box[2] - box[0] == 399 && box[3] - box[1] == 299);
	CHECK(shot_dot(&shot, box[0], box[1]) != green && shot_dot(&shot, box[2], box[1]) != green);
	CHECK(shot_dot(&shot, box[0], box[3]) != green && shot_dot(&shot, box[2], box[3]) != green);
	// The shadow gets lighter with every step, and it is behind the window only.
	unsigned near = blue_of(shot_dot(&shot, box[2] + 3, 360)), far = blue_of(shot_dot(&shot, box[2] + 14, 360));
	CHECK(near < far && far < 0xff && blue_of(shot_dot(&shot, box[2] + 40, 360)) == 0xff);
	CHECK(shot_dot(&shot, (box[0] + box[2]) / 2, (box[1] + box[3]) / 2) == green);

	xdg_toplevel_set_maximized(framed->toplevel);
	program_settle(program);
	shot = shot_screen(program);
	CHECK(shot_dot(&shot, 0, 0) == green && shot_dot(&shot, shot.width - 1, shot.height - 1) == green);
	xdg_toplevel_unset_maximized(framed->toplevel);
	program_settle(program);
	shot = shot_screen(program);
	CHECK(shot_dot(&shot, box[0], box[1]) != green && shot_dot(&shot, box[0] + 20, box[1]) == green);

	zxdg_toplevel_decoration_v1_set_mode(framed->frame, ZXDG_TOPLEVEL_DECORATION_V1_MODE_CLIENT_SIDE);
	program_settle(program);
	CHECK(!framed->framed);
	shot = shot_screen(program);
	CHECK(shot_dot(&shot, box[0], box[1]) == green && blue_of(shot_dot(&shot, box[2] + 3, 360)) == 0xff);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
	blurs(program);
	blurs_again(program);
	rounds_and_shades(program);
	program_end(program);
	return EXIT_SUCCESS;
}
