readonly VIRTUAL_PI_DIR="$repo/target/virtual-pi"
readonly VIRTUAL_PI_USER="pi"
readonly VIRTUAL_PI_SSH_PORT="2222"
readonly VIRTUAL_PI_TOOLS_IMAGE="debian:trixie-20261218-slim"
readonly VIRTUAL_PI_BOOT_PARTITION_OFFSET="$(( 16384 * 512 ))"

function run_virtual_pi {
  local -r audio_driver="$1"
  shift
  local kernel_arguments
  kernel_arguments="$( read_kernel_arguments )"

  exec qemu-system-aarch64 \
    -name "PSX" \
    -machine virt \
    -accel hvf \
    -cpu host \
    -smp 4 \
    -m 1024 \
    -kernel "$VIRTUAL_PI_DIR/vmlinuz" \
    -initrd "$VIRTUAL_PI_DIR/initrd.img" \
    -append "$kernel_arguments" \
    -drive "if=virtio,format=raw,file=$VIRTUAL_PI_DIR/sdcard.img" \
    -nic "user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:$VIRTUAL_PI_SSH_PORT-:22" \
    -device virtio-gpu-pci,xres=1280,yres=720 \
    -device qemu-xhci \
    -device usb-kbd \
    -audiodev "$audio_driver,id=sound" \
    -device virtio-sound-pci,audiodev=sound,streams=1 \
    -serial "file:$VIRTUAL_PI_DIR/serial.log" \
    -monitor none \
    "$@"
}

function read_kernel_arguments {
  docker run --rm --privileged --volume "$VIRTUAL_PI_DIR:/virtual-pi:ro" "$VIRTUAL_PI_TOOLS_IMAGE" \
    bash -c "mount -o ro,loop,offset=$VIRTUAL_PI_BOOT_PARTITION_OFFSET /virtual-pi/sdcard.img /mnt && cat /mnt/cmdline.txt"
}

function require_virtual_pi_stopped {
  if nc -z 127.0.0.1 "$VIRTUAL_PI_SSH_PORT" >/dev/null 2>&1; then
    fatal "The virtual Pi is already running. Aborting."
  fi
}
