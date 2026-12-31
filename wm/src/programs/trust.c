#include "programs/trust.h"

#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>
#include <wayland-server-core.h>
#include <wlr/util/log.h>

#include "base/server.h"

struct friend {
	struct wl_client *client;
	struct wl_list link; // parts.friends
	struct wl_listener destroy;
};

static struct {
	struct wl_event_source *source; // NULL when nobody can come any more
	int socket;
	struct wl_list friends;
} parts;

bool trust_has(const struct wl_client *client) {
	const struct friend *friend;
	if (parts.friends.next == NULL) {
		return false;
	}
	wl_list_for_each(friend, &parts.friends, link) {
		if (friend->client == client) {
			return true;
		}
	}
	return false;
}

static void on_destroy(struct wl_listener *listener, void *data) {
	struct friend *friend = wl_container_of(listener, friend, destroy);
	wl_list_remove(&friend->link);
	wl_list_remove(&friend->destroy.link);
	free(friend);
}

static void let_in(struct server *server, int file) {
	struct friend *friend = calloc(1, sizeof(*friend));
	struct wl_client *client = friend != NULL ? wl_client_create(server->display, file) : NULL;
	if (client == NULL) {
		wlr_log_errno(WLR_ERROR, "Cannot let a program of the desktop in");
		free(friend);
		close(file);
		return;
	}
	friend->client = client;
	friend->destroy.notify = on_destroy;
	wl_client_add_destroy_listener(client, &friend->destroy);
	wl_list_insert(&parts.friends, &friend->link);
}

static void stop(void) {
	if (parts.source != NULL) {
		wl_event_source_remove(parts.source);
		parts.source = NULL;
		close(parts.socket);
	}
}

static int on_readable(int socket, uint32_t what, void *data) {
	char byte;
	union {
		struct cmsghdr header;
		char bytes[CMSG_SPACE(sizeof(int))];
	} control;
	struct iovec text = {.iov_base = &byte, .iov_len = 1};
	struct msghdr message = {
		.msg_iov = &text,
		.msg_iovlen = 1,
		.msg_control = control.bytes,
		.msg_controllen = sizeof(control.bytes),
	};
	ssize_t got = recvmsg(socket, &message, MSG_CMSG_CLOEXEC | MSG_DONTWAIT);
	if (got < 0 && (errno == EAGAIN || errno == EINTR)) {
		return 0;
	}
	if (got <= 0) {
		stop(); // The session has gone.
		return 0;
	}
	for (struct cmsghdr *part = CMSG_FIRSTHDR(&message); part != NULL; part = CMSG_NXTHDR(&message, part)) {
		if (part->cmsg_level == SOL_SOCKET && part->cmsg_type == SCM_RIGHTS && part->cmsg_len == CMSG_LEN(sizeof(int))) {
			int file;
			memcpy(&file, CMSG_DATA(part), sizeof(file));
			let_in(data, file);
		}
	}
	return 0;
}

bool trust_start(struct server *server, int socket) {
	wl_list_init(&parts.friends);
	if (socket < 0) {
		return true;
	}
	// No program that is started from here may hold it.
	if (fcntl(socket, F_SETFD, FD_CLOEXEC) < 0) {
		wlr_log_errno(WLR_ERROR, "Nobody can come through the socket for the desktop");
		return false;
	}
	parts.socket = socket;
	parts.source = wl_event_loop_add_fd(server->loop, socket, WL_EVENT_READABLE, on_readable, server);
	return parts.source != NULL;
}

void trust_finish(struct server *server) {
	stop();
}
