#!/bin/sh

ARGS="-kernel \"$1\""
ARGS="$ARGS -device isa-debug-exit,iobase=0xf4,iosize=0x04"
ARGS="$ARGS -m 4G"

if [ "${CI:-}" = "true" ]; then
  ARGS="$ARGS -display none"
  ARGS="$ARGS -serial stdio"
  ARGS="$ARGS -no-reboot"
else
  case "$(uname -s)" in
  Darwin)
    ARGS="$ARGS -display cocoa,zoom-to-fit=on"
    ;;
  Linux)
    ARGS="$ARGS -display gtk,zoom-to-fit=on"
    ;;
  esac

  ARGS="$ARGS -serial mon:stdio"
fi

eval "qemu-system-i386 $ARGS"
ret=$?

# isa-debug-exit map: out 0x10 -> qemu exit (0x10 << 1) | 1 = 33 (Success).
# out 0x11 -> 35 (Failed). Any other code = anomaly outside the test runner.
if [ $ret -eq 33 ]; then
  exit 0
fi
exit 1
