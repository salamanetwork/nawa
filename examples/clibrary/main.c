// The host: a C program that calls the library (README.md says how to build it)
#include <stdio.h>
#include "shapes.h"

int main(void) {
    if (shapes_init() != NAWA_OK) {
        fprintf(stderr, "the library did not start\n");
        return 1;
    }
    Point square[4] = {{0, 0}, {4, 0}, {4, 4}, {0, 4}};
    printf("area of the square: %.1f\n", shapes_area(square, 4));

    Box box;
    if (shapes_bounds(square, 4, &box) == 0) {
        printf("bounds: (%.1f, %.1f) to (%.1f, %.1f)\n", box.low.x, box.low.y, box.high.x, box.high.y);
    }
    printf("bounds of nothing: %d\n", (int)shapes_bounds(square, 0, &box));

    Point *made = shapes_rectangle(3.0, 2.5);
    /* C reads and writes it freely. It is not handed back to shapes_area, which
       expects a buffer of the host: FFI.slice refuses NAWA's own memory */
    printf("corner of the library's rectangle: (%.1f, %.1f)\n", made[2].x, made[2].y);
    shapes_release(made);

    return shapes_shutdown() == NAWA_OK ? 0 : 1;
}
