#include "draw/card.h"

#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES2/gl2.h>
#include <gbm.h>
#include <stdlib.h>
#include <string.h>
#include <wlr/backend.h>
#include <wlr/util/log.h>

// The name of what draws there, as OpenGL knows it. It is not valid any more once the display is gone.
static const char *open_gl(EGLDisplay display) {
	const EGLint wanted[] = {EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE};
	if (!eglInitialize(display, NULL, NULL) || !eglBindAPI(EGL_OPENGL_ES_API)) {
		return NULL;
	}
	EGLContext context = eglCreateContext(display, EGL_NO_CONFIG_KHR, EGL_NO_CONTEXT, wanted);
	if (context == EGL_NO_CONTEXT || !eglMakeCurrent(display, EGL_NO_SURFACE, EGL_NO_SURFACE, context)) {
		return NULL;
	}
	return (const char *)glGetString(GL_RENDERER);
}

static bool is_processor(const char *name) {
	const char *known[] = {"llvmpipe", "softpipe", "swrast", "SwiftShader"};
	for (size_t at = 0; at < sizeof(known) / sizeof(known[0]); at++) {
		if (strstr(name, known[at]) != NULL) {
			return true;
		}
	}
	return false;
}

bool card_draws(struct wlr_backend *backend) {
	const char *allowed = getenv("WLR_RENDERER_ALLOW_SOFTWARE");
	int card = wlr_backend_get_drm_fd(backend);
	if (card < 0 || (allowed != NULL && strcmp(allowed, "1") == 0)) {
		return true;
	}
	struct gbm_device *device = gbm_create_device(card);
	if (device == NULL) {
		return false;
	}
	bool draws = false;
	EGLDisplay display = eglGetPlatformDisplay(EGL_PLATFORM_GBM_KHR, device, NULL);
	if (display != EGL_NO_DISPLAY) {
		const char *name = open_gl(display);
		draws = name != NULL && !is_processor(name);
		wlr_log(WLR_INFO, "OpenGL is drawn by %s", name != NULL ? name : "nobody");
		eglMakeCurrent(display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
		eglTerminate(display);
		eglReleaseThread();
	}
	gbm_device_destroy(device);
	return draws;
}
