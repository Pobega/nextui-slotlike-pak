#define _GNU_SOURCE

#include <dlfcn.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static const char *DEFAULT_SIMPLE_MODE_PATH =
    "/mnt/SDCARD/.userdata/shared/enable-simple-mode";

typedef int (*access_fn)(const char *, int);

static const char *simple_mode_target_path(void) {
    const char *env_path = getenv("SLOTLIKE_SIMPLE_MODE_PATH");
    if (env_path != NULL && env_path[0] != '\0') {
        return env_path;
    }
    return DEFAULT_SIMPLE_MODE_PATH;
}

int access(const char *pathname, int mode) {
    static access_fn real_access = NULL;
    const char *volatile safe_path = pathname;

    const char *target = simple_mode_target_path();
    if (safe_path != NULL && strcmp(safe_path, target) == 0 &&
        (mode == F_OK || mode == R_OK)) {
        return 0;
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
