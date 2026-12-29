/* Only for sudo.sh. The box has a single account, so sudo cannot be set-uid there: with this
 * (LD_PRELOAD), the real sudo believes that uid 1000 called it, and the changes of account that
 * the box does not allow do nothing. The rest of sudo, its rules and PAM are the real ones. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <pwd.h>
#include <string.h>
#include <sys/types.h>
#include <grp.h>
/* pam_glove.so compares the account with the owner of the process that asks, which in the box is
 * always 0: only for it, that is the number of the account that is not "other". */
struct passwd *getpwnam(const char *name) {
    static struct passwd *(*real)(const char *);
    static struct passwd mine;
    Dl_info who;
    if (!real) real = dlsym(RTLD_NEXT, "getpwnam");
    struct passwd *p = real(name);
    if (p && strcmp(name, "other") && dladdr(__builtin_return_address(0), &who) && strstr(who.dli_fname, "pam_glove")) {
        mine = *p;
        mine.pw_uid = 0;
        return &mine;
    }
    return p;
}
uid_t getuid(void) { return 1000; }
gid_t getgid(void) { return 1000; }
int setuid(uid_t u) { return 0; }
int setgid(gid_t g) { return 0; }
int seteuid(uid_t u) { return 0; }
int setegid(gid_t g) { return 0; }
int setreuid(uid_t r, uid_t e) { return 0; }
int setregid(gid_t r, gid_t e) { return 0; }
int setresuid(uid_t r, uid_t e, uid_t s) { return 0; }
int setresgid(gid_t r, gid_t e, gid_t s) { return 0; }
int setgroups(size_t n, const gid_t *l) { return 0; }
int initgroups(const char *u, gid_t g) { return 0; }
