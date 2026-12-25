#!/usr/bin/env python3
"""Run the harness's subscriber process on another host (lan-harness.patch).

Server host:     DL_CLIENT_EXE=lan_relay.py ; the harness starts it as `lan_relay.py __client <args>`.
Subscriber host: python lan_relay.py connect <server host> <harness exe>

The control connection (port 45872) carries only the arguments, the ready line,
the result line and "stop"; records go over the harness's own connection.
"""

import socket
import subprocess
import sys
import threading
import time

PORT = 45872


def pump(src, dst, done=lambda: None):
    try:
        for line in src:
            dst.write(line)
            dst.flush()
    except (OSError, ValueError):
        pass
    done()


def serve(args):
    s = socket.socket()
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("0.0.0.0", PORT))
    s.listen(1)
    s.settimeout(25)
    c, _ = s.accept()
    c.settimeout(None)
    f = c.makefile("rwb")
    f.write((" ".join(args) + "\n").encode())
    f.flush()
    threading.Thread(target=pump, args=(sys.stdin.buffer, f), daemon=True).start()
    pump(f, sys.stdout.buffer)


def connect(host, exe):
    end = time.monotonic() + 25
    while True:
        try:
            c = socket.create_connection((host, PORT), 2)
            break
        except OSError:
            if time.monotonic() > end:
                raise
            time.sleep(0.2)
    c.settimeout(None)
    f = c.makefile("rwb")
    args = f.readline().decode().split()
    p = subprocess.Popen([exe, *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    threading.Thread(target=pump, args=(f, p.stdin, p.stdin.close), daemon=True).start()
    pump(p.stdout, f)
    c.shutdown(socket.SHUT_RDWR)
    return p.wait()


if __name__ == "__main__":
    if sys.argv[1] == "connect":
        sys.exit(connect(sys.argv[2], sys.argv[3]))
    serve(sys.argv[1:])
