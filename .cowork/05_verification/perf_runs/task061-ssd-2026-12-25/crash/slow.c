#define _GNU_SOURCE
#include <dlfcn.h>
#include <unistd.h>
int fsync(int fd){static int(*r)(int);if(!r)r=dlsym(RTLD_NEXT,"fsync");usleep(400000);return r(fd);}
