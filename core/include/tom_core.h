// Tom's engine C interface. JSON in and out; release returned strings with tom_string_free.
#ifndef TOM_CORE_H
#define TOM_CORE_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct TomAudio TomAudio;
typedef struct TomBytes TomBytes;
// Must return a malloc'd NFKD + lower-case copy of its argument (the core frees it).
typedef char *(*TomNormalize)(const char *raw);

void tom_string_free(char *p);
char *tom_version(void);
char *tom_decode_share(const char *input, TomNormalize normalize);
char *tom_song_from_tag(const char *tag, const char *length, const char *style, const char *key, double bpm, uint32_t gen);
char *tom_melody_from_tag(const char *tag);
char *tom_melody_song(const char *recipe_json);
char *tom_radio_track(const char *station, const char *seed, int64_t n, bool quick_start);
char *tom_random_tag(const char *seed);
char *tom_catalog(void);
char *tom_song_link(const char *song_json);
char *tom_validate(const char *song_json);
char *tom_make_block(const char *kind);
char *tom_auto_block(const char *song_json, const char *block_json, const char *seed, bool rich);
char *tom_auto_fill(const char *song_json, const char *seed, bool reroll, const char *length, bool rich);
char *tom_block_types(void);

TomAudio *tom_render(const char *song_json, char **error);
TomAudio *tom_render_exact(const char *song_json, double seconds, char **error);
TomAudio *tom_render_loop(const char *song_json, char **error);
TomBytes *tom_audio_wav24(const TomAudio *a);
void tom_audio_free(TomAudio *a);
size_t tom_audio_frames(const TomAudio *a);
const float *tom_audio_left(const TomAudio *a);
const float *tom_audio_right(const TomAudio *a);
double tom_audio_seconds(const TomAudio *a);
double tom_audio_bpm(const TomAudio *a);
char *tom_audio_events(const TomAudio *a);
TomBytes *tom_audio_wav(const TomAudio *a);
TomBytes *tom_audio_midi(const TomAudio *a);
size_t tom_bytes_len(const TomBytes *b);
const uint8_t *tom_bytes_ptr(const TomBytes *b);
void tom_bytes_free(TomBytes *b);
#endif
