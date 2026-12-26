// LD_PRELOAD: one sync of the logger, the first after STALL_AT_MS, takes STALL_MS longer, as a disk that stops for a moment.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <time.h>
#include <string.h>
#include <sys/prctl.h>
static atomic_int done; static double t0; static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1e3+t.tv_nsec/1e6;}
__attribute__((constructor)) static void i(void){t0=now();}
static void stall(void){char n[16];prctl(PR_GET_NAME,n);if(!strcmp(n,"dot-logger-del"))return;const char*a=getenv("STALL_AT_MS"),*m=getenv("STALL_MS");if(!a||!m||now()-t0<atof(a)||atomic_exchange(&done,1))return;double w=atof(m);struct timespec t={(long)(w/1e3),(long)((w-1e3*(long)(w/1e3))*1e6)};nanosleep(&t,0);}
int fsync(int f){static int(*r)(int);if(!r)r=dlsym(RTLD_NEXT,"fsync");stall();return r(f);}
int fdatasync(int f){static int(*r)(int);if(!r)r=dlsym(RTLD_NEXT,"fdatasync");stall();return r(f);}
