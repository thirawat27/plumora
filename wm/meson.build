project(
	'plumora-wm',
	'c',
	version: '1.0.0-alpha.0',
	license: 'GPL-3.0-only',
	meson_version: '>=1.3',
	default_options: ['c_std=c11', 'warning_level=2', 'werror=true', 'buildtype=debugoptimized'],
)

add_project_arguments(
	'-D_POSIX_C_SOURCE=200809L',
	'-DWLR_USE_UNSTABLE',
	'-Wno-unused-parameter',
	'-Wundef',
	'-Wshadow',
	'-Wstrict-prototypes',
	'-Wmissing-prototypes',
	language: 'c',
)

wayland_server = dependency('wayland-server', version: '>=1.24')
wayland_client = dependency('wayland-client', version: '>=1.24')
wlroots = dependency('wlroots-0.20', version: ['>=0.20.3', '<0.21'])
xkbcommon = dependency('xkbcommon')

wm = executable(
	'plumora-wm',
	'src/keyboard.c',
	'src/main.c',
	'src/screen.c',
	dependencies: [wayland_server, wlroots, xkbcommon],
	install: true,
	install_dir: get_option('libexecdir') / 'plumora',
)

test(
	'start',
	executable('test-start', 'tests/start.c', dependencies: wayland_client),
	args: wm,
	timeout: 30,
)
