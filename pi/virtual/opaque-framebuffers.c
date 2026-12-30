#define _GNU_SOURCE
#include <drm/drm.h>
#include <drm/drm_fourcc.h>
#include <stdarg.h>
#include <sys/syscall.h>
#include <unistd.h>

int ioctl(int file, unsigned long request, ...) {
  va_list arguments;
  va_start(arguments, request);
  void *argument = va_arg(arguments, void *);
  va_end(arguments);

  if (request == DRM_IOCTL_MODE_ADDFB2) {
    struct drm_mode_fb_cmd2 *framebuffer = argument;
    if (framebuffer->pixel_format == DRM_FORMAT_ARGB8888) {
      framebuffer->pixel_format = DRM_FORMAT_XRGB8888;
    }
  }
  return syscall(SYS_ioctl, file, request, argument);
}
