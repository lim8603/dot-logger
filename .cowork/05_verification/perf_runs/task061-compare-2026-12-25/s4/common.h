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
// log(sv): one call. done(): return once every record is in the file.
template <class Log, class Done> int bench(const char* name, int argc, char** argv, Log log, Done done) {
  std::string mode = argv[1]; Payload p;
  for (uint64_t i = 0; i < 2000; i++) log(p.next(i)); // warm up, counted below
  if (mode == "lat") {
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
