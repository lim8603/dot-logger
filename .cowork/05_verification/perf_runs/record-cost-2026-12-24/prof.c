// One-off research sampler for x86-64 Linux: LD_PRELOAD, one CPU timer (1 ms)
// per thread, frame-pointer stacks. Needs no privileges. Not product code.
//   gcc -O2 -shared -fPIC -o prof.so prof.c -ldl
//   LD_PRELOAD=./prof.so PROF_OUT=/tmp/x.prof <harness from mk.sh> ...
// writes /tmp/x.prof.<pid> (memory map) and .bin (samples) for sym.py.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <time.h>
#include <ucontext.h>
#include <unistd.h>
#include <stdint.h>
#include <fcntl.h>
#include <sys/mman.h>
#define N 400000
#define D 24
struct s { char name[16]; uint16_t n; uint64_t pc[D]; };
static struct s *buf; static volatile int cnt;
static void h(int g, siginfo_t *i, void *u) {
  int e = __atomic_fetch_add(&cnt, 1, __ATOMIC_RELAXED); if (e >= N) return;
  struct s *r = &buf[e]; ucontext_t *c = u; prctl(PR_GET_NAME, r->name);
  uint64_t sp = c->uc_mcontext.gregs[REG_RSP], bp = c->uc_mcontext.gregs[REG_RBP];
  r->pc[0] = c->uc_mcontext.gregs[REG_RIP]; r->pc[1] = *(uint64_t *)sp; int n = 2; // slot 1: raw word at rsp (leaf caller guess)
  uint64_t lo = sp;
  while (n < D && bp > lo && bp < sp + (1 << 20) && !(bp & 7)) { uint64_t *f = (uint64_t *)bp; r->pc[n++] = f[1]; lo = bp; bp = f[0]; }
  r->n = n;
}
static void arm(void) {
  struct sigevent ev = {0}; ev.sigev_notify = SIGEV_THREAD_ID; ev.sigev_signo = SIGPROF; ev._sigev_un._tid = syscall(SYS_gettid);
  timer_t t; if (timer_create(CLOCK_THREAD_CPUTIME_ID, &ev, &t)) return;
  struct itimerspec it = {{0, 997000}, {0, 997000}}; timer_settime(t, 0, &it, 0);
}
struct a { void *(*f)(void *); void *x; };
static void *tr(void *p) { struct a a = *(struct a *)p; free(p); arm(); return a.f(a.x); }
int pthread_create(pthread_t *t, const pthread_attr_t *at, void *(*f)(void *), void *x) {
  static int (*real)(pthread_t *, const pthread_attr_t *, void *(*)(void *), void *);
  if (!real) real = dlsym(RTLD_NEXT, "pthread_create");
  if (!buf) return real(t, at, f, x);
  struct a *a = malloc(sizeof *a); if (!a) return real(t, at, f, x); a->f = f; a->x = x; return real(t, at, tr, a);
}
__attribute__((constructor)) static void init(void) {
  const char *out = getenv("PROF_OUT"); if (!out) return;
  char nm[512], l[4096]; size_t z = (size_t)N * sizeof *buf;
  if (snprintf(nm, sizeof nm - 4, "%s.%d", out, getpid()) >= (int)sizeof nm - 4) return;
  FILE *o = fopen(nm, "w"), *m = fopen("/proc/self/maps", "r");
  if (!o || !m) { perror("prof: map file"); return; }
  while (fgets(l, sizeof l, m)) if (strstr(l, "/")) fprintf(o, "M %s", l);
  fclose(m); fclose(o); strcat(nm, ".bin");
  int fd = open(nm, O_RDWR | O_CREAT | O_TRUNC, 0644);
  if (fd < 0 || ftruncate(fd, z)) { perror("prof: sample file"); return; }
  void *p = mmap(0, z, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0); close(fd);
  if (p == MAP_FAILED) { perror("prof: mmap"); return; }
  buf = p; struct sigaction s = {0}; s.sa_sigaction = h; s.sa_flags = SA_SIGINFO | SA_RESTART;
  sigaction(SIGPROF, &s, 0); arm();
}
