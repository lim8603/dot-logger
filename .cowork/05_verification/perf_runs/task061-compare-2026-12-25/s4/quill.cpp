#include "quill/Backend.h"
#include "quill/Frontend.h"
#include "quill/LogMacros.h"
#include "quill/Logger.h"
#include "quill/sinks/FileSink.h"
#include "common.h"
int main(int c, char** v) {
  quill::Backend::start(quill::BackendOptions{});
  auto sink = quill::Frontend::create_or_get_sink<quill::FileSink>(v[3], [] { quill::FileSinkConfig f; f.set_open_mode('w'); return f; }(), quill::FileEventNotifier{});
  quill::Logger* l = quill::Frontend::create_or_get_logger("root", std::move(sink));
  return bench("quill", c, v, [&](std::string_view m) { LOG_INFO(l, "{}", m); }, [&] { l->flush_log(); });
}
