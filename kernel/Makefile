# SPDX-License-Identifier: GPL-2.0-only
CC ?= gcc
CFLAGS := -std=c99 -O3 -fno-plt -Wall -Wextra -Ihal
LDFLAGS := -static

HAL_SRCS := hal/hal_fb0.c hal/hal_ps2.c hal/hal_cursor.c
HAL_OBJS := $(HAL_SRCS:.c=.o)

all: libmn2hal.a hal_fb0.so hal_ps2.so mltk-kernel

libmn2hal.a: $(HAL_OBJS)
	ar rcs $@ $^

hal_fb0.so: hal/hal_fb0.c hal/hal.h hal/font8x16.h
	$(CC) $(CFLAGS) -fPIC -shared $< -o $@

hal_ps2.so: hal/hal_ps2.c hal/hal.h
	$(CC) $(CFLAGS) -fPIC -shared $< -lutil -o $@

mltk-kernel: mltk/mltk_kernel.c libmn2hal.a
	$(CC) $(CFLAGS) $(LDFLAGS) mltk/mltk_kernel.c libmn2hal.a -lutil -o $@

%.o: %.c hal/hal.h
	$(CC) $(CFLAGS) -c $< -o $@

clean:
	rm -f hal/*.o libmn2hal.a hal_fb0.so hal_ps2.so mltk-kernel
