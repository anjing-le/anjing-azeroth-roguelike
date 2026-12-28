// iOS has no command interpreter. Lua 5.1 unconditionally compiles os.execute,
// and LUA_USE_POSIX enables io.popen. Report ENOSYS even if an addon calls them.
#pragma once
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>

static inline int azs_no_shell(const char *command) {
    if (!command) return 0;
    errno = ENOSYS;
    return -1;
}
#define system(cmd) azs_no_shell(cmd)
#define popen(cmd, mode) (errno = ENOSYS, (FILE *)0)
#define pclose(stream) (errno = ENOSYS, -1)
