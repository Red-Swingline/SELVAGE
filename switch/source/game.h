// C view of the Rust core. Keep in step with ffi/src/lib.rs and core/src/lib.rs.
#pragma once
#include <stddef.h>
#include <stdint.h>

typedef struct Game Game;
typedef struct { float move_x, move_y; uint32_t dash, pulse, sneak, pause, device; } GameInput; // device: 2 = Switch
typedef struct { float x, y; uint8_t rgba[4]; float u, v; } GameVertex;
typedef struct { uint32_t first_index, index_count, mode; } GameBatch; // mode: 0 blend, 1 add, 2 painting
typedef struct {
    const GameVertex *vertices;
    uint32_t vertex_count;
    const int32_t *indices;
    const GameBatch *batches;
    uint32_t batch_count;
    uint32_t art; // painting wanted, 0 for none
} GameFrame;

Game *game_new(const uint8_t *save, size_t len); // save may be NULL
void game_free(Game *game);
void game_speak(Game *game, const uint8_t *code, size_t len); // the system's language, such as "es-419"
void game_update(Game *game, float dt, const GameInput *input);
void game_draw(Game *game, GameFrame *out);
void game_art(uint32_t id, void (*load)(const uint8_t *rgba, uint32_t w, uint32_t h));
void game_audio(Game *game, int16_t *out, size_t frames); // 48 kHz stereo
void game_rumble(const Game *game, float *slow, float *fast); // each 0 to 1
uint32_t game_quit(const Game *game);
void game_save(Game *game, void (*write)(const uint8_t *bytes, size_t len));
