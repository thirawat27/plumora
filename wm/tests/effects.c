// Blurs what is behind a surface, as the program asks for: effects <plumora-wm>
#include "ext-background-effect-v1-client.h"
#include "program.h"
#include "wlr-layer-shell-unstable-v1-client.h"

static bool is_mixed(uint32_t dot) {
	unsigned red = dot >> 16 & 0xff, blue = dot & 0xff;
	return red > 40 && blue > 40;
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	struct program *program = program_start(words[1]);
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

	ext_background_effect_surface_v1_destroy(effect);
	sheet_paint(pane);
	program_settle(program);
	shot = shot_screen(program);
	CHECK(!is_mixed(shot_dot(&shot, 635, 260)) && !is_mixed(shot_dot(&shot, 645, 260)));

	// The surface goes before the wish.
	effect = ext_background_effect_manager_v1_get_background_effect(program->effects, pane->surface);
	sheet_close(pane);
	ext_background_effect_surface_v1_destroy(effect);
	program_settle(program);
	program_end(program);
	return EXIT_SUCCESS;
}
