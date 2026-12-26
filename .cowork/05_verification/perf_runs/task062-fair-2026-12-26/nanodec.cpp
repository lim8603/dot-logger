#include "NanoLogCpp17.h"
#include "Log.h"
int main(int, char** v) { NanoLogInternal::Log::Decoder d; if (!d.open(v[1])) return 1; d.decompressTo(stdout); }
