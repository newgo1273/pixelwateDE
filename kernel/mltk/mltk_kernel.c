/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Monolithic2ic Kernel Bootstrap Stub: MN2K-1.0.0-2 (Name-Maj.Min.Sub-Hotfix)
 * Coordinates HAL initialization and hands off to /init (PID 1).
 */
#include "../hal/hal.h"
#include <stdio.h>
#include <string.h>

#define MLTK_VERSION_STRING "MN2K-1.0.0-2"

int main(int argc, char **argv) {
    if (argc > 1 && strcmp(argv[1], "--version") == 0) {
        printf("%s (%s)\n", MLTK_VERSION_STRING, MN2_ARCH_TAG);
        return 0;
    }
    printf("Monolithic2ic Kernel %s [Arch:%s] - Single-Core 100%% CPU Pixel Mode\n",
           MLTK_VERSION_STRING, MN2_ARCH_TAG);
    return 0;
}
