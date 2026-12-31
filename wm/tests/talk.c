// Scripts that ask for things and hear what happens: talk <luminus>
#define _GNU_SOURCE
#include <fcntl.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <unistd.h>

#include "program.h"
#include "xdg-shell-client.h"

enum {
	RED = 0xffff0000,
	GREEN = 0xff00ff00,
};

static const char *manager;
static char said[1 << 16];

// What a command says, and how it ends.
static int ask(struct program *program, const char *words) {
	char line[512];
	snprintf(line, sizeof(line), "%s %s 2>&1", manager, words);
	FILE *pipe = popen(line, "r");
	CHECK(pipe != NULL);
	said[fread(said, 1, sizeof(said) - 1, pipe)] = '\0';
	const int state = pclose(pipe);
	CHECK(WIFEXITED(state));
	program_settle(program);
	return WEXITSTATUS(state);
}

static bool has(const char *part) {
	if (strstr(said, part) != NULL) {
		return true;
	}
	fprintf(stderr, "%s\nhas no %s\n", said, part);
	return false;
}

static int connect_raw(void) {
	struct sockaddr_un place = {.sun_family = AF_UNIX};
	snprintf(place.sun_path, sizeof(place.sun_path), "%s/luminus-%s.sock", getenv("XDG_RUNTIME_DIR"),
		getenv("WAYLAND_DISPLAY"));
	const int file = socket(AF_UNIX, SOCK_STREAM, 0);
	CHECK(file >= 0 && connect(file, (struct sockaddr *)&place, sizeof(place)) == 0);
	return file;
}

// What has come by now.
static void hear(struct program *program, int file) {
	program_settle(program);
	usleep(50000);
	const ssize_t got = recv(file, said, sizeof(said) - 1, MSG_DONTWAIT);
	said[got > 0 ? got : 0] = '\0';
}

static void save(const char *folder, const char *name, const char *text) {
	char path[128];
	snprintf(path, sizeof(path), "%s/%s", folder, name);
	FILE *file = fopen(path, "w");
	CHECK(file != NULL && fputs(text, file) >= 0 && fclose(file) == 0);
	usleep(120000);
}

// Whoever watches hears of new settings, and not when another file in the same folder has changed.
static void settings(void) {
	char folder[] = "/tmp/luminus-talk-XXXXXX", path[64], line[128];
	CHECK(mkdtemp(folder) != NULL);
	snprintf(path, sizeof(path), "%s/luminus.conf", folder);
	save(folder, "luminus.conf", "gap = 8\n");
	unsetenv("LUMINUS_SOCKET");
	struct program *program = program_start_with(manager, path);
	const int watcher = connect_raw();
	CHECK(write(watcher, "watch\n", 6) == 6);
	hear(program, watcher);
	save(folder, "other.conf", "gap = 9\n");
	hear(program, watcher);
	CHECK(said[0] == '\0');
	save(folder, "luminus.conf", "gap = 10\n");
	hear(program, watcher);
	CHECK(has("{\"event\":\"settings\"}"));
	close(watcher);
	program_end(program);
	snprintf(line, sizeof(line), "rm -r %s", folder);
	CHECK(system(line) == 0);
}

int main(int count, char *words[]) {
	CHECK(count == 2);
	manager = words[1];
	unsetenv("LUMINUS_SOCKET");
	struct program *program = program_start(manager);
	CHECK(ask(program, "get windows") == 0 && strcmp(said, "[]\n") == 0);

	struct sheet *red = window_open_as(program, "red", 300, 200, RED, "A \"title\" with \\ and \n and \xe0\xb8\x81");
	struct sheet *green = window_open_as(program, "green", 300, 200, GREEN, "other");
	CHECK(ask(program, "get windows") == 0);
	CHECK(has("\"program\":\"red\",\"title\":\"A \\\"title\\\" with \\\\ and \\u000a and \xe0\xb8\x81\""));
	CHECK(has("\"width\":300,\"height\":200,\"active\":true") && has("\"workspace\":1"));
	CHECK(ask(program, "get screens") == 0 && has("\"name\":\"HEADLESS-1\"") && has("\"number\":4"));

	// The same names as for keys.
	CHECK(green->active && ask(program, "do use red, maximize on") == 0 && said[0] == '\0');
	CHECK(red->active && red->maximized && !green->maximized);
	CHECK(ask(program, "do maximize off, use GRE*") == 0 && green->active && !red->maximized);
	CHECK(ask(program, "do maximise") == 1 && has("Perhaps it is \"maximize\""));
	CHECK(ask(program, "do use nobody else workspace 2") == 0);
	CHECK(ask(program, "get screens") == 0 && has("{\"number\":2,\"shown\":true"));
	CHECK(ask(program, "do use red else workspace 3") == 0 && red->active);
	CHECK(ask(program, "do use") == 1 && ask(program, "do use red else nonsense") == 1);
	CHECK(ask(program, "get everything") == 1 && ask(program, "get") == 2);

	// Whoever watches hears first how things are, and then only what changes.
	const int watcher = connect_raw();
	CHECK(write(watcher, "watch\n", 6) == 6);
	hear(program, watcher);
	CHECK(has("{\"event\":\"screens\"") && has("\"program\":\"red\"") && has("\"program\":\"green\""));
	hear(program, watcher);
	CHECK(said[0] == '\0');
	xdg_toplevel_set_title(green->toplevel, "a new one");
	hear(program, watcher);
	CHECK(has("\"title\":\"a new one\"") && strstr(said, "\"program\":\"red\"") == NULL);
	sheet_close(green);
	hear(program, watcher);
	CHECK(has("{\"event\":\"gone\",\"id\":\"") && !has("\"id\":\"\""));

	// Those who say nothing, too much or something else, or leave in the middle, disturb nobody.
	char much[8192];
	memset(much, 'x', sizeof(much));
	const int silent = connect_raw(), loud = connect_raw(), strange = connect_raw(), short_one = connect_raw();
	CHECK(send(loud, much, sizeof(much), MSG_NOSIGNAL) > 0);
	CHECK(write(strange, "\n", 1) == 1 && write(short_one, "do max", 6) == 6);
	close(short_one);
	hear(program, strange);
	CHECK(has("wrong "));
	int many[80];
	for (int at = 0; at < 80; at++) {
		many[at] = connect_raw();
	}
	for (int at = 0; at < 80; at++) {
		close(many[at]);
	}
	program_settle(program);
	// One who does not read any more is left behind.
	const int lazy = connect_raw();
	CHECK(write(lazy, "watch\n", 6) == 6);
	for (int at = 0; at < 6000; at++) {
		char title[1024];
		snprintf(title, sizeof(title), "%d %.*s", at, 900, much);
		xdg_toplevel_set_title(red->toplevel, title);
		if (at % 20 == 0) {
			CHECK(wl_display_roundtrip(program->display) >= 0);
			while (recv(watcher, said, sizeof(said), MSG_DONTWAIT) > 0) {
			}
		}
	}
	CHECK(ask(program, "do maximize") == 0 && red->maximized);
	hear(program, watcher);
	CHECK(has("\"maximized\":true"));
	close(silent);
	close(loud);
	close(strange);
	close(lazy);
	close(watcher);

	char line[256];
	snprintf(line, sizeof(line), "%s do end", manager);
	CHECK(system(line) == 0);
	int state;
	CHECK(waitpid(program->manager, &state, 0) == program->manager && WIFEXITED(state) && WEXITSTATUS(state) == 0);
	CHECK(rmdir(program->folder) == 0); // It has taken its sockets away.
	settings();
	return EXIT_SUCCESS;
}
