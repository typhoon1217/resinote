// crates/ios
#pragma once
#include <stdbool.h>
#include <stdint.h>

typedef struct {
    const void *context;
    int32_t (*cookies)(const void *context, char **found);
    void (*notify)(const void *context, const char *title, const char *body);
    bool (*go)(const void *context);
    const char *locale;
} ResinoteHost;

void resinote_work(const char *dir, const ResinoteHost *host, uint32_t seconds);
char *resinote_login(const char *pasted, bool all);
char *resinote_read(const char *dir);
bool resinote_write(const char *dir, const char *config);
char *resinote_words(const char *locale);
void resinote_free(char *s);
