// The live picture of a window: what it shows now, also when it is put away or behind others. The one of wlroots reads
// the inside of its own scene and cannot be used with that of SceneFX, so this one keeps to what both offer.
#ifndef LUMINUS_PICTURE_H
#define LUMINUS_PICTURE_H

struct picture;
struct window;
struct wlr_ext_image_capture_source_v1;

// NULL when there is no memory for it.
struct picture *picture_create(struct window *window);
void picture_destroy(struct picture *picture);
struct wlr_ext_image_capture_source_v1 *picture_source(struct picture *picture);

#endif
