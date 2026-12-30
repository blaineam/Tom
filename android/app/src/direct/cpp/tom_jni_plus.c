// The direct edition's JNI functions: the Tom Plus exports (the engine renders them, core/src/export.rs) and the live
// mixer's four stems. Kotlin face: com.blainemiller.tom.plus.PlusCore. The Play edition is built without this file.
#include <math.h>
#include <stdint.h>
#include "tom_jni_util.h"

#define FN(ret, name) JNIEXPORT ret JNICALL Java_com_blainemiller_tom_plus_PlusCore_##name

static jbyteArray finish(JNIEnv *env, TomAudio *a, char *err, int bits24, jobjectArray errorOut) {
    if (!a) { jbyteArray m = take(env, err); if (errorOut) (*env)->SetObjectArrayElement(env, errorOut, 0, m); return NULL; }
    TomBytes *b = bits24 ? tom_audio_wav24(a) : tom_audio_wav(a);
    jbyteArray out = bytes(env, tom_bytes_ptr(b), tom_bytes_len(b));
    tom_bytes_free(b);
    tom_audio_free(a);
    return out;
}
FN(jbyteArray, exactWav)(JNIEnv *env, jclass k, jbyteArray song, jdouble seconds, jobjectArray errorOut) {
    (void)k; char *s = cstr(env, song), *err = NULL; TomAudio *a = tom_render_exact(s ? s : "", seconds, &err); free(s); return finish(env, a, err, 0, errorOut);
}
FN(jbyteArray, loopWav)(JNIEnv *env, jclass k, jbyteArray song, jobjectArray errorOut) {
    (void)k; char *s = cstr(env, song), *err = NULL; TomAudio *a = tom_render_loop(s ? s : "", &err); free(s); return finish(env, a, err, 0, errorOut);
}
FN(jbyteArray, wav24)(JNIEnv *env, jclass k, jbyteArray song, jobjectArray errorOut) {
    (void)k; char *s = cstr(env, song), *err = NULL; TomAudio *a = tom_render(s ? s : "", &err); free(s); return finish(env, a, err, 1, errorOut);
}

// ── the live mixer ────────────────────────────────────────────────────────────────────────────────────
// The stems stay out of the Java heap (four whole songs), as 16-bit stereo like everything the app plays.
#define MAX_STEMS 4
typedef struct { int n; size_t frames; int16_t *pcm[MAX_STEMS]; } Mixer;

static void mixer_free(Mixer *m) { if (m) { for (int i = 0; i < m->n; i++) free(m->pcm[i]); free(m); } }
static int16_t sample(float x) { x = x > 1.f ? 1.f : (x < -1.f ? -1.f : x); return (int16_t)lrintf(x * 32767.f); }

FN(jlong, mixerOpen)(JNIEnv *env, jclass k, jobjectArray songs, jobjectArray errorOut) {
    (void)k;
    Mixer *m = calloc(1, sizeof *m);
    jsize n = (*env)->GetArrayLength(env, songs);
    const char *why = !m || n < 1 || n > MAX_STEMS ? "This song has no parts to mix." : NULL;
    char *err = NULL;
    for (jsize i = 0; i < n && !why && !err; i++) {
        jbyteArray j = (jbyteArray)(*env)->GetObjectArrayElement(env, songs, i);
        char *s = cstr(env, j);
        (*env)->DeleteLocalRef(env, j);
        TomAudio *a = tom_render(s ? s : "", &err);
        free(s);
        if (!a) { if (!err) why = "The engine could not render this song."; break; }
        size_t f = tom_audio_frames(a);
        const float *l = tom_audio_left(a), *r = tom_audio_right(a);
        int16_t *p = malloc(f ? f * 4 : 4);
        if (!p) why = "There is not enough memory for the mixer.";
        else if (i > 0 && f != m->frames) { free(p); why = "The parts of this song do not line up."; }
        else { for (size_t x = 0; x < f; x++) { p[2 * x] = sample(l[x]); p[2 * x + 1] = sample(r[x]); } m->frames = f; m->pcm[m->n++] = p; }
        tom_audio_free(a);
    }
    if (!why && !err) return (jlong)(intptr_t)m;
    mixer_free(m);
    jbyteArray text = err ? take(env, err) : bytes(env, why, strlen(why));
    if (errorOut) (*env)->SetObjectArrayElement(env, errorOut, 0, text);
    return 0;
}
FN(jint, mixerFrames)(JNIEnv *env, jclass k, jlong h) { (void)env; (void)k; return (jint)((Mixer *)(intptr_t)h)->frames; }
FN(void, mixerClose)(JNIEnv *env, jclass k, jlong h) { (void)env; (void)k; mixer_free((Mixer *)(intptr_t)h); }

// The weighted sum of the stems, clipped, into `out` (2 * frames shorts).
FN(void, mixerMix)(JNIEnv *env, jclass k, jlong h, jfloatArray gains, jshortArray out) {
    (void)k;
    const Mixer *m = (const Mixer *)(intptr_t)h;
    float g[MAX_STEMS] = {0};
    if ((*env)->GetArrayLength(env, gains) != m->n || (size_t)(*env)->GetArrayLength(env, out) < m->frames * 2) return;
    (*env)->GetFloatArrayRegion(env, gains, 0, m->n, g);
    enum { CHUNK = 16384 };
    jshort buf[CHUNK];
    for (size_t i = 0, total = m->frames * 2; i < total; i += CHUNK) {
        size_t c = total - i < CHUNK ? total - i : CHUNK;
        for (size_t j = 0; j < c; j++) {
            float x = 0;
            for (int s = 0; s < m->n; s++) if (g[s] > 0) x += (float)m->pcm[s][i + j] * g[s];
            buf[j] = (jshort)lrintf(x > 32767.f ? 32767.f : (x < -32767.f ? -32767.f : x));
        }
        (*env)->SetShortArrayRegion(env, out, (jsize)i, (jsize)c, buf);
    }
}
