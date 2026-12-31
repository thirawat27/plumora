#include "settings/layout.h"

#include <stdlib.h>
#include <string.h>
#include <wlr/interfaces/wlr_keyboard.h>
#include <wlr/util/log.h>
#include <xkbcommon/xkbcommon.h>

#include "base/server.h"
#include "settings/settings.h"

static struct {
	struct wl_list keyboards;
	struct wl_listener settings_change;
	struct xkb_keymap *keymap; // for all of them, or NULL
	char *made_of; // the settings that it comes from
} parts;

// "us, th" without the room, as XKB wants it.
static void squeeze(const char *from, char to[], size_t size) {
	size_t length = 0;
	for (; *from != '\0' && length + 1 < size; from++) {
		if (*from != ' ') {
			to[length++] = *from;
		}
	}
	to[length] = '\0';
}

// Where there is no setting, XKB takes the variables XKB_DEFAULT_* or what the system has.
static struct xkb_keymap *make(bool ours) {
	char layouts[256], variants[256], options[512];
	squeeze(settings()->layouts, layouts, sizeof(layouts));
	squeeze(settings()->variants, variants, sizeof(variants));
	squeeze(settings()->layout_options, options, sizeof(options));
	struct xkb_rule_names names = {0};
	if (ours) {
		names.layout = layouts[0] != '\0' ? layouts : NULL;
		names.variant = variants[0] != '\0' ? variants : NULL;
		names.options = options[0] != '\0' ? options : NULL;
	}
	struct xkb_context *context = xkb_context_new(XKB_CONTEXT_NO_FLAGS);
	struct xkb_keymap *keymap =
		context != NULL ? xkb_keymap_new_from_names(context, &names, XKB_KEYMAP_COMPILE_NO_FLAGS) : NULL;
	xkb_context_unref(context);
	return keymap;
}

// Whether it is another one than before.
static bool make_keymap(void) {
	char from[1100];
	snprintf(from, sizeof(from), "%.255s\n%.255s\n%.511s", settings()->layouts, settings()->variants,
		settings()->layout_options);
	if (parts.keymap != NULL && parts.made_of != NULL && strcmp(from, parts.made_of) == 0) {
		return false;
	}
	struct xkb_keymap *keymap = make(true);
	if (keymap == NULL) {
		wlr_log(WLR_ERROR, "There is no such layout of a keyboard: \"%s\"", settings()->layouts);
		keymap = parts.keymap == NULL ? make(false) : NULL;
	}
	if (keymap == NULL) {
		return false; // The one from before is better than none.
	}
	xkb_keymap_unref(parts.keymap);
	parts.keymap = keymap;
	free(parts.made_of);
	parts.made_of = strdup(from);
	return true;
}

// The keyboards of a test, and of programs that type, bring their own keymap.
static bool is_real(const struct wlr_keyboard *keyboard) {
	return keyboard->impl == NULL || strcmp(keyboard->impl->name, "virtual-keyboard") != 0;
}

static void set_up(struct wlr_keyboard *keyboard) {
	wlr_keyboard_set_repeat_info(keyboard, settings()->repeat_rate, settings()->repeat_delay);
	if (parts.keymap == NULL || !is_real(keyboard) || keyboard->keymap == parts.keymap) {
		return;
	}
	wlr_keyboard_set_keymap(keyboard, parts.keymap);
	const xkb_mod_index_t number = xkb_keymap_mod_get_index(parts.keymap, XKB_MOD_NAME_NUM);
	if (settings()->num_lock && number != XKB_MOD_INVALID) {
		wlr_keyboard_notify_modifiers(keyboard, 0, 0, 1u << number, 0);
	}
}

static void on_settings_change(struct wl_listener *listener, void *data) {
	make_keymap();
	const struct layout *layout;
	wl_list_for_each(layout, &parts.keyboards, link) {
		set_up(layout->keyboard);
	}
}

void layouts_start(struct server *server) {
	wl_list_init(&parts.keyboards);
	make_keymap();
	parts.settings_change.notify = on_settings_change;
	wl_signal_add(&server->events.settings_change, &parts.settings_change);
}

void layouts_finish(struct server *server) {
	wl_list_remove(&parts.settings_change.link);
	xkb_keymap_unref(parts.keymap);
	parts.keymap = NULL;
	free(parts.made_of);
	parts.made_of = NULL;
}

void layout_add(struct layout *layout, struct wlr_keyboard *keyboard) {
	layout->keyboard = keyboard;
	wl_list_insert(&parts.keyboards, &layout->link);
	set_up(keyboard);
}

void layout_remove(struct layout *layout) {
	wl_list_remove(&layout->link);
}

void layout_go(struct server *server, uint32_t next) {
	const struct layout *layout;
	wl_list_for_each(layout, &parts.keyboards, link) {
		struct wlr_keyboard *keyboard = layout->keyboard;
		const xkb_layout_index_t count = keyboard->keymap != NULL ? xkb_keymap_num_layouts(keyboard->keymap) : 0;
		if (count > 1) {
			const xkb_layout_index_t now = xkb_state_serialize_layout(keyboard->xkb_state, XKB_STATE_LAYOUT_EFFECTIVE);
			wlr_keyboard_notify_modifiers(keyboard, keyboard->modifiers.depressed, keyboard->modifiers.latched,
				keyboard->modifiers.locked, (now + (next != 0 ? 1 : count - 1)) % count);
		}
	}
}
