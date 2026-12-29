#include "NanoLogCpp17.h"
#include "common.h"
using namespace NanoLog::LogLevels;
int main(int c, char** v) { // compressed binary file; text needs a later decompression
  NanoLog::setLogFile(v[3]); NanoLog::preallocate(); NanoLog::setLogLevel(NOTICE);
  return bench("nanolog", c, v, [&](std::string_view m) { NANO_LOG(NOTICE, "%.*s", 256, m.data()); }, [&] { NanoLog::sync(); });
}
