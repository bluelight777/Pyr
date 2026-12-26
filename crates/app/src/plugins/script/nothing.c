// What the C library would ask the system for, answered in here: the module asks for nothing from outside.
#include <stdint.h>
#include <string.h>
#include <time.h>
extern int64_t runner_now;
extern int64_t runner_zones[][2];
extern int32_t runner_zones_n;
// What time of day it is on the PC: the engine asks how far ahead of UTC it is at a time (tm_gmtoff), and nothing else. Pyr says
// with every call: from when on (seconds), and how many minutes.
struct tm *localtime_r(const time_t *t, struct tm *out) {
    int64_t ahead = runner_zones_n > 0 ? runner_zones[0][1] : 0;
    for (int32_t i = 0; i < runner_zones_n && runner_zones[i][0] <= (int64_t)*t; i++) ahead = runner_zones[i][1];
    memset(out, 0, sizeof *out);
    out->tm_gmtoff = (long)(ahead * 60);
    return out;
}
#define IN(name) __imported_wasi_snapshot_preview1_##name
#define NOSYS 52
int32_t IN(clock_time_get)(int32_t id, int64_t precision, int32_t out) { (void)id; (void)precision; *(int64_t *)(uintptr_t)out = runner_now; return 0; }
int32_t IN(clock_res_get)(int32_t id, int32_t out) { (void)id; *(int64_t *)(uintptr_t)out = 1000000; return 0; }
int32_t IN(fd_write)(int32_t fd, int32_t v, int32_t n, int32_t out) { (void)fd; (void)v; (void)n; (void)out; return NOSYS; }
int32_t IN(fd_read)(int32_t fd, int32_t v, int32_t n, int32_t out) { (void)fd; (void)v; (void)n; (void)out; return NOSYS; }
int32_t IN(fd_close)(int32_t fd) { (void)fd; return NOSYS; }
int32_t IN(fd_seek)(int32_t fd, int64_t to, int32_t how, int32_t out) { (void)fd; (void)to; (void)how; (void)out; return NOSYS; }
int32_t IN(fd_fdstat_get)(int32_t fd, int32_t out) { (void)fd; (void)out; return NOSYS; }
int32_t IN(fd_fdstat_set_flags)(int32_t fd, int32_t f) { (void)fd; (void)f; return NOSYS; }
int32_t IN(fd_prestat_get)(int32_t fd, int32_t out) { (void)fd; (void)out; return 8; }
int32_t IN(fd_prestat_dir_name)(int32_t fd, int32_t p, int32_t n) { (void)fd; (void)p; (void)n; return 8; }
int32_t IN(environ_get)(int32_t a, int32_t b) { (void)a; (void)b; return 0; }
int32_t IN(environ_sizes_get)(int32_t a, int32_t b) { *(int32_t *)(uintptr_t)a = 0; *(int32_t *)(uintptr_t)b = 0; return 0; }
// (The engine shakes its tables with these; what a plugin draws comes from Pyr with every call, prelude.js.)
int32_t IN(random_get)(int32_t p, int32_t n) {
    static uint64_t x = 0x9e3779b97f4a7c15u;
    x ^= (uint64_t)runner_now;
    for (int32_t i = 0; i < n; i++) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; ((uint8_t *)(uintptr_t)p)[i] = (uint8_t)(x >> 24); }
    return 0;
}
int32_t IN(sched_yield)(void) { return 0; }
int close(int fd) { (void)fd; return -1; }
_Noreturn void IN(proc_exit)(int32_t code) { (void)code; __builtin_trap(); }
