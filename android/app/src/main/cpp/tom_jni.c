// JNI shim over the Rust core's C interface (core/include/tom_core.h). Everything crosses as UTF-8 byte arrays
// (JNI's own string functions use "modified UTF-8", which mangles emoji in tags) or primitive arrays.
// Kotlin face: com.blainemiller.tom.engine.NativeCore.
#include <jni.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include "tom_core.h"

#define FN(ret, name) JNIEXPORT ret JNICALL Java_com_blainemiller_tom_engine_NativeCore_##name

// ── helpers ───────────────────────────────────────────────────────────────────────────────────────────
// A malloc'd, NUL-terminated copy of a byte array (NULL for a null array).
static char *cstr(JNIEnv *env, jbyteArray a) {
    if (!a) return NULL;
    jsize n = (*env)->GetArrayLength(env, a);
    char *s = malloc((size_t)n + 1);
    if (!s) return NULL;
    (*env)->GetByteArrayRegion(env, a, 0, n, (jbyte *)s);
    s[n] = 0;
    return s;
}
static jbyteArray bytes(JNIEnv *env, const void *p, size_t n) {
    jbyteArray a = (*env)->NewByteArray(env, (jsize)n);
    if (a && n) (*env)->SetByteArrayRegion(env, a, 0, (jsize)n, (const jbyte *)p);
    return a;
}
// Takes ownership of a core string.
static jbyteArray take(JNIEnv *env, char *s) {
    if (!s) return bytes(env, "", 0);
    jbyteArray a = bytes(env, s, strlen(s));
    tom_string_free(s);
    return a;
}

// ── the normalize upcall ──────────────────────────────────────────────────────────────────────────────
// tom_decode_share calls back on the same thread, synchronously; the C callback has no user data, so the
// environment of the call in progress lives in thread-local storage.
static _Thread_local JNIEnv *t_env;
static jclass g_core;
static jmethodID g_normalize;

static char *normalize_cb(const char *raw) {
    JNIEnv *env = t_env;
    if (!env || !g_core || !g_normalize) return strdup(raw);
    jbyteArray in = bytes(env, raw, strlen(raw));
    jbyteArray out = (jbyteArray)(*env)->CallStaticObjectMethod(env, g_core, g_normalize, in);
    (*env)->DeleteLocalRef(env, in);
    if ((*env)->ExceptionCheck(env) || !out) { (*env)->ExceptionClear(env); return strdup(raw); }
    char *s = cstr(env, out);
    (*env)->DeleteLocalRef(env, out);
    return s;   // malloc'd: the core frees it
}

JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *vm, void *reserved) {
    (void)reserved;
    JNIEnv *env;
    if ((*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
    jclass c = (*env)->FindClass(env, "com/blainemiller/tom/engine/NativeCore");
    if (!c) return JNI_ERR;
    g_core = (jclass)(*env)->NewGlobalRef(env, c);
    g_normalize = (*env)->GetStaticMethodID(env, c, "normalizeTag", "([B)[B");
    if (!g_normalize) return JNI_ERR;
    return JNI_VERSION_1_6;
}

// ── JSON calls ────────────────────────────────────────────────────────────────────────────────────────
FN(jbyteArray, version)(JNIEnv *env, jclass k) { (void)k; return take(env, tom_version()); }

FN(jbyteArray, decodeShare)(JNIEnv *env, jclass k, jbyteArray input) {
    (void)k;
    char *in = cstr(env, input);
    t_env = env;
    char *r = tom_decode_share(in ? in : "", normalize_cb);
    t_env = NULL;
    free(in);
    return take(env, r);
}

FN(jbyteArray, songFromTag)(JNIEnv *env, jclass k, jbyteArray tag, jbyteArray length, jbyteArray style, jbyteArray key, jdouble bpm, jint gen) {
    (void)k;
    char *t = cstr(env, tag), *l = cstr(env, length), *s = cstr(env, style), *ke = cstr(env, key);
    char *r = tom_song_from_tag(t ? t : "", l, s, ke, bpm, (uint32_t)gen);
    free(t); free(l); free(s); free(ke);
    return take(env, r);
}

FN(jbyteArray, melodyFromTag)(JNIEnv *env, jclass k, jbyteArray tag) {
    (void)k; char *t = cstr(env, tag); char *r = tom_melody_from_tag(t ? t : ""); free(t); return take(env, r);
}
FN(jbyteArray, melodySong)(JNIEnv *env, jclass k, jbyteArray recipe) {
    (void)k; char *t = cstr(env, recipe); char *r = tom_melody_song(t ? t : ""); free(t); return take(env, r);
}
FN(jbyteArray, radioTrack)(JNIEnv *env, jclass k, jbyteArray station, jbyteArray seed, jlong n, jboolean quick) {
    (void)k; char *st = cstr(env, station), *sd = cstr(env, seed);
    char *r = tom_radio_track(st ? st : "", sd ? sd : "", (int64_t)n, quick == JNI_TRUE);
    free(st); free(sd); return take(env, r);
}
FN(jbyteArray, randomTag)(JNIEnv *env, jclass k, jbyteArray seed) {
    (void)k; char *sd = cstr(env, seed); char *r = tom_random_tag(sd ? sd : "tag"); free(sd); return take(env, r);
}
FN(jbyteArray, catalog)(JNIEnv *env, jclass k) { (void)k; return take(env, tom_catalog()); }
FN(jbyteArray, songLink)(JNIEnv *env, jclass k, jbyteArray song) {
    (void)k; char *t = cstr(env, song); char *r = tom_song_link(t ? t : ""); free(t); return take(env, r);
}
FN(jbyteArray, validate)(JNIEnv *env, jclass k, jbyteArray song) {
    (void)k; char *t = cstr(env, song); char *r = tom_validate(t ? t : ""); free(t); return take(env, r);
}

// ── the Composer ──────────────────────────────────────────────────────────────────────────────────────
FN(jbyteArray, makeBlock)(JNIEnv *env, jclass k, jbyteArray kind) {
    (void)k; char *t = cstr(env, kind); char *r = tom_make_block(t ? t : ""); free(t); return take(env, r);
}
FN(jbyteArray, autoBlock)(JNIEnv *env, jclass k, jbyteArray song, jbyteArray block, jbyteArray seed, jboolean rich) {
    (void)k; char *s = cstr(env, song), *b = cstr(env, block), *sd = cstr(env, seed);
    char *r = tom_auto_block(s ? s : "", b ? b : "", sd ? sd : "", rich == JNI_TRUE);
    free(s); free(b); free(sd); return take(env, r);
}
FN(jbyteArray, autoFill)(JNIEnv *env, jclass k, jbyteArray song, jbyteArray seed, jboolean reroll, jbyteArray length, jboolean rich) {
    (void)k; char *s = cstr(env, song), *sd = cstr(env, seed), *l = cstr(env, length);
    char *r = tom_auto_fill(s ? s : "", sd ? sd : "", reroll == JNI_TRUE, l ? l : "full", rich == JNI_TRUE);
    free(s); free(sd); free(l); return take(env, r);
}
FN(jbyteArray, blockTypes)(JNIEnv *env, jclass k) { (void)k; return take(env, tom_block_types()); }

// ── rendering ─────────────────────────────────────────────────────────────────────────────────────────
// Returns the render handle (0 on failure; errorOut[0] then holds the message).
FN(jlong, renderOpen)(JNIEnv *env, jclass k, jbyteArray song, jobjectArray errorOut) {
    (void)k;
    char *sj = cstr(env, song), *err = NULL;
    TomAudio *a = tom_render(sj ? sj : "", &err);
    free(sj);
    if (!a) {
        jbyteArray m = take(env, err);
        if (errorOut) (*env)->SetObjectArrayElement(env, errorOut, 0, m);
        return 0;
    }
    return (jlong)(intptr_t)a;
}
FN(void, renderClose)(JNIEnv *env, jclass k, jlong h) { (void)env; (void)k; tom_audio_free((TomAudio *)(intptr_t)h); }
FN(jint, frames)(JNIEnv *env, jclass k, jlong h) { (void)env; (void)k; return (jint)tom_audio_frames((TomAudio *)(intptr_t)h); }
FN(jdouble, seconds)(JNIEnv *env, jclass k, jlong h) { (void)env; (void)k; return tom_audio_seconds((TomAudio *)(intptr_t)h); }
FN(jdouble, bpm)(JNIEnv *env, jclass k, jlong h) { (void)env; (void)k; return tom_audio_bpm((TomAudio *)(intptr_t)h); }
FN(jbyteArray, events)(JNIEnv *env, jclass k, jlong h) { (void)k; return take(env, tom_audio_events((TomAudio *)(intptr_t)h)); }

// Interleaved 16-bit stereo, rounded and clipped. `out` must hold 2 * frames shorts.
FN(void, copyPcm16)(JNIEnv *env, jclass k, jlong h, jshortArray out) {
    (void)k;
    const TomAudio *a = (const TomAudio *)(intptr_t)h;
    size_t n = tom_audio_frames(a);
    const float *l = tom_audio_left(a), *r = tom_audio_right(a);
    jsize cap = (*env)->GetArrayLength(env, out);
    if ((size_t)cap < n * 2) return;
    enum { CHUNK = 16384 };
    jshort buf[CHUNK * 2];
    for (size_t i = 0; i < n; i += CHUNK) {
        size_t m = n - i < CHUNK ? n - i : CHUNK;
        for (size_t j = 0; j < m; j++) {
            float x = l[i + j], y = r[i + j];
            x = x > 1.f ? 1.f : (x < -1.f ? -1.f : x);
            y = y > 1.f ? 1.f : (y < -1.f ? -1.f : y);
            buf[2 * j] = (jshort)lrintf(x * 32767.f);
            buf[2 * j + 1] = (jshort)lrintf(y * 32767.f);
        }
        (*env)->SetShortArrayRegion(env, out, (jsize)(2 * i), (jsize)(2 * m), buf);
    }
}

FN(jbyteArray, wav)(JNIEnv *env, jclass k, jlong h) {
    (void)k; TomBytes *b = tom_audio_wav((const TomAudio *)(intptr_t)h);
    jbyteArray a = bytes(env, tom_bytes_ptr(b), tom_bytes_len(b)); tom_bytes_free(b); return a;
}
FN(jbyteArray, midi)(JNIEnv *env, jclass k, jlong h) {
    (void)k; TomBytes *b = tom_audio_midi((const TomAudio *)(intptr_t)h);
    jbyteArray a = bytes(env, tom_bytes_ptr(b), tom_bytes_len(b)); tom_bytes_free(b); return a;
}
