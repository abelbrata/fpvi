/* Prints the C struct sizes that src/fpv.rs must match. Build with the MSYS2 mingw64 gcc:
 *   gcc -I third_party/libfpv-bwcon/include tools/abi_check.c -o abi_check.exe && abi_check.exe */
#define LIBFPV_STATIC
#include <stdio.h>
#include <stddef.h>
#include "libfpv.h"
#define P(t) printf("%-20s %zu\n", #t, sizeof(t))
int main(void) {
    P(fpv_coord_system); P(fpv_global_config); P(fpv_drone_desc); P(fpv_camera); P(fpv_motor_state);
    P(fpv_battery_state); P(fpv_video_state); P(fpv_impact); P(fpv_frame); P(fpv_input_status);
    P(fpv_raycast_hit);
    printf("frame.camera        %zu\n", offsetof(fpv_frame, camera));
    printf("frame.motors        %zu\n", offsetof(fpv_frame, motors));
    printf("frame.impacts       %zu\n", offsetof(fpv_frame, impacts));
    printf("frame.osd           %zu\n", offsetof(fpv_frame, osd));
    printf("frame.channels      %zu\n", offsetof(fpv_frame, channels));
    printf("frame.osd_hd        %zu\n", offsetof(fpv_frame, osd_hd));
    return 0;
}
