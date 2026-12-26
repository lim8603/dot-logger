// tick.c: busy for the first 400 us of every millisecond, begun `phase` us after it, for 1.5 s; prints its real CPU use
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
static long long now(clockid_t c){struct timespec t;clock_gettime(c,&t);return t.tv_sec*1000000000LL+t.tv_nsec;}
int main(int n,char**a){long long p=atoi(a[1])*1000LL,t=(now(CLOCK_MONOTONIC)/1000000+2)*1000000+p,c=now(CLOCK_PROCESS_CPUTIME_ID),b=t;
for(int i=0;i<1500;i++,t+=1000000){struct timespec w={t/1000000000,t%1000000000};clock_nanosleep(CLOCK_MONOTONIC,TIMER_ABSTIME,&w,0);while(now(CLOCK_MONOTONIC)<t+400000);}
printf("%.2f",(now(CLOCK_PROCESS_CPUTIME_ID)-c)/1.5e9);}
