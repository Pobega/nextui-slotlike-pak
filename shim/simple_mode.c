#define _GNU_SOURCE

#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/input.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static const char *DEFAULT_SIMPLE_MODE_PATH =
    "/mnt/SDCARD/.userdata/shared/enable-simple-mode";
static const char *MINARCH_BIND_SAVE_QUIT = "bind Save & Quit = MENU+START\n";

enum {
    MAX_CFG_BYTES = 262144,
    MAX_TRACKED_FDS = 128,

    H700_CODE_START = 311,
    H700_CODE_MENU = 312,
    H700_CODE_MINUS = 114,
    H700_CODE_PLUS = 115,

    SDL_EVENT_SIZE = 56,
    SDL_JOYBUTTONDOWN = 0x603,
    SDL_JOYBUTTONUP = 0x604,
    JOY_START = 7,
    JOY_MENU = 8,
    TG5040_JOY_MINUS = 13,
    TG5040_JOY_PLUS = 14,
    TG5040_JOY_MENU_ALT = 15,
    DEFAULT_JOY_MINUS = 15,
    DEFAULT_JOY_PLUS = 16,
};

typedef struct {
    uint32_t type;
    uint32_t timestamp;
    int32_t which;
    uint8_t button;
    uint8_t state;
    uint8_t padding1;
    uint8_t padding2;
} SdlJoyButtonEvent;

typedef int (*access_fn)(const char *, int);
typedef FILE *(*fopen_fn)(const char *, const char *);
typedef int (*open_fn)(const char *, int, ...);
typedef int (*close_fn)(int);
typedef ssize_t (*read_fn)(int, void *, size_t);
typedef int (*sdl_poll_event_fn)(void *);

static int tracked_fds[MAX_TRACKED_FDS];

static int ev_menu_held = 0;
static int ev_menu_forwarded = 0;
static struct input_event ev_menu_down_ev;
static int ev_pending_valid = 0;
static struct input_event ev_pending_ev;

static int sdl_menu_held = 0;
static int sdl_menu_forwarded = 0;
static unsigned char sdl_menu_down_raw[SDL_EVENT_SIZE];
static int sdl_pending_valid = 0;
static unsigned char sdl_pending_raw[SDL_EVENT_SIZE];

static const char *simple_mode_target_path(void) {
    const char *env_path = getenv("SLOTLIKE_SIMPLE_MODE_PATH");
    if (env_path != NULL && env_path[0] != '\0') {
        return env_path;
    }
    return DEFAULT_SIMPLE_MODE_PATH;
}

static int ends_with(const char *str, const char *suffix) {
    size_t str_len = strlen(str);
    size_t suffix_len = strlen(suffix);
    if (str_len < suffix_len) {
        return 0;
    }
    return strcmp(str + str_len - suffix_len, suffix) == 0;
}

static int starts_with(const char *str, const char *prefix) {
    return strncmp(str, prefix, strlen(prefix)) == 0;
}

static int is_minarch_cfg_path(const char *path) {
    const char *env_cfg = getenv("SLOTLIKE_TEST_CFG_PATH");
    if (env_cfg != NULL && env_cfg[0] != '\0' && strcmp(path, env_cfg) == 0) {
        return 1;
    }
    if (!ends_with(path, ".cfg")) {
        return 0;
    }
    if (strstr(path, "/minarch/") != NULL || ends_with(path, "/minarch.cfg") ||
        ends_with(path, "/default.cfg")) {
        return 1;
    }
    const char *slash = strrchr(path, '/');
    const char *base = (slash != NULL) ? (slash + 1) : path;
    return starts_with(base, "minarch-") || starts_with(base, "default-");
}

static int is_tracked_evdev_path(const char *path) {
    if (path == NULL) {
        return 0;
    }
    const char *env_evdev = getenv("SLOTLIKE_TEST_EVDEV_PATH");
    if (env_evdev != NULL && env_evdev[0] != '\0' && strcmp(path, env_evdev) == 0) {
        return 1;
    }
    return starts_with(path, "/dev/input/event");
}

static int is_h700_chord_code(uint16_t code) {
    return code == H700_CODE_START || code == H700_CODE_PLUS || code == H700_CODE_MINUS;
}

static int is_tg5040_platform(void) {
    const char *plat = getenv("PLATFORM");
    return plat != NULL && strcmp(plat, "tg5040") == 0;
}

static int is_sdl_menu_button(uint8_t button) {
    if (button == JOY_MENU) {
        return 1;
    }
    return is_tg5040_platform() && button == TG5040_JOY_MENU_ALT;
}

static int is_sdl_chord_button(uint8_t button) {
    if (button == JOY_START) {
        return 1;
    }
    if (is_tg5040_platform()) {
        return button == TG5040_JOY_MINUS || button == TG5040_JOY_PLUS;
    }
    return button == DEFAULT_JOY_MINUS || button == DEFAULT_JOY_PLUS;
}

static int env_flag_enabled(const char *name) {
    const char *val = getenv(name);
    return val != NULL && strcmp(val, "1") == 0;
}

int access(const char *pathname, int mode) {
    static access_fn real_access = NULL;
    const char *volatile safe_path = pathname;

    if (env_flag_enabled("SLOTLIKE_SIMPLE_MODE")) {
        const char *target = simple_mode_target_path();
        if (safe_path != NULL && strcmp(safe_path, target) == 0 &&
            (mode == F_OK || mode == R_OK)) {
            return 0;
        }
    }

    if (real_access == NULL) {
        real_access = (access_fn)dlsym(RTLD_NEXT, "access");
    }
    if (real_access == NULL) {
        errno = ENOSYS;
        return -1;
    }
    return real_access(pathname, mode);
}

static FILE *prepend_bind_to_stream(FILE *real) {
    char *buf = malloc((size_t)MAX_CFG_BYTES);
    if (buf == NULL) {
        return real;
    }

    size_t used = 0;
    while (used < (size_t)MAX_CFG_BYTES) {
        size_t chunk = fread(buf + used, 1, (size_t)MAX_CFG_BYTES - used, real);
        if (chunk == 0) {
            break;
        }
        used += chunk;
    }

    if (ferror(real) || (used == (size_t)MAX_CFG_BYTES && fgetc(real) != EOF)) {
        free(buf);
        rewind(real);
        return real;
    }

    size_t prefix_len = strlen(MINARCH_BIND_SAVE_QUIT);
    size_t total_len = prefix_len + used;
    FILE *mem = fmemopen(NULL, total_len + 1, "w+");
    if (mem == NULL) {
        free(buf);
        rewind(real);
        return real;
    }

    int write_ok = fwrite(MINARCH_BIND_SAVE_QUIT, 1, prefix_len, mem) == prefix_len &&
                   (used == 0 || fwrite(buf, 1, used, mem) == used);
    free(buf);
    if (!write_ok) {
        fclose(mem);
        rewind(real);
        return real;
    }

    rewind(mem);
    fclose(real);
    return mem;
}

FILE *fopen(const char *path, const char *mode) {
    static fopen_fn real_fopen = NULL;
    if (real_fopen == NULL) {
        real_fopen = (fopen_fn)dlsym(RTLD_NEXT, "fopen");
    }
    if (real_fopen == NULL) {
        errno = ENOSYS;
        return NULL;
    }

    FILE *real = real_fopen(path, mode);
    if (real == NULL) {
        return NULL;
    }

    if (env_flag_enabled("SLOTLIKE_DISABLE_MENUS") && path != NULL && mode != NULL &&
        mode[0] == 'r' && is_minarch_cfg_path(path)) {
        return prepend_bind_to_stream(real);
    }
    return real;
}

static int open_needs_mode(int flags) {
    if ((flags & O_CREAT) != 0) {
        return 1;
    }
#ifdef O_TMPFILE
    if ((flags & O_TMPFILE) == O_TMPFILE) {
        return 1;
    }
#endif
    return 0;
}

static int open_with_tracking(open_fn real_open, const char *pathname, int flags, mode_t mode,
                              int has_mode) {
    int fd = has_mode ? real_open(pathname, flags, mode) : real_open(pathname, flags);
    if (fd >= 0 && fd < MAX_TRACKED_FDS && is_tracked_evdev_path(pathname)) {
        tracked_fds[fd] = 1;
    }
    return fd;
}

int open(const char *pathname, int flags, ...) {
    static open_fn real_open = NULL;
    if (real_open == NULL) {
        real_open = (open_fn)dlsym(RTLD_NEXT, "open");
    }
    if (real_open == NULL) {
        errno = ENOSYS;
        return -1;
    }

    mode_t mode = 0;
    int has_mode = open_needs_mode(flags);
    if (has_mode) {
        va_list ap;
        va_start(ap, flags);
        mode = va_arg(ap, mode_t);
        va_end(ap);
    }
    return open_with_tracking(real_open, pathname, flags, mode, has_mode);
}

int open64(const char *pathname, int flags, ...) {
    static open_fn real_open64 = NULL;
    if (real_open64 == NULL) {
        real_open64 = (open_fn)dlsym(RTLD_NEXT, "open64");
    }
    if (real_open64 == NULL) {
        errno = ENOSYS;
        return -1;
    }

    mode_t mode = 0;
    int has_mode = open_needs_mode(flags);
    if (has_mode) {
        va_list ap;
        va_start(ap, flags);
        mode = va_arg(ap, mode_t);
        va_end(ap);
    }
    return open_with_tracking(real_open64, pathname, flags, mode, has_mode);
}

int close(int fd) {
    static close_fn real_close = NULL;
    if (real_close == NULL) {
        real_close = (close_fn)dlsym(RTLD_NEXT, "close");
    }
    if (real_close == NULL) {
        errno = ENOSYS;
        return -1;
    }

    if (fd >= 0 && fd < MAX_TRACKED_FDS) {
        tracked_fds[fd] = 0;
    }
    return real_close(fd);
}

ssize_t read(int fd, void *buf, size_t count) {
    static read_fn real_read = NULL;
    if (real_read == NULL) {
        real_read = (read_fn)dlsym(RTLD_NEXT, "read");
    }
    if (real_read == NULL) {
        errno = ENOSYS;
        return -1;
    }

    if (fd < 0 || fd >= MAX_TRACKED_FDS || !tracked_fds[fd] ||
        !env_flag_enabled("SLOTLIKE_DISABLE_MENUS") || count != sizeof(struct input_event) ||
        buf == NULL) {
        return real_read(fd, buf, count);
    }

    if (ev_pending_valid) {
        memcpy(buf, &ev_pending_ev, sizeof(ev_pending_ev));
        ev_pending_valid = 0;
        return (ssize_t)sizeof(struct input_event);
    }

    for (;;) {
        struct input_event ev;
        ssize_t n = real_read(fd, &ev, sizeof(ev));
        if (n != (ssize_t)sizeof(ev)) {
            return n;
        }

        if (ev.type == EV_KEY && ev.code == H700_CODE_MENU) {
            if (ev.value == 1) {
                ev_menu_held = 1;
                ev_menu_forwarded = 0;
                ev_menu_down_ev = ev;
                continue;
            }
            if (ev.value == 0) {
                if (ev_menu_forwarded) {
                    ev_menu_held = 0;
                    ev_menu_forwarded = 0;
                    memcpy(buf, &ev, sizeof(ev));
                    return (ssize_t)sizeof(ev);
                }
                ev_menu_held = 0;
                continue;
            }
            if (ev.value == 2 && !ev_menu_forwarded) {
                continue;
            }
        }

        if (ev.type == EV_KEY && ev.value == 1 && ev_menu_held && !ev_menu_forwarded &&
            is_h700_chord_code(ev.code)) {
            ev_menu_forwarded = 1;
            ev_pending_ev = ev;
            ev_pending_valid = 1;
            memcpy(buf, &ev_menu_down_ev, sizeof(ev_menu_down_ev));
            return (ssize_t)sizeof(ev_menu_down_ev);
        }

        memcpy(buf, &ev, sizeof(ev));
        return (ssize_t)sizeof(ev);
    }
}

int SDL_PollEvent(void *event) {
    static sdl_poll_event_fn real_poll_event = NULL;
    if (real_poll_event == NULL) {
        real_poll_event = (sdl_poll_event_fn)dlsym(RTLD_NEXT, "SDL_PollEvent");
    }
    if (real_poll_event == NULL) {
        return 0;
    }
    if (event == NULL || !env_flag_enabled("SLOTLIKE_DISABLE_MENUS")) {
        return real_poll_event(event);
    }

    if (sdl_pending_valid) {
        memcpy(event, sdl_pending_raw, SDL_EVENT_SIZE);
        sdl_pending_valid = 0;
        return 1;
    }

    for (;;) {
        int rc = real_poll_event(event);
        if (rc <= 0) {
            return rc;
        }

        SdlJoyButtonEvent jb;
        memcpy(&jb, event, sizeof(jb));

        if (jb.type == SDL_JOYBUTTONDOWN && is_sdl_menu_button(jb.button)) {
            sdl_menu_held = 1;
            sdl_menu_forwarded = 0;
            memcpy(sdl_menu_down_raw, event, SDL_EVENT_SIZE);
            continue;
        }

        if (jb.type == SDL_JOYBUTTONUP && is_sdl_menu_button(jb.button)) {
            if (sdl_menu_forwarded) {
                sdl_menu_held = 0;
                sdl_menu_forwarded = 0;
                return 1;
            }
            sdl_menu_held = 0;
            continue;
        }

        if (jb.type == SDL_JOYBUTTONDOWN && sdl_menu_held && !sdl_menu_forwarded &&
            is_sdl_chord_button(jb.button)) {
            sdl_menu_forwarded = 1;
            memcpy(sdl_pending_raw, event, SDL_EVENT_SIZE);
            sdl_pending_valid = 1;
            memcpy(event, sdl_menu_down_raw, SDL_EVENT_SIZE);
            return 1;
        }

        return 1;
    }
}
