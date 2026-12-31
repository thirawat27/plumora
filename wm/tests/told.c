#include "told.h"

#include <string.h>

#include "luminus-shell-v1-client.h"
#include "program.h"

struct told {
	char title[16];
	uint32_t state;
};
static struct told all[8];
static int count;

static void on_title(void *data, struct luminus_frame_v1 *frame, const char *title) {
	snprintf(((struct told *)data)->title, 16, "%s", title);
}
static void on_state(void *data, struct luminus_frame_v1 *frame, uint32_t state) {
	((struct told *)data)->state = state;
}
static void on_program(void *data, struct luminus_frame_v1 *frame, const char *program) {
}
static void on_tabs(void *data, struct luminus_frame_v1 *frame, uint32_t tabs, uint32_t own) {
}
static void on_tab(void *data, struct luminus_frame_v1 *frame, const char *title, const char *program, uint32_t calls) {
}
static void on_width(void *data, struct luminus_frame_v1 *frame, int32_t width) {
}
static void on_scale(void *data, struct luminus_frame_v1 *frame, uint32_t scale) {
}
static void on_pointer(void *data, struct luminus_frame_v1 *frame, uint32_t button, uint32_t down, uint32_t tab) {
}
static void on_done(void *data, struct luminus_frame_v1 *frame) {
}
static void on_gone(void *data, struct luminus_frame_v1 *frame) {
	((struct told *)data)->title[0] = '\0';
}
static const struct luminus_frame_v1_listener frame_listener = {
	.title = on_title,
	.program = on_program,
	.tabs = on_tabs,
	.tab = on_tab,
	.state = on_state,
	.width = on_width,
	.scale = on_scale,
	.pointer = on_pointer,
	.done = on_done,
	.gone = on_gone,
};
static void on_frame(void *data, struct luminus_frames_v1 *frames, struct luminus_frame_v1 *frame) {
	CHECK(count < 8);
	luminus_frame_v1_add_listener(frame, &frame_listener, &all[count++]);
}
static const struct luminus_frames_v1_listener frames_listener = {.frame = on_frame};

void told_start(struct program *program) {
	struct luminus_frames_v1 *frames =
		wl_registry_bind(program->registry, program->titles_name, &luminus_frames_v1_interface, 1);
	luminus_frames_v1_add_listener(frames, &frames_listener, NULL);
	luminus_frames_v1_set_style(frames, 36, 0xf0f0f3, 0xdcdce3);
	program_settle(program);
}

bool told_calls(const char *title) {
	for (int at = 0; at < count; at++) {
		if (strcmp(all[at].title, title) == 0) {
			return (all[at].state & LUMINUS_FRAME_V1_STATE_CALLS) != 0;
		}
	}
	CHECK(!"such a window");
	return false;
}
