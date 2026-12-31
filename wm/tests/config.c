// The file with the settings, and the commands that are about it: config <luminus>
#define _GNU_SOURCE
#include <linux/input-event-codes.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "program.h"
#include "virtual-keyboard-unstable-v1-client.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	SUPER = 64,
	SHIFT = 1,
};

static char folder[] = "/tmp/luminus-config-XXXXXX";
static char path[64];

static void write_to(const char *name, const char *text) {
	FILE *file = fopen(name, "w");
	CHECK(file != NULL && fputs(text, file) >= 0 && fclose(file) == 0);
}

static bool exists(const char *name) {
	char whole[128];
	snprintf(whole, sizeof(whole), "%s/%s", folder, name);
	for (int times = 0; times < 100; times++) {
		if (access(whole, F_OK) == 0) {
			return true;
		}
		usleep(20000);
	}
	return false;
}

static bool is(struct program *program, int left, int top, int width, int height) {
	int box[4] = {0, 0, -1, -1};
	for (int times = 0; times < 20; times++) {
		struct shot shot = shot_screen(program);
		if (shot_find(&shot, RED, box) && box[0] == left && box[1] == top && box[2] - box[0] + 1 == width &&
				box[3] - box[1] + 1 == height) {
			return true;
		}
		usleep(20000);
		program_settle(program);
	}
	fprintf(stderr, "it is %dx%d at %d,%d\n", box[2] - box[0] + 1, box[3] - box[1] + 1, box[0], box[1]);
	return false;
}

// What a command says, and how it ends.
static int ask(const char *manager, const char *words, char said[], size_t size) {
	char line[512];
	snprintf(line, sizeof(line), "%s %s", manager, words);
	FILE *pipe = popen(line, "r");
	CHECK(pipe != NULL);
	size_t got = fread(said, 1, size - 1, pipe);
	said[got] = '\0';
	const int state = pclose(pipe);
	CHECK(WIFEXITED(state));
	return WEXITSTATUS(state);
}

static void commands(const char *manager) {
	char said[32768], words[256];
	write_to(path, "\xef\xbb\xbfgap = 20 # points\r\n\n   # a remark\nKEY Super+Shift+Q=close , maximize\n"
		"key super+t = run sh -c 'echo a, b # c'\nkey super+? = hide\nkey super+ก = hide\nkey super++ = widen\n"
		"focus = Pointer\nmouse natural = on\n");
	snprintf(words, sizeof(words), "check %s", path);
	CHECK(ask(manager, words, said, sizeof(said)) == 0 && strstr(said, "Everything is right") != NULL);

	write_to(path, "gap = 8\ngap = many\ngapp = 8\nkey super+q = maximise\nkey supper+q = close\nkey super+escpe = close\n"
		"key super+q\nfocus = click\nkey super+q = firefox\nkey super+q = workspace 0\nkye super+q = close\n"
		"gap = -1\nfocus = no\nkey super+q = close,\nkey super+q = run\n = 3\nzzzzzzzzz = 3\n");
	CHECK(ask(manager, words, said, sizeof(said)) == 1);
	fputs(said, stderr);
	static const char *const expected[] = {
		"Line 2: \"gap\" has to be a number from 0 to 200\n",
		"Line 3: There is no setting \"gapp\". Perhaps it is \"gap\"\n",
		"Line 4: Nothing is called \"maximise\". Perhaps it is \"maximize\"\n",
		"Line 5: There is no key \"supper\". Perhaps it is \"super\"\n",
		"Line 6: There is no key \"escpe\". Perhaps it is \"escape\"\n",
		"Line 7: This needs a =",
		"Line 9: Nothing is called \"firefox\". For a program write \"run firefox\"\n",
		"Line 10: Nothing is called \"workspace 0\"",
		"Line 11: There is no setting \"kye super+q\". Perhaps it is \"key\"\n",
		"Line 12: ",
		"Line 13: \"focus\" is either click or pointer\n",
		"Line 14: It does not say what to do\n",
		"Line 15: \"run\" does not say what\n",
		"Line 16: ",
		"Line 17: There is no setting \"zzzzzzzzz\"\n",
	};
	for (size_t at = 0; at < sizeof(expected) / sizeof(expected[0]); at++) {
		CHECK(strstr(said, expected[at]) != NULL);
	}
	CHECK(strstr(said, "Line 1:") == NULL && strstr(said, "Line 8:") == NULL);
	CHECK(ask(manager, "check /nowhere/at/all", said, sizeof(said)) == 1);

	// Everything in the example is right when it is no remark any more.
	snprintf(words, sizeof(words), "example | sed -E 's/^#([a-z])/\\1/' > %s", path);
	CHECK(ask(manager, words, said, sizeof(said)) == 0);
	snprintf(words, sizeof(words), "check %s", path);
	const int code = ask(manager, words, said, sizeof(said));
	fputs(said, stderr);
	CHECK(code == 0);
	CHECK(ask(manager, "actions", said, sizeof(said)) == 0 && strstr(said, "workspace take #") != NULL);
}

static void press(struct program *program, uint32_t others, uint32_t key) {
	zwp_virtual_keyboard_v1_modifiers(program->keys, others, 0, 0, 0);
	zwp_virtual_keyboard_v1_key(program->keys, 0, key, 1);
	zwp_virtual_keyboard_v1_key(program->keys, 0, key, 0);
	program_settle(program);
}

static void save(struct program *program, const char *text) {
	write_to(path, text);
	usleep(120000);
	program_settle(program);
}

static void used(const char *manager) {
	char text[1024], other[80];
	snprintf(text, sizeof(text),
		"titles = no\ngap = 20\nstart = touch %s/started\nenvironment WORD = heard\nkey super+b = run touch %s/$WORD\n"
		"key super+left = none\nkey super+x = snap right, snap up\nkey super = maximize\nnothing = 1\n", folder, folder);
	write_to(path, text);
	struct program *program = program_start_with(manager, path);
	CHECK(exists("started"));
	struct sheet *red = window_open(program, 200, 200, RED, "red");
	CHECK(is(program, 540, 260, 200, 200));
	keys_press(program, SUPER, KEY_B, 0);
	CHECK(exists("heard"));
	keys_press(program, SUPER, KEY_LEFT, 0); // It does nothing any more.
	CHECK(is(program, 540, 260, 200, 200));
	keys_press(program, SUPER, KEY_X, 0);
	CHECK(is(program, 650, 20, 610, 330));

	// What is saved counts at once.
	save(program, "titles = no\ngap = 0\nusual keys = no\nkey super+m = maximize\n");
	CHECK(is(program, 640, 0, 640, 360));
	keys_press(program, SUPER, KEY_DOWN, 0); // One of the usual keys.
	CHECK(is(program, 640, 0, 640, 360));
	keys_press(program, SUPER, KEY_M, 0);
	CHECK(red->maximized);
	keys_press(program, SUPER, KEY_M, 0);

	// Another file takes its place, as many editors do it.
	snprintf(other, sizeof(other), "%s/other", folder);
	write_to(other, "titles = no\ngap = 10\nkey super = maximize\n");
	CHECK(rename(other, path) == 0);
	usleep(120000);
	CHECK(is(program, 645, 10, 625, 345) && !red->maximized);

	// Super alone, and not together with something else.
	zwp_virtual_keyboard_v1_modifiers(program->keys, 0, 0, 0, 0);
	press(program, 0, KEY_LEFTMETA);
	CHECK(red->maximized);
	zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_LEFTMETA, 1);
	zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_A, 1);
	zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_A, 0);
	zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_LEFTMETA, 0);
	program_settle(program);
	CHECK(red->maximized);
	zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_LEFTMETA, 1);
	hand_press(program, true);
	hand_press(program, false);
	zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_LEFTMETA, 0);
	program_settle(program);
	CHECK(red->maximized);

	// The next layout, and back.
	press(program, SUPER, KEY_SPACE);
	CHECK(program->layout == 1);
	zwp_virtual_keyboard_v1_modifiers(program->keys, SUPER | SHIFT, 0, 0, 1);
	zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_SPACE, 1);
	zwp_virtual_keyboard_v1_key(program->keys, 0, KEY_SPACE, 0);
	program_settle(program);
	CHECK(program->layout == 0);

	// The window below the pointer has the keyboard, and only comes to the front when somebody wants that as well.
	keys_press(program, 0, KEY_LEFTMETA, 0); // Not maximized any more.
	struct sheet *blue = window_open(program, 400, 400, 0xff0000ff, "blue");
	save(program, "titles = no\nfocus = pointer\ngap = 10\nkey super = maximize\n");
	hand_move(program, 1000, 100);
	CHECK(red->active && !blue->active && program->typed == red->surface);
	hand_move(program, 640, 360);
	CHECK(blue->active);
	hand_move(program, 5, 5);
	CHECK(blue->active);
	hand_move(program, 1000, 100);
	struct shot shot = shot_screen(program);
	CHECK(red->active && shot_dot(&shot, 700, 300) == 0xff0000ff);
	save(program, "titles = no\nfocus = pointer\nfocus raise = 50\ngap = 10\nkey super = maximize\n");
	hand_move(program, 640, 360);
	hand_move(program, 1000, 100);
	usleep(100000);
	shot = shot_screen(program);
	CHECK(red->active && shot_dot(&shot, 700, 300) == RED);
	sheet_close(blue);
	press(program, 0, KEY_LEFTMETA);
	CHECK(red->maximized);

	// Without the file everything stays as it is.
	CHECK(unlink(path) == 0);
	usleep(120000);
	program_settle(program);
	press(program, 0, KEY_LEFTMETA);
	CHECK(!red->maximized);
	program_end(program);
}

int main(int count, char *words[]) {
	CHECK(count == 2 && mkdtemp(folder) != NULL);
	snprintf(path, sizeof(path), "%s/luminus.conf", folder);
	commands(words[1]);
	used(words[1]);
	return EXIT_SUCCESS;
}
