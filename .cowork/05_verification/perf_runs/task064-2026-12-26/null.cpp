#include "common.h"
volatile char sink;
int main(int c, char** v) { return bench("null", c, v, [&](std::string_view m) { sink = m[0]; }, [&] {}); }
