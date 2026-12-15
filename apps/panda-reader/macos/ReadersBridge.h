#ifndef READERS_BRIDGE_H
#define READERS_BRIDGE_H

#include <stdbool.h>

char * _Nonnull readers_native_request(const char * _Nonnull request);
char * _Nonnull readers_native_localize(const char * _Nonnull language, const char * _Nonnull text, bool is_error);
void readers_native_free(char * _Nonnull response);

#endif
