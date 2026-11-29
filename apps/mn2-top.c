/* SPDX-License-Identifier: MIT */
/*
 * MN2 Top (mn2-top, symlinked to top) — CLI Task & Memory Monitor
 */
#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <dirent.h>
#include <ctype.h>
#include <unistd.h>

int main(void) {
    printf("\033[2J\033[H");
    printf("\033[38;2;255;106;0mMN2-TOP :: Monolithic2ic 1.0.0 \"Rocket\" (MLTK-1-0-0-MN2)\033[0m\n");

    FILE *mf = fopen("/proc/meminfo", "r");
    if (mf) {
        char k[64];
        unsigned long v;
        while (fscanf(mf, "%63s %lu kB\n", k, &v) == 2) {
            if (strcmp(k, "MemTotal:") == 0 || strcmp(k, "MemAvailable:") == 0 || strcmp(k, "SwapTotal:") == 0) {
                printf("%-16s %lu MB\n", k, v / 1024);
            }
        }
        fclose(mf);
    }

    printf("\n\033[38;2;255;158;68m%-8s %-24s\033[0m\n", "PID", "COMMAND");
    DIR *d = opendir("/proc");
    if (d) {
        struct dirent *ent;
        int shown = 0;
        while ((ent = readdir(d)) != NULL && shown < 20) {
            if (!isdigit((unsigned char)ent->d_name[0])) continue;
            char p[300], comm[64] = "?";
            snprintf(p, sizeof(p), "/proc/%s/comm", ent->d_name);
            FILE *cf = fopen(p, "r");
            if (cf) {
                if (fgets(comm, sizeof(comm), cf)) comm[strcspn(comm, "\r\n")] = '\0';
                fclose(cf);
            }
            printf("%-8s %-24s\n", ent->d_name, comm);
            shown++;
        }
        closedir(d);
    }
    return 0;
}
