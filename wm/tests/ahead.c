// Loaded into the window manager by the test "x11 ahead". Whenever something is sent to X11, it also reads what X11 has
// said. Those events then lie in the queue while the socket is silent, which otherwise only happens now and then.
#include <dlfcn.h>
#include <stdlib.h>
#include <xcb/xcb.h>

int xcb_flush(xcb_connection_t *connection) {
	static int (*real)(xcb_connection_t *);
	if (real == NULL) {
		*(void **)&real = dlsym(RTLD_NEXT, "xcb_flush");
	}
	int result = real(connection);
	free(xcb_get_input_focus_reply(connection, xcb_get_input_focus(connection), NULL));
	return result;
}
