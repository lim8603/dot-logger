// idle: the loop of `rsbench lat 11` without a logger: how long the clock alone takes at worst. Prints ns as JSON.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
static long now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1000000000L + t.tv_nsec; }
static int cmp(const void *a, const void *b) { long x = *(long *)a, y = *(long *)b; return (x > y) - (x < y); }
int main(void) {
    enum { N = 200000 }; long *v = malloc(N * sizeof *v), due = now() + 50000000;
    for (int i = 0; i < N; i++) { due += 11000; while (now() < due) {} long t = now(); for (int k = 0; k < 8; k++) now(); v[i] = now() - t; }
    qsort(v, N, sizeof *v, cmp);
    printf("{\"p50\":%ld,\"p99\":%ld,\"p999\":%ld,\"max\":%ld,\"records\":0,\"retries\":0}\n", v[N / 2], v[N * 99L / 100], v[N * 999L / 1000], v[N - 1]);
}
