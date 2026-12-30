// Byte-array helpers the JNI shims share.
#pragma once
#include <jni.h>
#include <stdlib.h>
#include <string.h>
#include "tom_core.h"

// ── helpers ───────────────────────────────────────────────────────────────────────────────────────────
// A malloc'd, NUL-terminated copy of a byte array (NULL for a null array).
static inline char *cstr(JNIEnv *env, jbyteArray a) {
    if (!a) return NULL;
    jsize n = (*env)->GetArrayLength(env, a);
    char *s = malloc((size_t)n + 1);
    if (!s) return NULL;
    (*env)->GetByteArrayRegion(env, a, 0, n, (jbyte *)s);
    s[n] = 0;
    return s;
}
static inline jbyteArray bytes(JNIEnv *env, const void *p, size_t n) {
    jbyteArray a = (*env)->NewByteArray(env, (jsize)n);
    if (a && n) (*env)->SetByteArrayRegion(env, a, 0, (jsize)n, (const jbyte *)p);
    return a;
}
// Takes ownership of a core string.
static inline jbyteArray take(JNIEnv *env, char *s) {
    if (!s) return bytes(env, "", 0);
    jbyteArray a = bytes(env, s, strlen(s));
    tom_string_free(s);
    return a;
}
