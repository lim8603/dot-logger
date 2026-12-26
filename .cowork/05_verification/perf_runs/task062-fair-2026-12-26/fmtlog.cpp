#define FMTLOG_BLOCK 1
#define FMTLOG_HEADER_ONLY
#define FMT_HEADER_ONLY
#include "fmtlog.h"
#include "common.h"
int main(int c, char** v) {
  fmtlog::setLogFile(v[3], true); fmtlog::preallocate(); fmtlog::startPollingThread(std::string(v[1]) == "pace" ? 1000000 : 1);
  return bench("fmtlog", c, v, [&](std::string_view m) { logi("{}", m); }, [&] { fmtlog::stopPollingThread(); fmtlog::poll(true); fmtlog::closeLogFile(); });
}
