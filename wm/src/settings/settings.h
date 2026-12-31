// What a person can set with a number, a word or a yes. Keys and windows have files of their own.
#ifndef LUMINUS_SETTINGS_H
#define LUMINUS_SETTINGS_H

#include <stdbool.h>
#include <stdio.h>

struct near;

enum focus {
	FOCUS_CLICK,
	FOCUS_POINTER, // the window below the pointer has the keyboard
};

struct settings {
	// Windows
	int workspaces; // of each screen at the beginning
	int gap; // around windows that share a screen
	int corners; // how round they are
	bool shadows;
	bool titles; // as long as no program of a desktop draws them
	int title_height;
	unsigned title_color, title_signs, line_color; // 0xrrggbb
	enum focus focus;
	int raise; // milliseconds until a window that has the keyboard by the pointer alone comes to the front, or 0

	// Keyboards
	bool usual_keys; // those of the lists in shortcut.c and trigger.c
	char *layouts, *variants, *layout_options; // as XKB names them, or empty for those of the system
	int repeat_rate, repeat_delay;
	bool num_lock;

	// Mice and touchpads
	int mouse_speed, touchpad_speed; // from -100 to 100
	bool mouse_even, touchpad_even; // the same speed however fast the hand is
	bool mouse_natural, touchpad_natural; // what is below moves with the fingers
	bool mouse_left, touchpad_left; // for the left hand
	int mouse_scroll, touchpad_scroll; // percent
	bool middle; // both buttons at once are the middle one
	bool tap, tap_drag, still_while_typing;
	char *cursor_theme;
	int cursor_size;
	int corner_delay; // milliseconds that the pointer has to rest there
};

// Those that are valid now. They stay in the same place.
const struct settings *settings(void);

void settings_reset(void);
// False when there is no setting of this name. Otherwise `wrong` says what is wrong with the value, or is empty.
bool settings_set(const char *name, const char *value, char wrong[]);
void settings_suggest(struct near *near);
// All of them as a file that somebody can read and change, with what they are without it.
void settings_print(FILE *file);

#endif
