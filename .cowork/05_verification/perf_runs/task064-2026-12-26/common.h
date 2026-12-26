// Shared protocol: lat <period_us> | thr <n>, one 256-byte message per call.
#pragma once
#include <algorithm>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <string_view>
#include <vector>
#include <fcntl.h>
#include <filesystem>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <linux/perf_event.h>
#include <atomic>
#include <thread>
#include <time.h>
#include <unistd.h>
using Clock = std::chrono::steady_clock;
inline uint64_t ns(Clock::duration d) { return std::chrono::duration_cast<std::chrono::nanoseconds>(d).count(); }
struct Payload {
  char b[256];
  Payload() { for (int i = 0; i < 256; i++) b[i] = 'a' + i % 26; }
  std::string_view next(uint64_t i) { for (int k = 7; k >= 0; k--) { b[k] = '0' + i % 10; i /= 10; } return {b, 256}; }
};
// fsync the log (a file, or a folder's files) and the folder that names it.
inline void durable(const std::string& path) {
  auto sync = [](const std::filesystem::path& p) { int f = open(p.c_str(), O_RDONLY); if (f < 0 || fsync(f)) { perror(p.c_str()); exit(9); } close(f); };
  if (std::filesystem::is_directory(path)) for (auto& e : std::filesystem::recursive_directory_iterator(path)) sync(e.path());
  sync(path); sync(std::filesystem::path(path).parent_path());
}
// ru_maxrss would start at the peak of the process that started this one.
inline long peak_mib() {
  FILE* f = fopen("/proc/self/status", "r"); char l[256]; long kib = 0;
  while (f && fgets(l, sizeof l, f)) if (sscanf(l, "VmHWM: %ld", &kib) == 1) break;
  if (f) fclose(f); return kib / 1024;
}
inline uint64_t cpu_ns(clockid_t c) { timespec t; clock_gettime(c, &t); return t.tv_sec * 1000000000ull + t.tv_nsec; }
// Cycles of this thread, kernel included; 0 where perf is not allowed.
inline uint64_t cycles() {
  static int f = [] { perf_event_attr a{}; a.size = sizeof a; a.type = PERF_TYPE_HARDWARE; a.config = PERF_COUNT_HW_CPU_CYCLES; return (int)syscall(SYS_perf_event_open, &a, 0, -1, -1, 0); }();
  uint64_t v = 0; return f >= 0 && read(f, &v, 8) == 8 ? v : 0;
}
// Every 100 ms, fdatasync the log from a thread of this process, so that its CPU counts.
struct Syncer {
  std::atomic<bool> stop{false}; std::thread t; int n = 0;
  Syncer(std::string path) : t([this, path] {
    pthread_setname_np(pthread_self(), "syncer");
    int f = -1;
    while (!stop) {
      if (f < 0) { if (std::filesystem::is_regular_file(path)) f = open(path.c_str(), O_RDONLY); else if (std::filesystem::is_directory(path)) for (auto& e : std::filesystem::directory_iterator(path)) if (e.path().extension() == ".mcap") f = open(e.path().c_str(), O_RDONLY); }
      if (f >= 0) { fdatasync(f); n++; }
      std::this_thread::sleep_for(std::chrono::milliseconds(100));
    }
    if (f >= 0) close(f); }) {}
  void end() { stop = true; if (t.joinable()) t.join(); }
};
// log(sv): one call. done(): return once every record is in the file.
template <class Log, class Done> int bench(const char* name, int argc, char** argv, Log log, Done done) {
  std::string mode = argv[1]; Payload p;
  for (uint64_t i = 0; i < 2000; i++) log(p.next(i)); // warm up, counted below
  if (mode == "pace") { // RATE records/s for 3 s, a burst every millisecond, as a control loop would; own_sync loggers sync themselves
    uint64_t rate = atoll(argv[2]), burst = rate / 1000, ticks = getenv("DUR_S") ? 1000 * atoll(getenv("DUR_S")) : 3000, burst_cpu = 0, burst_cycles = 0, burst_n = 0; cycles(); bool sync = !getenv("OWN_SYNC"); std::vector<uint64_t> v; v.reserve(ticks);
    std::this_thread::sleep_for(std::chrono::milliseconds(50)); Syncer* s = sync ? new Syncer(argv[3]) : nullptr;
    uint64_t p0 = cpu_ns(CLOCK_PROCESS_CPUTIME_ID), c0 = cpu_ns(CLOCK_THREAD_CPUTIME_ID), i = 0; timespec due; clock_gettime(CLOCK_MONOTONIC, &due);
    for (uint64_t k = 0; k < ticks; k++) {
      due.tv_nsec += 1000000; if (due.tv_nsec >= 1000000000) { due.tv_nsec -= 1000000000; due.tv_sec++; }
      clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &due, nullptr);
      // the cycles are read innermost, and summed over the time cost.py watches the other threads
      uint64_t c = cpu_ns(CLOCK_THREAD_CPUTIME_ID), y = cycles(); auto t = Clock::now(); for (uint64_t j = 0; j < burst; j++) log(p.next(i++)); auto e = Clock::now(); y = cycles() - y; c = cpu_ns(CLOCK_THREAD_CPUTIME_ID) - c;
      v.push_back(ns(e - t)); if (k >= 550 && k < ticks - 450) { burst_cpu += c; burst_cycles += y; burst_n += burst; }
    }
    uint64_t c1 = cpu_ns(CLOCK_THREAD_CPUTIME_ID); done(); if (s) s->end(); uint64_t p1 = cpu_ns(CLOCK_PROCESS_CPUTIME_ID); std::sort(v.begin(), v.end());
    printf("{\"logger\":\"%s\",\"mode\":\"pace\",\"rate\":%lu,\"n\":%lu,\"cpu_ns\":%lu,\"caller_ns\":%lu,\"burst_cpu_ns\":%lu,\"burst_cycles\":%lu,\"burst_n\":%lu,\"burst_p50\":%lu,\"burst_p99\":%lu,\"burst_max\":%lu,\"syncs\":%d,\"peak_mib\":%ld,\"records\":%lu}\n", name, rate, i, p1 - p0, c1 - c0, burst_cpu, burst_cycles, burst_n, v[ticks / 2], v[ticks * 99 / 100], v[ticks - 1], s ? s->n : -1, peak_mib(), i + 2000);
  } else if (mode == "lat") {
    uint64_t us = atoi(argv[2]), n = us >= 1000 ? 3000 : 200000; std::vector<uint64_t> v; v.reserve(n);
    auto due = Clock::now() + std::chrono::milliseconds(50);
    for (uint64_t i = 0; i < n; i++) {
      due += std::chrono::microseconds(us); while (Clock::now() < due) {}
      auto m = p.next(i); auto t = Clock::now(); log(m); v.push_back(ns(Clock::now() - t));
    }
    done(); std::sort(v.begin(), v.end());
    printf("{\"logger\":\"%s\",\"mode\":\"lat\",\"period_us\":%lu,\"n\":%lu,\"p50\":%lu,\"p99\":%lu,\"p999\":%lu,\"max\":%lu,\"records\":%lu}\n", name, us, n, v[n / 2], v[n * 99 / 100], v[n * 999 / 1000], v[n - 1], n + 2000);
  } else {
    uint64_t n = atoll(argv[2]); auto t = Clock::now();
    for (uint64_t i = 0; i < n; i++) log(p.next(i));
    auto a = Clock::now(); done(); auto b = Clock::now(); rusage u; getrusage(RUSAGE_SELF, &u); durable(argv[3]); auto s = Clock::now();
    printf("{\"logger\":\"%s\",\"mode\":\"thr\",\"n\":%lu,\"calls_s\":%.4f,\"file_s\":%.4f,\"durable_s\":%.4f,\"cpu_s\":%.2f,\"peak_mib\":%ld,\"records\":%lu}\n", name, n, ns(a - t) / 1e9, ns(b - t) / 1e9, ns(s - t) / 1e9, u.ru_utime.tv_sec + u.ru_stime.tv_sec + (u.ru_utime.tv_usec + u.ru_stime.tv_usec) / 1e6, peak_mib(), n + 2000);
  }
  return 0;
}
