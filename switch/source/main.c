// Switch front end: window, input, and handing the core's triangles to SDL.
#include <SDL2/SDL.h>
#include <stdio.h>
#include <stdlib.h>
#include <switch.h>
#include <sys/stat.h>
#include "game.h"

_Static_assert(sizeof(GameVertex) == sizeof(SDL_Vertex), "vertex layout must match SDL");

static int fail(const char *what) {
    char msg[256];
    snprintf(msg, sizeof msg, "%s: %s", what, SDL_GetError());
    SDL_Quit();
    consoleInit(NULL);
    printf("%s\n\nPress + to exit.\n", msg);
    PadState pad;
    padInitializeDefault(&pad);
    while (appletMainLoop()) {
        padUpdate(&pad);
        if (padGetButtonsDown(&pad) & HidNpadButton_Plus) break;
        consoleUpdate(NULL);
    }
    consoleExit(NULL);
    return 1;
}

static SDL_Renderer *renderer;
static SDL_Texture *painting;

static void load_painting(const uint8_t *rgba, uint32_t w, uint32_t h) {
    painting = SDL_CreateTexture(renderer, SDL_PIXELFORMAT_RGBA32, SDL_TEXTUREACCESS_STATIC, (int)w, (int)h);
    if (!painting) return; // the words still show without it
    SDL_UpdateTexture(painting, NULL, rgba, (int)w * 4);
    SDL_SetTextureBlendMode(painting, SDL_BLENDMODE_BLEND);
    SDL_SetTextureScaleMode(painting, SDL_ScaleModeLinear);
}

static void show_painting(uint32_t id) {
    static uint32_t shown;
    if (id == shown) return;
    shown = id;
    if (painting) SDL_DestroyTexture(painting);
    painting = NULL;
    if (id) game_art(id, load_painting);
}

static void present(SDL_Renderer *r, const GameFrame *f) {
    show_painting(f->art);
    SDL_SetRenderDrawColor(r, 0, 0, 0, 255);
    SDL_RenderClear(r);
    for (uint32_t i = 0; i < f->batch_count; i++) {
        const GameBatch *b = &f->batches[i];
        SDL_Texture *t = b->mode == 2 ? painting : NULL;
        if (b->mode == 2 && !t) continue;
        SDL_SetRenderDrawBlendMode(r, b->mode == 1 ? SDL_BLENDMODE_ADD : SDL_BLENDMODE_BLEND);
        SDL_RenderGeometry(r, t, (const SDL_Vertex *)f->vertices, (int)f->vertex_count,
                           f->indices + b->first_index, (int)b->index_count);
    }
    SDL_RenderPresent(r);
}

#define SAVE_DIR "sdmc:/switch/selvage"
#define SAVE SAVE_DIR "/save.bin"
#define SIDE SAVE_DIR "/save.new"

static uint8_t *read_file(const char *path, size_t *len) {
    *len = 0;
    FILE *f = fopen(path, "rb");
    if (!f) return NULL;
    fseek(f, 0, SEEK_END);
    long n = ftell(f);
    rewind(f);
    uint8_t *b = n > 0 ? malloc(n) : NULL;
    if (b) *len = fread(b, 1, n, f);
    fclose(f);
    return b;
}

// Written beside the old save first, so a crash can't destroy past lives.
static void write_save(const uint8_t *bytes, size_t len) {
    mkdir("sdmc:/switch", 0777);
    mkdir(SAVE_DIR, 0777);
    FILE *f = fopen(SIDE, "wb");
    if (!f) return;
    int ok = fwrite(bytes, 1, len, f) == len;
    ok &= fclose(f) == 0;
    if (ok) {
        remove(SAVE); // the SD card's rename won't replace a file
        rename(SIDE, SAVE);
    }
}

#define RATE 48000
#define QUEUED (RATE * 60 / 1000) // keep about 60 ms ahead

static void feed(SDL_AudioDeviceID dev, Game *game) {
    static int16_t buf[QUEUED * 2];
    size_t have = SDL_GetQueuedAudioSize(dev) / 4;
    if (have >= QUEUED) return;
    game_audio(game, buf, QUEUED - have);
    SDL_QueueAudio(dev, buf, (QUEUED - have) * 4);
}

// One pair of motors for the handheld rails, joined Joy-Cons and a Pro pad.
static HidVibrationDeviceHandle motors[3][2];
static int motors_ok[3];

static void find_motors(void) {
    static const HidNpadIdType id[3] = {HidNpadIdType_Handheld, HidNpadIdType_No1, HidNpadIdType_No1};
    static const HidNpadStyleTag style[3] = {HidNpadStyleTag_NpadHandheld, HidNpadStyleTag_NpadJoyDual, HidNpadStyleTag_NpadFullKey};
    for (int i = 0; i < 3; i++)
        motors_ok[i] = R_SUCCEEDED(hidInitializeVibrationDevices(motors[i], 2, id[i], style[i]));
}

static void shake(const PadState *pad, float slow, float fast) {
    static float was_slow, was_fast;
    static int was = -1;
    uint32_t style = padGetStyleSet(pad);
    int now = padIsHandheld(pad) ? 0 : style & HidNpadStyleTag_NpadJoyDual ? 1 : style & HidNpadStyleTag_NpadFullKey ? 2 : -1;
    if (slow < 0.02f) slow = 0;
    if (fast < 0.02f) fast = 0;
    if (now == was && slow == was_slow && fast == was_fast) return;
    // Low, felt more than heard. Never at full strength.
    HidVibrationValue v = {.amp_low = slow * 0.7f, .freq_low = 80.0f, .amp_high = fast * 0.5f, .freq_high = 200.0f};
    HidVibrationValue off = {.freq_low = 160.0f, .freq_high = 320.0f};
    if (was >= 0 && was != now && motors_ok[was]) hidSendVibrationValues(motors[was], (HidVibrationValue[]){off, off}, 2);
    if (now >= 0 && motors_ok[now]) hidSendVibrationValues(motors[now], (HidVibrationValue[]){v, v}, 2);
    was = now; was_slow = slow; was_fast = fast;
}

int main(int argc, char **argv) {
    (void)argc; (void)argv;
    padConfigureInput(1, HidNpadStyleSet_NpadStandard);
    PadState pad;
    padInitializeDefault(&pad);
    find_motors();

    if (SDL_Init(SDL_INIT_VIDEO) != 0) return fail("SDL_Init");
    // Always draw at 1080p: native when docked, and smoother edges when the
    // system scales it down for the handheld screen.
    SDL_Window *w = SDL_CreateWindow("SELVAGE", 0, 0, 1920, 1080, SDL_WINDOW_FULLSCREEN);
    if (!w) return fail("SDL_CreateWindow");
    SDL_Renderer *r = SDL_CreateRenderer(w, -1, SDL_RENDERER_ACCELERATED | SDL_RENDERER_PRESENTVSYNC);
    if (!r) return fail("SDL_CreateRenderer");
    renderer = r;
    SDL_RenderSetLogicalSize(r, 1280, 720);

    // If power was lost between remove and rename, the side file is the save.
    size_t len;
    uint8_t *save = read_file(SAVE, &len);
    if (!save) save = read_file(SIDE, &len);
    Game *game = game_new(save, len);
    free(save);
    uint64_t language = 0; // a short code such as "es-419", packed into 8 bytes
    if (R_SUCCEEDED(setInitialize())) {
        if (R_SUCCEEDED(setGetSystemLanguage(&language))) game_speak(game, (const uint8_t *)&language, sizeof language);
        setExit();
    }

    // Sound is optional: play on without it if the device won't open.
    SDL_AudioDeviceID dev = 0;
    if (SDL_InitSubSystem(SDL_INIT_AUDIO) == 0) {
        SDL_AudioSpec want = {.freq = RATE, .format = AUDIO_S16SYS, .channels = 2, .samples = 1024};
        dev = SDL_OpenAudioDevice(NULL, 0, &want, NULL, 0);
        if (dev) SDL_PauseAudioDevice(dev, 0);
    }

    uint64_t last = SDL_GetPerformanceCounter();
    int running = 1;
    while (running) {
        SDL_Event e;
        while (SDL_PollEvent(&e))
            if (e.type == SDL_QUIT) running = 0;

        padUpdate(&pad);
        uint64_t held = padGetButtons(&pad);
        HidAnalogStickState s = padGetStickPos(&pad, 0);
        GameInput in = {
            .move_x = s.x / 32767.0f,
            .move_y = -s.y / 32767.0f, // stick up is positive, screen down is positive
            .dash = (held & HidNpadButton_A) != 0,
            .pulse = (held & (HidNpadButton_B | HidNpadButton_ZR)) != 0,
            .sneak = (held & (HidNpadButton_L | HidNpadButton_ZL)) != 0,
            .pause = (held & HidNpadButton_Plus) != 0,
            .device = 2,
        };
        if (held & HidNpadButton_Left) in.move_x -= 1;
        if (held & HidNpadButton_Right) in.move_x += 1;
        if (held & HidNpadButton_Up) in.move_y -= 1;
        if (held & HidNpadButton_Down) in.move_y += 1;

        uint64_t now = SDL_GetPerformanceCounter();
        float dt = (float)(now - last) / (float)SDL_GetPerformanceFrequency();
        last = now;

        GameFrame frame;
        game_update(game, dt, &in);
        if (game_quit(game)) running = 0;
        float slow, fast;
        game_rumble(game, &slow, &fast);
        shake(&pad, running ? slow : 0, running ? fast : 0);
        game_save(game, write_save);
        if (dev) feed(dev, game);
        game_draw(game, &frame);
        present(r, &frame);
    }
    if (dev) SDL_CloseAudioDevice(dev);
    game_free(game);
    SDL_DestroyRenderer(r);
    SDL_DestroyWindow(w);
    SDL_Quit();
    return 0;
}
