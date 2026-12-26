#!/usr/bin/env python3
"""Takes what the agent sends, for a test: a Prometheus remote-write endpoint that keeps everything it is given.

  scripts/remote-write-sink.py <port> <directory>

Every request's headers and body, the body with its snappy compression taken off, are appended to <directory>/raw.
Every sample is a line in <directory>/series: name{label="value",...} value. A search of `raw` for a value therefore
says whether the agent sent it. scripts/try-runtime-hint.sh and scripts/try-workload-state.sh run this. It is no part of
the agent.

It answers before it reads what it was given. An agent waits five seconds for an answer, and keeps what it could not
send in memory, which with thousands of pods would be measured as the agent's own.
"""
import http.server
import os
import struct
import sys
import threading


def varint(data, at):
    value = shift = 0
    while True:
        byte = data[at]
        at += 1
        value |= (byte & 127) << shift
        if byte < 128:
            return value, at
        shift += 7


def unsnappy(data):
    """Snappy's block format: https://github.com/google/snappy/blob/main/format_description.txt"""
    size, at = varint(data, 0)
    out = bytearray()
    while at < len(data):
        tag = data[at]
        at += 1
        kind = tag & 3
        if kind == 0:
            length = tag >> 2
            if length >= 60:
                extra = length - 59
                length = int.from_bytes(data[at:at + extra], "little")
                at += extra
            length += 1
            out += data[at:at + length]
            at += length
            continue
        if kind == 1:
            length, offset = (tag >> 2 & 7) + 4, (tag >> 5) << 8 | data[at]
            at += 1
        else:
            width = 2 if kind == 2 else 4
            length, offset = (tag >> 2) + 1, int.from_bytes(data[at:at + width], "little")
            at += width
        # What it copies may reach into what it writes: the last `offset` bytes, again and again.
        start = len(out) - offset
        out += out[start:start + length] if offset >= length else (out[start:] * (length // offset + 1))[:length]
    if len(out) != size:
        raise ValueError(f"snappy: {len(out)} bytes, and {size} were promised")
    return bytes(out)


def fields(data):
    at = 0
    while at < len(data):
        key, at = varint(data, at)
        kind = key & 7
        if kind == 0:
            value, at = varint(data, at)
        elif kind == 1:
            value, at = data[at:at + 8], at + 8
        elif kind == 2:
            length, at = varint(data, at)
            value, at = data[at:at + length], at + length
        else:
            raise ValueError(f"protobuf: wire type {kind}")
        yield key >> 3, value


def series(body):
    """The samples of a WriteRequest (remote write 1.0): timeseries = 1; labels = 1, samples = 2; value = 1."""
    for number, one in fields(body):
        if number != 1:
            continue
        labels, values = {}, []
        for part, value in fields(one):
            if part == 1:
                pair = dict(fields(value))
                labels[pair.get(1, b"").decode()] = pair.get(2, b"").decode()
            elif part == 2:
                values.append(struct.unpack("<d", dict(fields(value)).get(1, bytes(8)))[0])
        name = labels.pop("__name__", "")
        text = ",".join(f'{key}="{labels[key]}"' for key in sorted(labels))
        for value in values:
            yield f"{name}{{{text}}} {value:g}"


one_at_a_time = threading.Lock()


class Sink(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        self.send_response(204)
        self.end_headers()
        try:
            if self.headers.get("Content-Encoding") == "snappy":
                body = unsnappy(body)
            lines = list(series(body))
        except (ValueError, IndexError) as error:
            lines = [f"UNREADABLE {error}"]
        with one_at_a_time:
            with open(os.path.join(directory, "raw"), "ab") as raw:
                raw.write(str(self.headers).encode() + body + b"\n")
            with open(os.path.join(directory, "series"), "a", encoding="utf-8") as kept:
                kept.writelines(line + "\n" for line in lines)

    def log_message(self, *_):
        pass


if __name__ == "__main__":
    port, directory = int(sys.argv[1]), sys.argv[2]
    os.makedirs(directory, exist_ok=True)
    http.server.ThreadingHTTPServer(("", port), Sink).serve_forever()
