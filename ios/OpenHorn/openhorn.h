// OpenHorn's engine and player for an app (the Rust library in ../core). See ../core/src/lib.rs.
//
// Threads: oh_app_render belongs to the audio thread; it never waits and never allocates. oh_app_midi, oh_app_set and
// oh_app_meter may be called from any other thread. oh_app_select makes a voice ready, which takes a moment: call it
// away from the audio thread and from the thread that draws.
#ifndef OPENHORN_H
#define OPENHORN_H
#include <stdint.h>

typedef struct OHApp OHApp;

// What is playing, for a display.
typedef struct {
    int32_t voice;   // the voice playing (-1: none yet)
    int32_t key;     // the key sounding (-1: none)
    float breath;    // 0..1, as the controller sends it
    float lip;       // -1..1
    float peak;      // the output's peak since the last call
    float load;      // the most of its time a block of sound took to make since the last call (1: all of it)
    float usual;     // the share of its time the engine took over all the sound made since the last call (0: none made)
} OHMeter;

// The controls of oh_app_set, by number:
//  0 volume, dB, -60..12                    1 transpose, semitones, -36..36
//  2 written: 1 = the instrument's own transposition (a tenor sounds a ninth below the key)
//  3 room, 0..2, the preset's room times this
//  4 breath from: 0 CC 2, 1 CC 11, 2 CC 7, 3 channel pressure
//  5 breath sensitivity, 0.25..4            6 lip: 1 = pitch bend is the lip
//  7 lip bend range, semitones, 0..12       8 keys: the breath of a key played without a wind controller, 10..127
//  9 keys: vibrato, 0..2                   10 keys: seconds one breath lasts, 2..20
// 11 played by: 0 found out from what the controller sends, 1 a keyboard, 2 a wind controller

// The instruments by family, as JSON text that lives as long as the program:
// {"start":voice,"families":[{"name":"…","instruments":[{"name":"…","id":"…","voices":[{"voice":number,"name":"…"}]}]}]}
const char *oh_catalog(void);

OHApp *oh_app_new(double sample_rate);
void oh_app_free(OHApp *app);
void oh_app_set_rate(const OHApp *app, double sample_rate);
void oh_app_select(const OHApp *app, uint32_t voice);
void oh_app_midi(const OHApp *app, uint8_t status, uint8_t data1, uint8_t data2);
void oh_app_set(const OHApp *app, uint32_t what, double value);
void oh_app_render(const OHApp *app, float *left, float *right, uint32_t frames);
void oh_app_meter(const OHApp *app, OHMeter *out);

#endif
