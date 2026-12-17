"""Run as a terminal child to exercise the window, PTY and parser together."""

import os
import select
import time
import tty


def expect(query, reply):
    os.write(1, query)
    received = b""
    deadline = time.monotonic() + 5
    while len(received) < len(reply):
        if not select.select([0], [], [], max(0, deadline - time.monotonic()))[0]:
            raise TimeoutError(f"expected {reply!r}, received {received!r}")
        part = os.read(0, len(reply) - len(received))
        if not part:
            raise EOFError("terminal closed before replying")
        received += part
    if received != reply:
        raise ValueError(f"expected {reply!r}, received {received!r}")


tty.setraw(0)
expect(b"\033[H\033[32mOK\033[0m\033[6n", b"\033[1;3R")
expect(b"\033[?1049h\033[3;5H\033[6n", b"\033[3;5R")
expect(b"\033[?1049l\033[6n", b"\033[1;3R")
