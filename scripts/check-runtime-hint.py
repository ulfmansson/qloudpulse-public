#!/usr/bin/env python3
"""Checks that a pod's spec cannot leave the agent through runtimeHint, in what the chart renders.

  scripts/check-runtime-hint.py <file>...     each file is what `helm template qloudpulse-agent` wrote
  scripts/check-runtime-hint.py --self-test <file>
                                              the file has runtimeHint on: breaks its config in each way the rules
                                              below forbid, and fails if one of the broken configs passes

runtimeHint has the k8s_objects receiver list every pod, and that puts each pod's whole spec, literal environment
values included, on a log record inside the agent. The rules, for every pipeline with such a receiver in it:

  1. It ends in the connector alone: its only exporter is signal_to_metrics/runtime_hint, which is no exporter, and
     that connector takes nothing from a record but the names listed here.
  2. Its first step is redaction/runtime_hint, set exactly as FIRST_STEP says: a key that is not listed is dropped,
     and `value`, `command`, `args` and `annotations` are not listed. First means first: a processor that runs OTTL
     writes the whole record to the log at level debug before its first statement, so not even one that would drop the
     values may come before it.

  3. An image's name, which k8s_cluster puts beside each container's metrics, only answers whether it says Java. It
     becomes a label nowhere but in the two that `images` sets. And k8s_attributes reads no annotation: it writes what
     it knows of a pod to the log at level debug.

And for every config: no debug exporter, and none of the agent's own traces or metrics are sent. With runtimeHint off
none of its parts is there. A config this does not understand fails; it is never passed over.

Needs python3 and helm. Helm reads the YAML, so there is no YAML library to install.
"""
import copy
import json
import os
import re
import subprocess
import sys
import tempfile

LISTS_OBJECTS = {"k8s_objects", "k8sobjects"}  # the receiver's name, and the one it had before
PIPELINE = "logs/runtime_hint"
RECEIVER = "k8s_objects/runtime_hint"
CONNECTOR = "signal_to_metrics/runtime_hint"
VARIABLES = ("JAVA_TOOL_OPTIONS|JDK_JAVA_OPTIONS|_JAVA_OPTIONS|JAVA_OPTS|JAVA_HOME|CATALINA_OPTS|"
             "SPRING_PROFILES_ACTIVE")
FIRST_STEP = {
    "allow_all_keys": False,
    "allowed_keys": ["k8s.namespace.name", "metadata", "uid", "name", "spec", "containers", "env"],
    "allowed_values": [f"^({VARIABLES})$", "^[a-z0-9]([a-z0-9.-]*[a-z0-9])?$"],
    "blocked_values": ["(?s)^.*$"],
    "summary": "silent",
}
NOT_FINISHED = "status.phase!=Succeeded,status.phase!=Failed"
# Two lists that together are every pod, so that no more than one of them is in memory at a time.
LISTS = [("pod-template-hash", NOT_FINISHED), ("!pod-template-hash", NOT_FINISHED)]
IMAGE_STATEMENTS = re.compile(
    r'set\(attributes\["runtime_hint"\], "java"\) where metric\.name == "k8s\.container\.ready" and '
    r'|set\(attributes\["container_image_(name|tag)"\], resource\.attributes\["container\.image\.\1"\]\) '
    r'where metric\.name == "k8s\.container\.ready" and ')
TAKEN_FROM_THE_RESOURCE = ["k8s.namespace.name", "k8s.pod.uid", "k8s.pod.name", "k8s.container.name"]
TAKEN_FROM_THE_RECORD = ["runtime_hint"]


def kind(name):
    return name.split("/")[0]


def problems(config):
    """What is wrong with a Collector config, as a list of sentences. Empty when nothing is."""
    found = []
    receivers = config.get("receivers") or {}
    exporters = config.get("exporters") or {}
    connectors = config.get("connectors") or {}
    processors = config.get("processors") or {}
    service = config["service"]
    pipelines = service["pipelines"]

    lists = {name for name in receivers if kind(name) in LISTS_OBJECTS}
    # The receiver creator can start any receiver, so one may not hide there.
    for name, receiver in receivers.items():
        for inner in ((receiver or {}).get("receivers") or {}) if isinstance(receiver, dict) else {}:
            if kind(inner) in LISTS_OBJECTS:
                found.append(f"{name} starts {inner}, whose records no rule here follows")
    reads = {name for name, pipeline in pipelines.items() if lists & set(pipeline.get("receivers") or [])}

    for name in sorted(reads):
        pipeline = pipelines[name]
        ends = pipeline.get("exporters") or []
        if ends != [CONNECTOR]:
            found.append(f"rule 1: {name} ends in {ends}, not in {CONNECTOR} alone")
        for end in ends:
            if end in exporters or end not in connectors:
                found.append(f"rule 1: {name} ends in {end}, which is not a connector")
        steps = pipeline.get("processors") or []
        if not steps or steps[0] != "redaction/runtime_hint":
            found.append(f"rule 2: the first step of {name} is {steps[:1]}, not redaction/runtime_hint")
        if name != PIPELINE:
            found.append(f"{name} lists objects, and only {PIPELINE} may")
    if reads or lists:
        if processors.get("redaction/runtime_hint") != FIRST_STEP:
            found.append("rule 2: redaction/runtime_hint does not drop exactly what it has to: "
                         f"{processors.get('redaction/runtime_hint')}")
        if lists != {RECEIVER}:
            found.append(f"the receivers that list objects are {sorted(lists)}, not {RECEIVER} alone")
        listed = (receivers.get(RECEIVER) or {}).get("objects") or [{}]
        for one in listed:
            if one.get("name") != "pods" or one.get("mode") != "pull":
                found.append(f"{RECEIVER} reads {one}, and may only pull pods")
        if [(one.get("label_selector"), one.get("field_selector")) for one in listed] != LISTS:
            found.append(f"{RECEIVER} does not list every pod that has not finished, in two halves: {listed}")
        elif len({one.get("initial_delay") for one in listed}) != 2 or len({one.get("interval") for one in listed}) != 1:
            found.append(f"{RECEIVER} may have both lists in memory at once: {listed}")
        found += connector_problems(connectors)
        if set(connectors) != {CONNECTOR}:
            found.append(f"the connectors are {sorted(connectors)}, not {CONNECTOR} alone")
        fed = sorted(name for name, pipeline in pipelines.items() if CONNECTOR in (pipeline.get("receivers") or []))
        if fed != ["metrics"]:
            found.append(f"{CONNECTOR} feeds {fed}, not the metrics pipeline alone")
        if not reads:
            found.append("a receiver lists objects, and no pipeline has it")
    else:
        left = [name for part in (receivers, processors, connectors, exporters, pipelines) for name in part
                if "runtime_hint" in name]
        if left or connectors:
            found.append(f"nothing lists pods, and these are there: {left or sorted(connectors)}")

    for name, processor in processors.items():
        if kind(name) in ("k8s_attributes", "k8sattributes") and "annotations" in (processor.get("extract") or {}):
            found.append(f"rule 3: {name} reads annotations")
        for group in (processor.get("metric_statements") or []) if kind(name) == "transform" else []:
            for statement in group["statements"]:
                if "container.image" in statement and not IMAGE_STATEMENTS.match(statement):
                    found.append(f"rule 3: {name} does more with an image than say Java: {statement}")

    for name in exporters:
        if kind(name) != "prometheus_remote_write":
            found.append(f"there is an exporter that is not prometheus_remote_write: {name}")
    telemetry = service.get("telemetry") or {}
    if (telemetry.get("metrics") or {}).get("level") != "none" or "traces" in telemetry:
        found.append(f"the agent sends its own metrics or traces: {telemetry}")
    if (telemetry.get("logs") or {}) != {"level": "info"}:
        found.append(f"the agent's log is not at level info and on the console alone: {telemetry.get('logs')}")
    return found


def connector_problems(connectors):
    made = ((connectors.get(CONNECTOR) or {}).get("logs")) or []
    if set(connectors.get(CONNECTOR) or {}) != {"error_mode", "logs"} or len(made) != 1:
        return [f"rule 1: {CONNECTOR} does not make one metric from logs"]
    found = []
    metric = made[0]
    # Without the list the connector takes every attribute of the resource.
    if [one.get("key") for one in metric.get("include_resource_attributes") or []] != TAKEN_FROM_THE_RESOURCE:
        found.append(f"rule 1: {CONNECTOR} takes other names than {TAKEN_FROM_THE_RESOURCE}")
    if [one.get("key") for one in metric.get("attributes") or []] != TAKEN_FROM_THE_RECORD:
        found.append(f"rule 1: {CONNECTOR} takes other attributes than {TAKEN_FROM_THE_RECORD}")
    if metric.get("gauge") != {"value": "1"} or metric.get("name") != "k8s.container.runtime_hint":
        found.append(f"rule 1: {CONNECTOR} makes something other than k8s.container.runtime_hint = 1")
    return found


def config_of(path):
    """The Collector's config in a file of rendered objects, read by Helm: a chart of one template that prints it."""
    with open(path, encoding="utf-8") as file:
        documents = re.split(r"(?m)^---\s*$", file.read())
    held = [one for one in documents if re.search(r'(?m)^  name: "?qloudpulse-agent-config"?\s*$', one)]
    if len(held) != 1:
        raise SystemExit(f"check-runtime-hint: {path}: {len(held)} ConfigMaps named qloudpulse-agent-config, not one")
    with tempfile.TemporaryDirectory() as chart:
        os.mkdir(os.path.join(chart, "templates"))
        for name, text in {
            "Chart.yaml": "apiVersion: v2\nname: read\nversion: 0.0.0\n",
            "rendered.yaml": held[0],
            "templates/read.yaml": '{{ $m := .Files.Get "rendered.yaml" | fromYaml }}'
                                   'read: {{ index $m.data "config.yaml" | fromYaml | toJson | b64enc }}\n',
        }.items():
            with open(os.path.join(chart, name), "w", encoding="utf-8") as file:
                file.write(text)
        said = subprocess.run(["helm", "template", "read", chart], check=True, capture_output=True, text=True).stdout
    import base64
    config = json.loads(base64.b64decode(re.search(r"(?m)^read: (\S+)$", said).group(1)))
    if "Error" in config or "service" not in config:
        raise SystemExit(f"check-runtime-hint: {path}: the config could not be read: {config.get('Error')}")
    return config


def broken(config):
    """Each way to break the rules, as a name and the config broken that way."""
    pipeline = ("service", "pipelines", PIPELINE)
    first = ("processors", "redaction/runtime_hint")
    metric = ("connectors", CONNECTOR, "logs", 0)
    labels = ("processors", "transform/labels", "metric_statements", 0, "statements")

    def at(root, path):
        for part in path:
            root = root[part]
        return root

    def broke(name, change):
        changed = copy.deepcopy(config)
        change(changed)
        return name, changed

    def put(path, value):
        return lambda c: at(c, path[:-1]).__setitem__(path[-1], value)

    steps = at(config, pipeline)["processors"]
    remote = "prometheus_remote_write"
    yield broke("rule 1: an exporter beside the connector", put(pipeline + ("exporters",), [CONNECTOR, remote]))
    yield broke("rule 1: an exporter in place of the connector", put(pipeline + ("exporters",), [remote]))
    yield broke("rule 1: the connector takes the whole resource",
                lambda c: at(c, metric).pop("include_resource_attributes"))
    yield broke("rule 1: the connector takes one attribute more",
                lambda c: at(c, metric)["attributes"].append({"key": "env"}))
    yield broke("rule 1: a second connector", put(("connectors", "forward"), {}))
    yield broke("rule 1: a second pipeline lists the pods",
                put(("service", "pipelines", "logs/other"), {"receivers": [RECEIVER], "exporters": [remote]}))
    yield broke("rule 1: a debug exporter", put(("exporters", "debug"), {"verbosity": "detailed"}))
    yield broke("rule 2: no first step", put(pipeline + ("processors",), steps[1:]))
    yield broke("rule 2: no steps", lambda c: at(c, pipeline).pop("processors"))
    yield broke("rule 2: another step first", put(pipeline + ("processors",), [steps[1], steps[0], *steps[2:]]))
    yield broke("rule 2: the memory limiter first", put(pipeline + ("processors",), ["memory_limiter", *steps]))
    yield broke("rule 2: the values are kept", lambda c: at(c, first)["allowed_keys"].append("value"))
    yield broke("rule 2: the annotations are kept", lambda c: at(c, first)["allowed_keys"].append("annotations"))
    yield broke("rule 2: every key is kept", put(first + ("allow_all_keys",), True))
    yield broke("rule 2: a key passes by pattern", put(first + ("ignored_key_patterns",), ["^v"]))
    yield broke("rule 2: every variable's name is kept", put(first + ("allowed_values",), [".*"]))
    yield broke("rule 2: the first step says what it dropped", put(first + ("summary",), "debug"))
    yield broke("the receiver under its old name", lambda c: (
        c["receivers"].__setitem__("k8sobjects", c["receivers"].pop(RECEIVER)),
        at(c, pipeline).__setitem__("receivers", ["k8sobjects"]),
        at(c, pipeline).__setitem__("exporters", [remote])))
    yield broke("the receiver inside the receiver creator",
                put(("receivers", "receiver_creator", "receivers", "k8s_objects"), {"rule": "true"}))
    yield broke("the receiver lists Secrets", put(("receivers", RECEIVER, "objects"), [{"name": "secrets"}]))
    yield broke("half of the pods are not listed", lambda c: c["receivers"][RECEIVER]["objects"].pop())
    yield broke("both halves at once",
                lambda c: c["receivers"][RECEIVER]["objects"][1].__setitem__("initial_delay", "30s"))
    yield broke("rule 3: an image's name on every series", lambda c: at(c, labels).append(
        'set(attributes["image"], resource.attributes["container.image.name"])'))
    yield broke("rule 3: an image's name as the answer", lambda c: at(c, labels).append(
        'set(attributes["runtime_hint"], resource.attributes["container.image.name"]) where '
        'metric.name == "k8s.container.ready"'))
    yield broke("rule 3: annotations", put(("processors", "k8s_attributes", "extract", "annotations"),
                                          [{"key": "instrumentation.opentelemetry.io/inject-java", "from": "pod"}]))
    yield broke("the log at level debug", put(("service", "telemetry", "logs", "level"), "debug"))
    yield broke("the agent's own traces", put(("service", "telemetry", "traces"), {"level": "basic"}))


def main(arguments):
    if arguments[:1] == ["--self-test"]:
        config = config_of(arguments[1])
        if PIPELINE not in config["service"]["pipelines"] or problems(config):
            raise SystemExit(f"check-runtime-hint: {arguments[1]} is not a good config with runtimeHint on")
        passed = [name for name, changed in broken(config) if not problems(changed)]
        if passed:
            raise SystemExit("check-runtime-hint: these broken configs passed: " + "; ".join(passed))
        print(f"each of {len(list(broken(config)))} broken configs is refused")
        return
    if not arguments:
        raise SystemExit(__doc__)
    failed = False
    for path in arguments:
        config = config_of(path)
        found = problems(config)
        on = "on " if PIPELINE in config["service"]["pipelines"] else "off"
        print(f"{'REFUSED' if found else 'holds  '}   runtimeHint {on}  {os.path.basename(path)}")
        for one in found:
            print(f"    {one}")
        failed = failed or bool(found)
    if failed:
        raise SystemExit("check-runtime-hint: a pod's spec could leave the agent")


if __name__ == "__main__":
    main(sys.argv[1:])
