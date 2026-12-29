#include "spdlog/spdlog.h"
#include "spdlog/async.h"
#include "spdlog/sinks/basic_file_sink.h"
#include "common.h"
int main(int c, char** v) { // async, default queue of 8192, block when full (the default)
  spdlog::init_thread_pool(8192, 1);
  auto l = spdlog::basic_logger_mt<spdlog::async_factory>("root", v[3], true);
  return bench("spdlog", c, v, [&](std::string_view m) { l->info("{}", m); }, [&] { l.reset(); spdlog::shutdown(); });
}
