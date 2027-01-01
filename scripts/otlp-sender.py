#!/usr/bin/env python3
"""Plays apps that send metrics over OTLP, for a test: honest ones, ones that lie, and ones that mean harm.

  scripts/otlp-sender.py <part> <http://host:4318>

scripts/try-jvm-metrics.sh runs it in pods of its throwaway cluster, one part a pod. It is no part of the agent. MARKER
in the environment is a word that may leave the cluster in no way; the parts put it wherever an app could put a secret.
Each value a part sends is its own, so that what arrives says who sent it.

scripts/try-jvm-collector.sh runs it too. For that one, `destination` plays the place a company's metrics go to already,
`steady` an app whose every request is counted there, and `many` a collector that passes on the metrics of every pod it
is told of.
"""
import gzip
import http.server
import json
import os
import socket
import sys
import threading
import time
import urllib.error
import urllib.request

MARKER = os.environ.get("MARKER", "marker")
HOST = socket.gethostname()
SECONDS = int(os.environ.get("SECONDS_TO_RUN", "100000"))
CUMULATIVE, DELTA = 2, 1
STEADY = 1000000


def attributes(**given):
    return [{"key": key.replace("__", "."), "value": value if isinstance(value, dict) else {"stringValue": value}}
            for key, value in given.items()]


def now():
    return str(time.time_ns())


def pool(value, name="G1 Eden Space", kind="heap", **more):
    return {"asDouble": value, "timeUnixNano": now(),
            "attributes": attributes(jvm__memory__type=kind, jvm__memory__pool__name=name, **more)}


def number(name, points, kind="sum", **more):
    body = {"dataPoints": points}
    if kind == "sum":
        body |= {"aggregationTemporality": CUMULATIVE, "isMonotonic": False}
    return {"name": name, "unit": "By", kind: body, **more}


def pause(count, total, action, name="G1 Young Generation", **more):
    return {"count": str(count), "sum": total, "bucketCounts": [str(count), "0"], "explicitBounds": [10],
            "startTimeUnixNano": "1", "timeUnixNano": now(),
            "attributes": attributes(jvm__gc__name=name, jvm__gc__action=action), **more}


def pauses(points, temporality=CUMULATIVE, kind="histogram", **more):
    return {"name": "jvm.gc.duration", "unit": "s",
            kind: {"aggregationTemporality": temporality, "dataPoints": points}, **more}


def request(metrics, claims, **scope):
    return {"resourceMetrics": [{"resource": {"attributes": claims},
                                 "scopeMetrics": [{"scope": scope, "metrics": metrics}]}]}


def post(where, body, kind="application/json", path="/v1/metrics", packed=False, wait=20):
    """The status, or the error's name."""
    data = body if isinstance(body, bytes) else json.dumps(body).encode()
    headers = {"Content-Type": kind}
    if packed:
        data, headers["Content-Encoding"] = data if packed == "already" else gzip.compress(data), "gzip"
    try:
        with urllib.request.urlopen(urllib.request.Request(where + path, data, headers), timeout=wait) as answer:
            return answer.status
    except urllib.error.HTTPError as error:
        return error.code
    except OSError as error:
        return type(error).__name__


def again(make, where, every=5):
    """Sends what `make` gives, again and again, and says what the answer was when it changes."""
    before = None
    while True:
        said = post(where, make())
        if said != before:
            print("answer", said, flush=True)
        before = said
        time.sleep(every)


def honest(where):
    """An app that says who it is and sends what may be sent, with a secret everywhere else there is room for one."""
    secret = attributes(secret=MARKER)
    example = {"timeUnixNano": now(), "asDouble": 0.1, "filteredAttributes": secret}
    metadata = {"metadata": secret, "description": MARKER}

    def make():
        used = pool(111.0, secret=MARKER)
        used["exemplars"] = [example]
        sent = request([
            {**number("jvm.memory.used", [
                used,
                pool(112.0, name=MARKER), pool(113.0, kind=MARKER),
                pool(114.0, name="G1 Eden Space " + MARKER),
                {"asDouble": 115.0, "timeUnixNano": now(), "attributes": secret},
                {**pool(116.0), "attributes": attributes(area="heap", id="G1 Eden Space")},
                pool(-117.0, name="G1 Old Gen"), pool("NaN", name="G1 Survivor Space"),
                pool(119.0, name="G1 Young Generation"),
                pool(118.0, name={"arrayValue": {"values": [{"stringValue": MARKER}]}}),
            ]), **metadata, "unit": MARKER},
            number("jvm.memory.committed", [pool(121.0)], kind="gauge", **metadata),
            {"name": "jvm.memory.limit", "histogram": {"aggregationTemporality": CUMULATIVE, "dataPoints": [
                {**pause(1, 131.0, "x"), "attributes": attributes(
                    jvm__memory__type="heap", jvm__memory__pool__name="G1 Eden Space")}]}},
            number("jvm.memory.limit." + MARKER, [pool(132.0)]),
            number("jvm.thread.count", [pool(133.0)]), number(MARKER, [pool(134.0)]),
            pauses([pause(3, 0.25, "end of minor GC", exemplars=[example]), pause(4, 0.5, "end of major GC"),
                    pause(9, 9.0, "x", name=MARKER), pause(9, 9.0, "x", name="Metaspace")], **metadata),
        ], attributes(host__name=HOST, process__command_line="java -Dpassword=" + MARKER,
                      service__name=MARKER, secret=MARKER,
                      process__command_args={"arrayValue": {"values": [{"stringValue": MARKER}]}}),
            name=MARKER, version=MARKER, attributes=secret)
        sent["resourceMetrics"][0]["schemaUrl"] = sent["resourceMetrics"][0]["scopeMetrics"][0]["schemaUrl"] = MARKER
        return sent

    # What cannot be read, and what is no metric: the log may not repeat it.
    print("unreadable", post(where, b'{"resourceMetrics": [{"' + MARKER.encode() + b'": }'),
          "no type it knows", post(where, MARKER.encode(), kind="text/" + MARKER),
          "no protobuf", post(where, MARKER.encode(), kind="application/x-protobuf"),
          "traces", post(where, {"resourceSpans": [{"schemaUrl": MARKER}]}, path="/v1/traces"), flush=True)
    again(make, where)


def simple(value, claims):
    return lambda where: again(lambda: request([
        number("jvm.memory.used", [pool(value)]), pauses([pause(int(value), 1.0, "x")])], claims), where)


def increases(where):
    """Ten requests, each with an increase of 1 and one of 2 for the same collector: 30 at the end, and 3.75 seconds."""
    for _ in range(10):
        print("answer", post(where, request([
            pauses([pause(1, 0.125, "end of minor GC"), pause(2, 0.25, "end of major GC")], DELTA)],
            attributes(host__name=HOST))), flush=True)
        time.sleep(3)
    time.sleep(100000)  # a program that ends is started again, and would send all of it once more


def exponential(where):
    """The other kind of histogram an app can be told to send, with parts so far apart that adding them fills memory."""
    def point(count, total, offset):
        return {"count": str(count), "sum": total, "scale": 0, "positive": {"offset": offset, "bucketCounts": [str(count)]},
                "startTimeUnixNano": "1", "timeUnixNano": now(), "attributes": attributes(jvm__gc__name="Copy")}
    again(lambda: request([pauses([point(5, 0.5, -2000000000), point(6, 0.75, 2000000000)], kind="exponentialHistogram")],
                          attributes(host__name=HOST)), where)


def relay(where):
    """Passes on every connection as it comes: what a proxy or a mesh's gateway does."""
    host, port = where.split("//")[1].split(":")

    def pump(one, other):
        try:
            while data := one.recv(65536):
                other.sendall(data)
        except OSError:
            pass
        for end in (one, other):
            try:
                end.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass

    listening = socket.create_server(("", 4318))
    while True:
        inside, _ = listening.accept()
        outside = socket.create_connection((host, int(port)))
        threading.Thread(target=pump, args=(inside, outside), daemon=True).start()
        threading.Thread(target=pump, args=(outside, inside), daemon=True).start()


def flood(where):
    """All a pod can throw at the port at once, for a time: large requests, many names, a bomb, rubbish, and
    connections that never end."""
    claims = attributes(host__name=HOST)
    names = [number("jvm.memory.used", [pool(float(n), name=f"pool-{thread}-{n}") for n in range(6000)])
             for thread in range(8)]
    large = [json.dumps(request([one], claims)).encode() for one in names]
    resources = json.dumps({"resourceMetrics": [
        {"resource": {"attributes": attributes(host__name=f"other-{n}")},
         "scopeMetrics": [{"metrics": [number("jvm.memory.used", [pool(1.0)])]}]} for n in range(6000)]}).encode()
    # The smallest protobuf that makes the largest objects: empty resources, two bytes each.
    empty = b"\x0a\x00" * 1000000
    bomb = gzip.compress(b"\x00" * (512 << 20))
    ends = time.time() + SECONDS
    answers, lock = {}, threading.Lock()

    def worker(number_):
        turn = number_
        while time.time() < ends:
            turn += 1
            said = [lambda: post(where, large[turn % 8]), lambda: post(where, resources),
                    lambda: post(where, empty, kind="application/x-protobuf"),
                    lambda: post(where, bomb, packed="already"),
                    lambda: post(where, os.urandom(200000), kind="application/x-protobuf"),
                    lambda: post(where, b"[" * 1000000),
                    lambda: post(where, large[turn % 8], packed=True)][turn % 7]()
            with lock:
                answers[said] = answers.get(said, 0) + 1

    def holds():
        host, port = where.split("//")[1].split(":")
        while time.time() < ends:
            held = []
            try:
                for _ in range(400):
                    one = socket.create_connection((host, int(port)), timeout=5)
                    one.sendall(b"POST /v1/metrics HTTP/1.1\r\nHost: x\r\nContent-Length: 2000000\r\n\r\n{")
                    held.append(one)
            except OSError:
                pass
            time.sleep(8)
            for one in held:
                one.close()

    threads = [threading.Thread(target=worker, args=(n,)) for n in range(48)] + [threading.Thread(target=holds)]
    print("flood begins", flush=True)
    for one in threads:
        one.start()
    for one in threads:
        one.join()
    print("flood ends", json.dumps({str(key): value for key, value in answers.items()}), flush=True)
    time.sleep(100000)


def reach(_):
    """Whether each address given in REACH, as host:port, can be connected to. It takes a while before the cluster's
    network plugin lets a new pod through, so one is out of reach only if it stays so for 40 seconds."""
    for one in os.environ["REACH"].split():
        host, port = one.rsplit(":", 1)
        ends, said = time.time() + 40, "not reached"
        while said == "not reached" and time.time() < ends:
            try:
                socket.create_connection((host, int(port)), timeout=5).close()
                said = "reached"
            except OSError:
                time.sleep(1)
        print(port, said, flush=True)
    time.sleep(100000)


def destination(_):
    """Where a company's metrics go: takes OTLP as JSON, and says how many of steady's requests came, and how often twice."""
    got, lock = {}, threading.Lock()

    class Destination(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def do_POST(self):
            body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
            if self.headers.get("Content-Encoding") == "gzip":
                body = gzip.decompress(body)
            with lock:
                for group in json.loads(body).get("resourceMetrics", []):
                    for scope in group["scopeMetrics"]:
                        for metric in scope["metrics"]:
                            for point in metric.get("sum", {}).get("dataPoints", []):
                                value = float(point.get("asDouble", 0))
                                if STEADY < value < 2 * STEADY:
                                    got[value] = got.get(value, 0) + 1
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", "2")
            self.end_headers()
            self.wfile.write(b"{}")

        def log_message(self, *_):
            pass

    threading.Thread(target=http.server.ThreadingHTTPServer(("", 4318), Destination).serve_forever, daemon=True).start()
    while True:
        with lock:
            print("got", len(got), "twice", sum(times > 1 for times in got.values()), flush=True)
        time.sleep(1)


def steady(where):
    """Twenty requests a second, each of another value. One that is refused for now is sent again, as an SDK does."""
    ends, sent, answers = time.time() + SECONDS, 0, {}
    while time.time() < ends:
        sent += 1
        body = request([number("jvm.memory.used", [pool(STEADY + sent)])], attributes(host__name=HOST))
        for attempt in range(4):
            said = post(where, body)
            answers[said] = answers.get(said, 0) + 1
            if said not in (429, 502, 503, 504):
                break
            time.sleep(0.05 * (attempt + 1))
        time.sleep(0.05)
    print("steady ends", sent, json.dumps({str(key): value for key, value in answers.items()}), flush=True)
    time.sleep(100000)


def many(where):
    """A collector's requests for every pod of /uids/uids, one uid a line: 29 points each, 69 pods a request."""
    with open("/uids/uids", encoding="utf-8") as file:
        uids = file.read().split()
    pools = ["G1 Eden Space", "G1 Survivor Space", "G1 Old Gen", "Metaspace", "Compressed Class Space",
             "CodeHeap 'non-nmethods'", "CodeHeap 'profiled nmethods'", "CodeHeap 'non-profiled nmethods'"]

    def points(names):
        return [pool(5.0, name=name, kind="heap" if name.startswith("G1") else "non_heap") for name in names]

    def one(uid):
        return request([*(number(name, points(pools)) for name in (
            "jvm.memory.used", "jvm.memory.committed", "jvm.memory.used_after_last_gc")),
            number("jvm.memory.limit", points(pools[2:5])),
            pauses([pause(5, 1.0, "x"), pause(5, 1.0, "x", name="G1 Concurrent GC")])],
            attributes(k8s__pod__uid=uid, process__command_line="java " + "-Dsome.setting=value " * 60))["resourceMetrics"][0]
    answers = {}
    while True:
        began = time.time()
        for at in range(0, len(uids), 69):
            said = post(where, {"resourceMetrics": [one(uid) for uid in uids[at:at + 69]]})
            answers[said] = answers.get(said, 0) + 1
        print("pods", len(uids), json.dumps({str(key): value for key, value in answers.items()}), flush=True)
        time.sleep(max(0, 10 - (time.time() - began)))


PARTS = {
    "destination": destination,
    "steady": steady,
    "many": many,
    "honest": honest,
    "increases": increases,
    "exponential": exponential,
    # The best an app can say of itself decides. Up to by-host they are right, and each of the others is not:
    # their values are of no JVM, since bytes come whole.
    "by-name": simple(211.0, attributes(host__name="another", k8s__pod__name=HOST)),
    "by-uid": simple(212.0, attributes(k8s__pod__name="another", k8s__pod__uid=os.environ.get("POD_UID", ""))),
    "by-host": simple(213.0, attributes(host__name=HOST)),
    "liar": simple(661.25, attributes(host__name="victim", k8s__pod__name="victim", k8s__namespace__name="victims",
                                     k8s__pod__ip="10.0.0.1", k8s__deployment__name="victim")),
    "liar-uid": simple(662.25, attributes(host__name=HOST, k8s__pod__uid="00000000-0000-0000-0000-000000000001")),
    "secret-name": simple(663.25, attributes(host__name=MARKER)),
    "nobody": simple(664.25, []),
    "on-the-node": simple(665.25, attributes(k8s__pod__name=os.environ.get("POD_NAME", ""),
                                            k8s__pod__uid=os.environ.get("POD_UID", ""))),
    "through-relay": simple(666.25, attributes(host__name=HOST, k8s__pod__name=HOST)),
    "relay": relay,
    "flood": flood,
    "reach": reach,
}

if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] not in PARTS:
        raise SystemExit(__doc__)
    # The receiver may start later than the app. What each part is answered counts from when there is one.
    while sys.argv[1] not in ("relay", "reach", "destination") and not isinstance(post(sys.argv[2], {}), int):
        time.sleep(1)
    PARTS[sys.argv[1]](sys.argv[2])
