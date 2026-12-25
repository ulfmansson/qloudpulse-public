#!/usr/bin/env python3
"""Checks that a pod's spec cannot leave the agent through runtimeHint, in what the chart renders.

  scripts/check-runtime-hint.py <file>...     each file is what `helm template qloudpulse-agent` wrote
  scripts/check-runtime-hint.py --self-test <file>
                                              the file has runtimeHint on: breaks its config in each way the rules
                                              below forbid, and fails if one of the broken configs passes, or is
                                              refused by another rule than the one it breaks

runtimeHint has the k8s_objects receiver list every pod, and that puts each pod's whole spec, literal environment
values included, on a log record inside the agent. The rules, for every pipeline with such a receiver in it:

  1. It ends in the connector alone: its only exporter is signal_to_metrics/runtime_hint, which is no exporter, and
     that connector takes nothing from a record but the names listed here.
  2. Its first step is redaction/runtime_hint, set exactly as FIRST_STEP says: a key that is not listed is dropped,
     and `value`, `command`, `args` and `annotations` are not listed. First means first: a processor that runs OTTL
     writes the whole record to the log at level debug before its first statement, so not even one that would drop the
     values may come before it.

  3. An image's name, which k8s_cluster puts beside each container's metrics, only answers whether it says Java or
     .NET. It becomes a label nowhere but in the two that `images` sets. And k8s_attributes reads no annotation: it
     writes what it knows of a pod to the log at level debug.
  4. The answer is one of two words, "java" or "dotnet", written out in the config: runtime_hint is set by the
     statements this expects, each to its word, and by no other. Within each of the two series Java comes first and
     .NET is set only where Java is not, so a container that says both is Java. And k8s.container.ready is kept, without
     `images`, for exactly the images one of its two statements marks. With workloadState on it is kept of a container
     that is not ready too, so what decides is a filter after the mark is set, and it looks for the mark itself.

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
JAVA_VARIABLES = ["JAVA_TOOL_OPTIONS", "JDK_JAVA_OPTIONS", "_JAVA_OPTIONS", "JAVA_OPTS", "JAVA_HOME", "CATALINA_OPTS",
                  "SPRING_PROFILES_ACTIVE"]
DOTNET_VARIABLES = ["ASPNETCORE_ENVIRONMENT", "DOTNET_ENVIRONMENT", "ASPNETCORE_URLS", "ASPNETCORE_HTTP_PORTS",
                    "DOTNET_gcServer", "DOTNET_GCHeapHardLimit", "DOTNET_GCHeapHardLimitPercent",
                    "CORECLR_ENABLE_PROFILING", "DOTNET_STARTUP_HOOKS"]
FIRST_STEP = {
    "allow_all_keys": False,
    "allowed_keys": ["k8s.namespace.name", "metadata", "uid", "name", "spec", "containers", "env"],
    "allowed_values": [f"^({'|'.join(JAVA_VARIABLES + DOTNET_VARIABLES)})$", "^[a-z0-9]([a-z0-9.-]*[a-z0-9])?$"],
    "blocked_values": ["(?s)^.*$"],
    "summary": "silent",
}
NOT_FINISHED = "status.phase!=Succeeded,status.phase!=Failed"
# Two lists that together are every pod, so that no more than one of them is in memory at a time.
LISTS = [("pod-template-hash", NOT_FINISHED), ("!pod-template-hash", NOT_FINISHED)]
JAVA_IMAGE = 'set(attributes["runtime_hint"], "java") where metric.name == "k8s.container.ready" and '
DOTNET_IMAGE = ('set(attributes["runtime_hint"], "dotnet") where metric.name == "k8s.container.ready" and '
                'attributes["runtime_hint"] == nil and ')
IS_READY = 'metric.name == "k8s.container.ready"'
# workloadState's filter, which scripts/check-workload-state.py tries on figures.
READY_STEP = "filter/workload_state_ready"
READY_UNMARKED = f'{IS_READY} and value_int != 0 and attributes["runtime_hint"] == nil'
# What a condition on an image's name may be made of: it is matched against patterns, and nothing else is done with it.
IMAGE_CONDITION = re.compile(
    r'\((?:IsMatch\(resource\.attributes\["container\.image\.name"\], "[^"]*"\)|[() ]|and|or|not)+\)')
IMAGE_STATEMENTS = re.compile(
    r'set\(attributes\["container_image_(name|tag)"\], resource\.attributes\["container\.image\.\1"\]\) '
    r'where metric\.name == "k8s\.container\.ready" and ')
# The step that turns the variables' names into the answer, whole. A statement more could put a name in its place.
ANSWER = [
    'set(attributes["k8s.container.name"], body["name"])',
    'set(cache["env"], SliceToMap(body["env"], ["name"], ["name"])) where body["env"] != nil',
    *(f'set(attributes["runtime_hint"], "java") where cache["env"] != nil and cache["env"]["{name}"] != nil'
      for name in JAVA_VARIABLES),
    *('set(attributes["runtime_hint"], "dotnet") where attributes["runtime_hint"] == nil and cache["env"] != nil and '
      f'cache["env"]["{name}"] != nil' for name in DOTNET_VARIABLES),
    'set(body, "")',
]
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
            found.append(f"rule 1: the connectors are {sorted(connectors)}, not {CONNECTOR} alone")
        fed = sorted(name for name, pipeline in pipelines.items() if CONNECTOR in (pipeline.get("receivers") or []))
        if fed != ["metrics"]:
            found.append(f"{CONNECTOR} feeds {fed}, not the metrics pipeline alone")
        if not reads:
            found.append("a receiver lists objects, and no pipeline has it")
        found += answer_problems(processors, (pipelines.get("metrics") or {}).get("processors") or [])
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
                if "container.image" in statement and not (IMAGE_STATEMENTS.match(statement) or marks(statement)):
                    found.append(f"rule 3: {name} does more with an image than say Java or .NET: {statement}")

    for name in exporters:
        if kind(name) != "prometheus_remote_write":
            found.append(f"rule 1: there is an exporter that is not prometheus_remote_write: {name}")
    telemetry = service.get("telemetry") or {}
    if (telemetry.get("metrics") or {}).get("level") != "none" or "traces" in telemetry:
        found.append(f"the agent sends its own metrics or traces: {telemetry}")
    if (telemetry.get("logs") or {}) != {"level": "info"}:
        found.append(f"the agent's log is not at level info and on the console alone: {telemetry.get('logs')}")
    return found


def marks(statement):
    """For a statement that marks an image: the word it sets, and its condition on the image's name. None for others."""
    for word, begins in (("java", JAVA_IMAGE), ("dotnet", DOTNET_IMAGE)):
        if statement.startswith(begins) and IMAGE_CONDITION.fullmatch(statement[len(begins):]):
            return word, statement[len(begins):]
    return None


def answer_problems(processors, steps):
    found = []
    step = (processors.get("transform/runtime_hint_container") or {}).get("log_statements") or []
    said = [statement for group in step for statement in group.get("statements") or []]
    if said != ANSWER or len(step) != 1 or set(step[0]) != {"context", "statements"}:
        strange = [one for one in said if one not in ANSWER] or [one for one in ANSWER if one not in said]
        found.append(f"rule 4: transform/runtime_hint_container does not say Java, then .NET, and no more: {strange}")
    # Every statement that names the label, wherever it is.
    setting = []
    for name, processor in processors.items():
        if kind(name) != "transform" or name == "transform/runtime_hint_container":
            continue
        for part, groups in processor.items():
            for group in groups if part.endswith("_statements") else []:
                setting += [(name, group, one) for one in group.get("statements") or [] if "runtime_hint" in one]
    words = [marks(one) for _, _, one in setting]
    if [word and word[0] for word in words] != ["java", "dotnet"] or any(
            name != "transform/labels" or set(group) != {"context", "statements"} for name, group, _ in setting):
        found.append("rule 4: an image's name does not say Java, then .NET where it is not Java, and no more: "
                     f"{[one for _, _, one in setting]}")
        return found
    kept = [one for one in processors["filter/only_cost_metrics"]["metrics"]["metric"] if IS_READY in one]
    images = any('attributes["container_image_name"]' in one for group in
                 processors["transform/labels"]["metric_statements"] for one in group["statements"])
    later = READY_STEP in processors
    if later:
        after_the_mark = READY_STEP in steps and steps.index(READY_STEP) > steps.index("transform/labels")
        does = processors[READY_STEP].get("metrics")
        if images or not after_the_mark or does != {"datapoint": [READY_UNMARKED]}:
            found.append(f"rule 4: {READY_STEP} does not drop exactly the ready containers without a mark: {does}")
    if kept != ([] if images or later else [f"{IS_READY} and not ({words[0][1]} or {words[1][1]})"]):
        found.append(f"rule 4: k8s.container.ready is not kept for exactly the images that are marked: {kept}")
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
    answer = ("processors", "transform/runtime_hint_container", "log_statements", 0, "statements")
    ready = ("processors", "filter/only_cost_metrics", "metrics", "metric")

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
    yield broke("rule 3: an image's name in the .NET statement", lambda c: at(c, labels).__setitem__(
        slice(None), [one.replace('"dotnet")', 'resource.attributes["container.image.name"])') for one in at(c, labels)]))
    yield broke("rule 3: an image's name in the .NET statement's condition", lambda c: at(c, labels).__setitem__(
        slice(None), [one + ' and set(attributes["i"], resource.attributes["container.image.name"])'
                      if '"dotnet")' in one else one for one in at(c, labels)]))
    dotnet = [one for one in at(config, answer) if '"dotnet")' in one]
    java = [one for one in at(config, answer) if '"java")' in one]

    def swap(path, old, new):
        """Every statement at the path with the text in it changed; an error where there is nothing to change."""
        def change(c):
            before = at(c, path)
            after = [one.replace(old, new) for one in before]
            if after == before:
                raise SystemExit(f"check-runtime-hint: nothing to break: {old}")
            before[:] = after
        return change

    not_java = 'attributes["runtime_hint"] == nil and '
    yield broke("rule 4: a variable's name as the answer", lambda c: at(c, answer).insert(
        -1, 'set(attributes["runtime_hint"], body["env"][0]["name"])'))
    yield broke("rule 4: a variable's name as the .NET answer", swap(answer, '"dotnet")', 'cache["env"])'))
    yield broke("rule 4: another word", swap(answer, '"dotnet")', '".net")'))
    yield broke("rule 4: another word for an image", swap(labels, '"dotnet")', '".net")'))
    yield broke("rule 4: the body is kept", lambda c: at(c, answer).pop())
    yield broke("rule 4: a .NET variable is not looked for", lambda c: at(c, answer).remove(dotnet[-1]))
    yield broke("rule 4: a Java variable is not looked for", lambda c: at(c, answer).remove(java[-1]))
    yield broke("rule 4: a variable the first step does not let through", lambda c: at(c, answer).insert(
        -1, dotnet[-1].replace("DOTNET_STARTUP_HOOKS", "DOTNET_NOLOGO")))
    yield broke("rule 2: the first step masks the .NET variables", lambda c: at(c, first)["allowed_values"].__setitem__(
        0, f"^({'|'.join(JAVA_VARIABLES)})$"))
    yield broke("rule 4: a variable of each is .NET", swap(answer, not_java, ""))
    yield broke("rule 4: an image of each is .NET", swap(labels, not_java, ""))
    yield broke("rule 4: .NET before Java, by a variable", lambda c: at(c, answer).__setitem__(
        slice(2, -1), dotnet + java))
    yield broke("rule 4: .NET before Java, by an image", lambda c: at(c, labels).insert(
        0, at(c, labels).pop(next(i for i, one in enumerate(at(c, labels)) if '"dotnet")' in one))))
    yield broke("rule 4: no image is .NET", lambda c: at(c, labels).__setitem__(
        slice(None), [one for one in at(c, labels) if '"dotnet")' not in one]))
    yield broke("rule 4: the label in another step", lambda c: at(
        c, ("processors", "transform/runtime_hint_pod", "log_statements", 0, "statements")).append(
        'set(attributes["runtime_hint"], body["metadata"]["name"])'))
    if any(IS_READY in one for one in at(config, ready)):  # not with `images` on, which keeps every container's
        yield broke("rule 4: the .NET images are marked and dropped", swap(ready, " or (IsMatch", " and (IsMatch"))
        yield broke("rule 4: every container is kept", lambda c: at(c, ready).pop())
    if READY_STEP in config["processors"]:
        last, order = ("processors", READY_STEP, "metrics", "datapoint"), ("service", "pipelines", "metrics", "processors")
        yield broke("rule 4: the marked containers are dropped", swap(last, ' and attributes["runtime_hint"] == nil', ""))
        yield broke("rule 4: every ready container is kept", lambda c: at(c, last).pop())
        yield broke("rule 4: the filter is in no pipeline", lambda c: at(c, order).remove(READY_STEP))
        yield broke("rule 4: the filter comes before the mark", lambda c: at(c, order).insert(
            1, at(c, order).pop(at(c, order).index(READY_STEP))))
    yield broke("rule 3: annotations", put(("processors", "k8s_attributes", "extract", "annotations"),
                                          [{"key": "instrumentation.opentelemetry.io/inject-java", "from": "pod"}]))
    yield broke("the log at level debug", put(("service", "telemetry", "logs", "level"), "debug"))
    yield broke("the agent's own traces", put(("service", "telemetry", "traces"), {"level": "basic"}))


def main(arguments):
    if arguments[:1] == ["--self-test"]:
        config = config_of(arguments[1])
        if PIPELINE not in config["service"]["pipelines"] or problems(config):
            raise SystemExit(f"check-runtime-hint: {arguments[1]} is not a good config with runtimeHint on")
        tried = [(name, problems(changed)) for name, changed in broken(config)]
        passed = [name for name, found in tried if not found]
        if passed:
            raise SystemExit("check-runtime-hint: these broken configs passed: " + "; ".join(passed))
        rule = re.compile(r"rule \d:")
        others = [name for name, found in tried
                  if rule.match(name) and not any(one.startswith(rule.match(name).group()) for one in found)]
        if others:
            raise SystemExit("check-runtime-hint: these were refused, and not by their own rule: " + "; ".join(others))
        print(f"each of {len(tried)} broken configs is refused, by the rule it breaks")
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
