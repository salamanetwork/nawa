// C functions that take NAWA functions (tests/foreign_callbacks.rs)
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// Sorts with a comparator that gets its data back (insertion sort: the same on
// every system, unlike qsort_r and qsort_s)
void sort_with(int32_t *items, uint64_t count,
               int32_t (*compare)(const void *, const void *, void *), void *data) {
    for (uint64_t i = 1; i < count; i++) {
        for (uint64_t j = i; j > 0 && compare(&items[j - 1], &items[j], data) > 0; j--) {
            int32_t one = items[j];
            items[j] = items[j - 1];
            items[j - 1] = one;
        }
    }
}

// The context is first here
int64_t sum_of(void *data, int64_t (*value)(void *, int64_t), int64_t count) {
    int64_t total = 0;
    for (int64_t i = 0; i < count; i++) {
        total += value(data, i);
    }
    return total;
}

// Narrow and floating values both ways
double mix(double (*f)(int8_t, uint8_t, int16_t, uint16_t, int32_t, uint32_t, bool, float, double, void *),
           void *data) {
    return f(-5, 250, -30000, 65000, -2000000000, 4000000000u, true, 1.5f, 2.25, data);
}

float narrow(float (*f)(float, void *), void *data) { return f(0.5f, data); }

int8_t tiny(int8_t (*f)(int8_t, void *), void *data) { return f(-100, data); }

// Two callbacks that share one context
int64_t both(int64_t (*first)(void *), void (*second)(int64_t, void *), void *data) {
    int64_t found = first(data);
    second(found * 2, data);
    return found;
}

// Two callbacks, each with a context of its own
int64_t apart(int64_t (*a)(void *), void *one, int64_t (*b)(void *), void *two) {
    return a(one) * 1000 + b(two);
}

// May be called with no callback
int64_t maybe(int64_t (*f)(void *), void *data) {
    return f == NULL ? -1 : f(data);
}

// A callback with no context
int64_t apply(int64_t (*f)(int64_t), int64_t value) { return f(value); }

// Pointers into and out of a callback; NULL in, NULL out
static int64_t cells[3] = {10, 20, 30};
int64_t pick(int64_t *(*choose)(int64_t *, int64_t, void *), void *data) {
    int64_t *got = choose(cells, 3, data);
    return got == NULL ? -1 : *got;
}

// C function pointers that NAWA receives and calls
static int64_t twice(int64_t v) { return v * 2; }
static int64_t add_data(int64_t v, void *data) { return v + *(int64_t *)data; }
static int64_t kept_data = 100;
int64_t (*give_twice(void))(int64_t) { return twice; }
int64_t (*give_none(void))(int64_t) { return NULL; }
int64_t (*give_adder(void))(int64_t, void *) { return add_data; }
void *give_data(void) { return &kept_data; }

// Keeps a callback and calls it after the foreign call that got it: wrong
static int64_t (*saved)(void *);
static void *saved_data;
void keep_it(int64_t (*f)(void *), void *data) {
    saved = f;
    saved_data = data;
}
int64_t call_kept(void) { return saved(saved_data); }

// Calls back from another thread: wrong
#ifdef _WIN32
#include <windows.h>
#else
#include <pthread.h>
#endif

struct job {
    int64_t (*f)(void *);
    void *data;
};

#ifdef _WIN32
static DWORD WINAPI run_job(LPVOID given) {
    struct job *job = given;
    job->f(job->data);
    return 0;
}
void from_thread(int64_t (*f)(void *), void *data) {
    struct job job = {f, data};
    HANDLE thread = CreateThread(NULL, 0, run_job, &job, 0, NULL);
    WaitForSingleObject(thread, INFINITE);
    CloseHandle(thread);
}
#else
static void *run_job(void *given) {
    struct job *job = given;
    job->f(job->data);
    return NULL;
}
void from_thread(int64_t (*f)(void *), void *data) {
    struct job job = {f, data};
    pthread_t thread;
    pthread_create(&thread, NULL, run_job, &job);
    pthread_join(thread, NULL);
}
#endif
