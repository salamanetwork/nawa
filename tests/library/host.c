// The C host of tests/library.rs. "host <mode> [argument]": each mode runs in a
// process of its own, as a library starts once and a fatal error ends it
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "lib.h"

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
typedef HANDLE Thread;
static DWORD WINAPI entry(LPVOID work) {
    ((void (*)(void))work)();
    return 0;
}
static Thread start(void (*work)(void), size_t stack) {
    Thread made = CreateThread(NULL, stack, entry, (LPVOID)work,
                               stack ? STACK_SIZE_PARAM_IS_A_RESERVATION : 0, NULL);
    if (!made) exit(3);
    return made;
}
static void join(Thread one) {
    WaitForSingleObject(one, INFINITE);
    CloseHandle(one);
}
#else
#include <pthread.h>
typedef pthread_t Thread;
static void *entry(void *work) {
    ((void (*)(void))work)();
    return NULL;
}
static Thread start(void (*work)(void), size_t stack) {
    pthread_attr_t attributes;
    pthread_t made;
    pthread_attr_init(&attributes);
    if (stack && pthread_attr_setstacksize(&attributes, stack)) exit(3);
    if (pthread_create(&made, &attributes, entry, (void *)work)) exit(3);
    pthread_attr_destroy(&attributes);
    return made;
}
static void join(Thread one) { pthread_join(one, NULL); }
#endif

#define CHECK(x)                                                   \
    do {                                                           \
        if (!(x)) {                                                \
            fprintf(stderr, "host.c:%d: not true: %s\n", __LINE__, #x); \
            exit(2);                                               \
        }                                                          \
    } while (0)

static const char *mode = "";
static int calls_at_init;

// NAWA calls this from the top-level statements and from "call_host"
int64_t host_again(int64_t what) {
    if (what == 0) {
        calls_at_init++;
        if (!strcmp(mode, "init-export")) starts();
        if (!strcmp(mode, "init-init")) {
            CHECK(lib_init() == NAWA_REENTRANT);
            CHECK(lib_shutdown() == NAWA_REENTRANT);
        }
        return 0;
    }
    if (what == 1) return echo_int32(1);
    if (what == 2) return lib_init() * 10 + lib_shutdown();
    return what + 1;
}

static void values(long long times) {
    CHECK(lib_shutdown() == NAWA_NOT_INITIALIZED);
    CHECK(lib_init() == NAWA_OK);
    CHECK(lib_init() == NAWA_ALREADY_INITIALIZED);
    CHECK(starts() == 1 && calls_at_init == 1);

    CHECK(echo_int8(-128) == -128 && echo_int8(127) == 127);
    CHECK(echo_byte(255) == 255 && echo_byte(0) == 0);
    CHECK(echo_short(-32768) == -32768 && echo_word(65535) == 65535);
    CHECK(echo_int32(INT32_MIN) == INT32_MIN && echo_uint32(UINT32_MAX) == UINT32_MAX);
    CHECK(echo_int64(INT64_MIN) == INT64_MIN && echo_uint64(UINT64_MAX) == UINT64_MAX);
    CHECK(echo_bool(true) && !echo_bool(false));
    CHECK(echo_float(1.5f) == 1.5f && echo_double(-0.1) == -0.1);
    CHECK(echo_ansi('z') == 'z' && echo_wide(0x0639) == 0x0639 && echo_char(0x1F600) == 0x1F600);
    CHECK(narrow_sum(-5, 250, -300, 65000, 4000000000u) == 4000064945LL);

    int here = 7;
    CHECK(echo_address(&here) == &here);
    Point point = {1, 2, 3.0};
    CHECK(same_point(&point) == &point && same_point(NULL) == NULL);
    shift_point(&point, 40);
    CHECK(point.x == 41 && point.y == 42 && point.weight == 6.0);
    Chain last = {2, NULL, 30};
    Chain first = {1, &last, 12};
    CHECK(chain_total(&first) == 42);
    int32_t mine[4] = {1, 2, 3, -10};
    CHECK(foreign_total(mine, 4) == -4);
    CHECK(foreign_total(mine, 0) == 0);

    for (int i = 0; i < 100; i++) {
        int64_t *numbers = make_numbers(1000);
        CHECK(numbers[999] == 998001);
        numbers[0] = 5;
        free_numbers(numbers);
    }

    // What statics hold lives on between calls; the rest of a call does not
    int64_t held = churn(1000);
    CHECK(held == 8 + 12);
    CHECK(remember(100) == 112);
    for (int i = 0; i < 50; i++) CHECK(churn(1000) == 8 + 112);

    CHECK(start_tasks(100) == 0); // None has run yet when the call reads this
    CHECK(tasks_done() == 100);   // and all had before it returned

    CHECK(call_host(41) == 42);
    CHECK(call_host(2) == NAWA_REENTRANT * 10 + NAWA_REENTRANT);
    CHECK(checked_value(12) == 12 && checked_value(1) == -1);
    CHECK(element(2) == 3 && add32(2, 3) == 5 && deep(1000) == 1000);

    for (long long i = 0; i < times; i++) CHECK(add32((int32_t)(i & 1023), 1) == (int32_t)(i & 1023) + 1);
    CHECK(starts() == 1);
    say(7);

    CHECK(lib_shutdown() == NAWA_OK);
    CHECK(lib_shutdown() == NAWA_SHUT_DOWN);
    CHECK(lib_init() == NAWA_SHUT_DOWN);
    printf("values ok\n");
}

// Each thread writes its own place
static int results[8];
static int next_result;
#ifdef _WIN32
static LONG taken = -1;
static int my_place(void) { return InterlockedIncrement(&taken); }
#else
static int taken;
static int my_place(void) { return __sync_fetch_and_add(&taken, 1); }
#endif

static void init_once(void) { results[my_place()] = lib_init(); }
static void not_mine(void) {
    CHECK(lib_init() == NAWA_WRONG_THREAD);
    CHECK(lib_shutdown() == NAWA_WRONG_THREAD);
}
static void call_from_here(void) { echo_int32(1); }

static void threads(void) {
    Thread all[8];
    for (int i = 0; i < 8; i++) all[i] = start(init_once, 0);
    for (int i = 0; i < 8; i++) join(all[i]);
    int won = 0, refused = 0;
    for (next_result = 0; next_result < 8; next_result++) {
        won += results[next_result] == NAWA_OK;
        refused += results[next_result] == NAWA_WRONG_THREAD;
    }
    CHECK(won == 1 && refused == 7);
    CHECK(calls_at_init == 1);
    // The owner has ended: no thread takes its place, whatever the system calls it
    for (int i = 0; i < 50; i++) join(start(not_mine, 0));
    not_mine();
    printf("threads ok\n");
}

static size_t wanted_depth;
static void on_small_stack(void) {
    int started = lib_init();
    if (started == NAWA_NO_STACK) {
        printf("no stack\n");
        return;
    }
    CHECK(started == NAWA_OK);
    CHECK(churn(2000) > 0);
    CHECK(deep((int64_t)wanted_depth) == (int64_t)wanted_depth);
    CHECK(lib_shutdown() == NAWA_OK);
    printf("stack ok\n");
}

int main(int argc, char **argv) {
    mode = argc > 1 ? argv[1] : "values";
    const char *argument = argc > 2 ? argv[2] : "";
    setvbuf(stdout, NULL, _IONBF, 0);
    if (!strcmp(mode, "values")) {
        values(argc > 2 ? atoll(argument) : 1000000);
        return 0;
    }
    if (!strcmp(mode, "threads")) {
        threads();
        return 0;
    }
    if (!strcmp(mode, "stack")) {
        wanted_depth = argc > 3 ? (size_t)atoll(argv[3]) : 20;
        join(start(on_small_stack, (size_t)atoll(argument)));
        return 0;
    }
    if (!strcmp(mode, "init-init")) {
        CHECK(lib_init() == NAWA_OK);
        printf("init-init ok\n");
        return 0;
    }
    // Everything below must end the process inside the library
    if (!strcmp(mode, "before")) echo_int32(1);
    CHECK(lib_init() == NAWA_OK);
    if (!strcmp(mode, "after")) {
        CHECK(lib_shutdown() == NAWA_OK);
        echo_int32(1);
    }
    if (!strcmp(mode, "wrong-thread")) join(start(call_from_here, 0));
    if (!strcmp(mode, "reentry")) call_host(1);
    if (!strcmp(mode, "null")) shift_point(NULL, 1);
    if (!strcmp(mode, "not-a-character")) echo_char(0xD800);
    if (!strcmp(mode, "range")) element(3);
    if (!strcmp(mode, "overflow")) add32(2000000000, 2000000000);
    if (!strcmp(mode, "deep")) deep(100000000);
    if (!strcmp(mode, "memory")) remember(50000000);
    if (!strcmp(mode, "double-free")) {
        int64_t *numbers = make_numbers(4);
        free_numbers(numbers);
        free_numbers(numbers);
    }
    if (!strcmp(mode, "own-as-foreign")) foreign_total((int32_t *)make_numbers(4), 4);
    if (!strcmp(mode, "leak")) {
        make_numbers(4);
        CHECK(lib_shutdown() == NAWA_OK);
        return 0;
    }
    fprintf(stderr, "NOT REFUSED: %s\n", mode);
    return 7;
}
