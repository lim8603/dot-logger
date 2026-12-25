// LD_PRELOAD: wall and CPU time of file calls per thread, while env IOT=path. gcc -O2 -shared -fPIC -o iot.so iot.c -ldl
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/statvfs.h>
#include <sys/types.h>
#include <time.h>
#include <unistd.h>
#include <stdatomic.h>
#include <pthread.h>
#include <semaphore.h>
#define K 8
static const char *nm[K] = {"write", "fsync", "fdatasync", "close", "rename", "unlink", "open", "statvfs"};
struct st { char th[16]; atomic_int used; long n[K], wall[K], cpu[K], max[K], bytes, over1ms[K]; long hist[20]; };
static struct st tab[64]; static __thread struct st *me;
static long now(int c) { struct timespec t; clock_gettime(c, &t); return t.tv_sec * 1000000000L + t.tv_nsec; }
static struct st *self(void) { if (!me) for (int i = 0; i < 64; i++) { int z = 0; if (atomic_compare_exchange_strong(&tab[i].used, &z, 1)) { me = &tab[i]; break; } } prctl(PR_GET_NAME, me->th); return me; }
static void add(int k, long w, long c) { struct st *s = self(); s->n[k]++; s->wall[k] += w; s->cpu[k] += c; if (w > s->max[k]) s->max[k] = w; if (w > 1000000) s->over1ms[k]++; }
#define T(k, call) long w = now(CLOCK_MONOTONIC), c = now(CLOCK_THREAD_CPUTIME_ID); __auto_type r = call; add(k, now(CLOCK_MONOTONIC) - w, now(CLOCK_THREAD_CPUTIME_ID) - c); return r
#define R(name) static __typeof__(&name) f; if (!f) f = dlsym(RTLD_NEXT, #name)
static atomic_int efd = -1; static atomic_long ebytes; static pthread_once_t eonce = PTHREAD_ONCE_INIT; static pthread_mutex_t em = PTHREAD_MUTEX_INITIALIZER; static int emode = -1; static long estep;
static int (*efs)(int); static int (*ecl)(int);
static void *early(void *x) { prctl(PR_SET_NAME, "syncer"); for (;;) { if (atomic_load(&ebytes) < estep) { usleep(200); continue; } pthread_mutex_lock(&em); int fd = efd >= 0 ? dup(efd) : -1; pthread_mutex_unlock(&em); atomic_store(&ebytes, 0); if (fd < 0) continue; long w = now(CLOCK_MONOTONIC), c = now(CLOCK_THREAD_CPUTIME_ID); efs(fd); add(1, now(CLOCK_MONOTONIC) - w, now(CLOCK_THREAD_CPUTIME_ID) - c); ecl(fd); } return x; }
static void ego(void) { efs = dlsym(RTLD_NEXT, "fsync"); ecl = dlsym(RTLD_NEXT, "close"); pthread_t t; pthread_create(&t, 0, early, 0); }
static void note(int fd, size_t n) { if (emode < 0) { const char *e = getenv("EARLY"); emode = e != 0; estep = e ? atol(e) : 0; } if (!emode || n < 1024) return; pthread_once(&eonce, ego); efd = fd; atomic_fetch_add(&ebytes, n); }
ssize_t write(int fd, const void *b, size_t n) { R(write); self()->bytes += n; if (!strncmp(self()->th, "dot-logger-io", 13)) note(fd, n); T(0, f(fd, b, n)); }
// SYNCMODE=skip: no fsync at all (upper bound). SYNCMODE=other: a second thread does it, the caller does not wait.
static int q[4096]; static atomic_uint qh, qt; static sem_t qs; static pthread_once_t once = PTHREAD_ONCE_INIT; static int (*rf)(int); static int (*rc)(int);
static void *syncer(void *x) { prctl(PR_SET_NAME, "syncer"); for (;;) { sem_wait(&qs); int fd = q[atomic_fetch_add(&qt, 1) % 4096]; long w = now(CLOCK_MONOTONIC), c = now(CLOCK_THREAD_CPUTIME_ID); rf(fd); add(1, now(CLOCK_MONOTONIC) - w, now(CLOCK_THREAD_CPUTIME_ID) - c); rc(fd); } return x; }
static void go(void) { rf = dlsym(RTLD_NEXT, "fsync"); rc = dlsym(RTLD_NEXT, "close"); sem_init(&qs, 0, 0); pthread_t t; pthread_create(&t, 0, syncer, 0); }
int fsync(int fd) { R(fsync); static int m = -1; if (m < 0) { const char *e = getenv("SYNCMODE"); m = !e ? 0 : *e == 's' ? 1 : 2; }
  if (m == 1) return 0; if (m == 2) { pthread_once(&once, go); q[atomic_fetch_add(&qh, 1) % 4096] = dup(fd); sem_post(&qs); return 0; } T(1, f(fd)); }
int fdatasync(int fd) { R(fdatasync); T(2, f(fd)); }
int close(int fd) { R(close); if (emode > 0 && fd == efd) { pthread_mutex_lock(&em); efd = -1; pthread_mutex_unlock(&em); } T(3, f(fd)); }
int rename(const char *a, const char *b) { R(rename); T(4, f(a, b)); }
int unlink(const char *a) { R(unlink); T(5, f(a)); }
static void out(void) __attribute__((destructor));
static void out(void) { const char *p = getenv("IOT"); FILE *o = p ? fopen(p, "w") : 0; if (!o) return;
  for (int i = 0; i < 64; i++) { struct st *s = &tab[i]; if (!s->used) continue; for (int k = 0; k < K; k++) if (s->n[k]) fprintf(o, "%s %s n %ld wall_ms %.1f cpu_ms %.1f max_ms %.2f over1ms %ld bytes %ld\n", s->th, nm[k], s->n[k], s->wall[k] / 1e6, s->cpu[k] / 1e6, s->max[k] / 1e6, s->over1ms[k], k ? 0 : s->bytes); } }
