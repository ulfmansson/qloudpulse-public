#!/usr/bin/env python3
"""Checks what the OTLP receiver of jvm.enabled lets in and sends on, in what the chart renders.

  scripts/check-jvm-metrics.py <file>...      each file is what `helm template qloudpulse-agent` wrote
  scripts/check-jvm-metrics.py --self-test <file>
                                              the file has jvm.enabled and networkPolicy.enabled on, with jvm.collector
                                              or without: breaks it in each
                                              way the rules below forbid, and fails if one of the broken ones passes, or
                                              is refused by another rule than the one it breaks

A company's own apps send to the receiver, and any pod in the cluster can. The rules:

  1. With jvm.enabled off nothing of it is there: no port, no Service, no pod, no role.
  2. metrics/received is the only pipeline that sees what an app sent. It has the OTLP receiver alone, over HTTP, with a
     limit on what one request may hold, and it ends in the connector alone. It takes exactly the steps of RECEIVED, in
     that order, and none of them runs OTTL: at log level debug a statement or a condition writes the whole record to
     the log before it is run, the app's command line and environment with it.
  3. Five metrics are let in, by name, and three attributes. An attribute has one of the values the JVMs are known to
     give that attribute, or its point is dropped.
  4. Which pod it is comes from the connection's address and from nothing else. What the app says of itself is hashed,
     and only drops what does not agree. What is on no pod is dropped.
  5. The connector makes new metrics, with the names, units, resource attributes and attributes written here.
  6. metrics/sent takes exactly the steps of SENT, and has prometheus_remote_write alone. The receiver's log is at
     level info on the console alone, and it sends no metrics or traces of its own.
  7. The receiver's pod is apart from the agent's: the port and the Service lead to it alone, it has a limit on CPU and
     memory, its role reads pods and no more (namespaces too with environmentNamespaceLabel), and the agent's own
     config has no receiver that anything connects to. Its NetworkPolicy, when there is one, lets in the one port.
  8. Without jvm.collector there is no second way in. With it there is one, metrics/collector, on a port of its own, in
     exactly the steps of PASSED_ON, none of which runs OTTL. Of what comes in there only the three attributes and a pod's
     uid in the form of one are kept. The pod that sends is found by the connection's address, in the named namespace
     alone, and has to be of the named workload. The pod the figures are of is found by the uid, and has to be there. The
     rules above hold for port 4318 as they do without it.

A config this does not understand fails; it is never passed over.

Needs python3 and helm. Helm reads the YAML, so there is no YAML library to install.
"""
import base64
import concurrent.futures
import copy
import json
import os
import re
import subprocess
import sys
import tempfile

AGENT, OTLP = "qloudpulse-agent", "qloudpulse-agent-otlp"
PORT, COLLECTOR_PORT = 4318, 4319
LARGEST_REQUEST = 4 << 20
MEMORY = ["jvm.memory.used", "jvm.memory.committed", "jvm.memory.limit", "jvm.memory.used_after_last_gc"]
PAUSES = "jvm.gc.duration"
METRICS = [*MEMORY, PAUSES]
MEMORY_LABELS = ["jvm.memory.type", "jvm.memory.pool.name"]
LABELS = [*MEMORY_LABELS, "jvm.gc.name"]
OWN_VALUES = re.compile(r'attributes\["([a-z._]+)"\] != nil and not IsMatch\(attributes\["\1"\], "(.*)"\)')
CLAIMS = ["host.name", "k8s.pod.name", "k8s.pod.uid"]
CLAIMED = [f"claimed.{claim}" for claim in CLAIMS]
OF_THE_POD = ["k8s.namespace.name", "k8s.pod.name", "k8s.pod.uid", "k8s.pod.hostname", "k8s.node.name",
              "k8s.deployment.name", "k8s.statefulset.name", "k8s.daemonset.name", "k8s.job.name", "k8s.cronjob.name"]
CONNECTOR = "signal_to_metrics/listed_metrics"
RECEIVED = ["memory_limiter", "filter/listed_metrics", "redaction/listed_attributes", "resource/claims",
            "redaction/claims", "k8s_attributes", "metrics_transform/tag"]
SENT = ["transform/pod", "filter/unsure", "transform/temporality", "delta_to_cumulative", "transform/labels", "interval"]
PASSED_ON = ["memory_limiter", "filter/listed_metrics", "redaction/collector_attributes", "k8s_attributes/sender",
             "resource/sender", "k8s_attributes/named", "metrics_transform/tag"]
OF_THE_COLLECTOR = {"redaction/collector_attributes", "k8s_attributes/sender", "resource/sender", "k8s_attributes/named"}
WORKLOADS = ["k8s.deployment.name", "k8s.daemonset.name", "k8s.statefulset.name"]
UID = "^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$"
# The statement that lets in what the named collector passed on: its namespace, its workload's attribute and name.
TRUSTED = re.compile(r'set\(attributes\["pod\.confirmed"\], true\) where attributes\["sender\.k8s\.namespace\.name"\] == '
                     r'"([a-z0-9-]+)" and attributes\["sender\.(k8s\.[a-z]+\.name)"\] == "([a-z0-9.-]+)" and '
                     r'attributes\["k8s\.pod\.name"\] != nil')
EVERYTHING = ["(?s)^.*$"]
# The names real JVMs gave their pools and collectors: Temurin 21 and 25 with each collector, Semeru 21 (OpenJ9) with
# each policy, asked through the beans the Java agent reads. Those of older JVMs and of GraalVM are from their sources.
KNOWN = {label: re.split(r"[|\n]", names) for label, names in {
    "jvm.memory.type": "heap|non_heap",
    "jvm.memory.pool.name": """CodeCache|CodeHeap 'non-nmethods'|CodeHeap 'profiled nmethods'|CodeHeap 'non-profiled nmethods'
Metaspace|Compressed Class Space|G1 Eden Space|G1 Survivor Space|G1 Old Gen|PS Eden Space|PS Survivor Space|PS Old Gen
Eden Space|Survivor Space|Tenured Gen|ZHeap|ZGC Young Generation|ZGC Old Generation|Shenandoah|Shenandoah Young Gen
Shenandoah Old Gen|Epsilon Heap|class storage|miscellaneous non-heap storage|JIT code cache|JIT data cache|tenured
tenured-LOA|tenured-SOA|nursery-allocate|nursery-survivor|balanced-eden|balanced-survivor|balanced-old|balanced-reserved
Code Cache|Par Eden Space|Par Survivor Space|CMS Old Gen|eden space|survivor space|old generation space|epsilon heap""",
    "jvm.gc.name": """G1 Young Generation|G1 Old Generation|G1 Concurrent GC|PS Scavenge|PS MarkSweep|Copy|MarkSweepCompact
ZGC Cycles|ZGC Pauses|ZGC Minor Cycles|ZGC Minor Pauses|ZGC Major Cycles|ZGC Major Pauses|Shenandoah Cycles
Shenandoah Pauses|Epsilon|scavenge|global|global garbage collect|partial gc|ParNew|ConcurrentMarkSweep
young generation scavenger|complete scavenger|epsilon scavenger""",
}.items()}
STRANGE = ["", " ", "heap ", "Metaspace\n", "xMetaspace", "Metaspacex", "hunter2", "****", "G1", "ZGC Minor", "Eden",
           "G1 Eden Space\nhunter2", "heap|non_heap", "CodeHeap 'x'", "jvm.memory.type"]
POD_STATEMENTS = [
    {"context": "scope", "statements": ['set(scope.name, "")']},
    {"context": "resource", "statements": [
        'set(attributes["pod.host"], attributes["k8s.pod.name"])',
        'replace_pattern(attributes["pod.host"], "^(.{63}).*$", "$$1")',
        'replace_pattern(attributes["pod.host"], "[.-]+$", "")',
        'set(attributes["pod.host"], attributes["k8s.pod.hostname"]) where attributes["k8s.pod.hostname"] != nil and '
        'attributes["k8s.pod.hostname"] != ""',
        'set(attributes["pod.confirmed"], true) where attributes["claimed.k8s.pod.uid"] != nil and '
        'attributes["claimed.k8s.pod.uid"] == SHA1(attributes["k8s.pod.uid"])',
        'set(attributes["pod.confirmed"], true) where attributes["claimed.k8s.pod.uid"] == nil and '
        'attributes["claimed.k8s.pod.name"] != nil and '
        'attributes["claimed.k8s.pod.name"] == SHA1(attributes["k8s.pod.name"])',
        'set(attributes["pod.confirmed"], true) where attributes["claimed.k8s.pod.uid"] == nil and '
        'attributes["claimed.k8s.pod.name"] == nil and attributes["claimed.host.name"] != nil and '
        'attributes["claimed.host.name"] == SHA1(attributes["pod.host"])',
        'delete_matching_keys(attributes, "^claimed[.]")']}]
DROPPED = [
    'resource.attributes["k8s.pod.uid"] == nil or resource.attributes["pod.confirmed"] != true',
    *LABELS,  # each is a condition of the form OWN_VALUES
    "not (value_double >= 0.0 and value_double < 1000000000000000000.0)",
    'metric.type == METRIC_DATA_TYPE_SUM and attributes["temporality.1"] == nil and attributes["temporality.2"] == nil']
TEMPORALITY = [{"context": "datapoint", "statements": [
    "set(metric.aggregation_temporality, AGGREGATION_TEMPORALITY_CUMULATIVE) where metric.type == METRIC_DATA_TYPE_SUM "
    'and attributes["temporality.2"] != nil',
    'delete_matching_keys(attributes, "^(is|temporality)[.]")']}]
# What becomes a label: these from the pod the address named, under the names the agent's own series have.
LABEL_STATEMENT = re.compile(
    r'set\(attributes\["(k8s_namespace_name|k8s_pod_name|k8s_node_name|k8s_workload_name|k8s_workload_kind|environment)"\], '
    r'("(Deployment|StatefulSet|DaemonSet|Job|CronJob)"|resource\.attributes\["(k8s\.(namespace|pod|node|deployment|'
    r'statefulset|daemonset|job|cronjob)\.name|qloudpulse\.environment)"\])\)( where resource\.attributes\["[a-z0-9.]+"\] != nil)?')


def named(objects, kind, name):
    held = [one for one in objects if one.get("kind") == kind and one["metadata"]["name"] == name]
    return held[0] if len(held) == 1 else None


def config_in(objects, name):
    held = named(objects, "ConfigMap", name)
    return held and held["data"].get("config.yaml")


def is_on(objects):
    return config_in(objects, f"{OTLP}-config") is not None


def collector_in(config):
    """The collector that jvm.collector names: its namespace, its workload's attribute and its name. None without one."""
    groups = (config["processors"].get("transform/pod") or {}).get("metric_statements") or [{}]
    held = [TRUSTED.fullmatch(one) for group in groups for one in group.get("statements") or []]
    held = [one.groups() for one in held if one and one[2] in WORKLOADS]
    return held[0] if len(held) == 1 else None


def pod_statements(config):
    collector = collector_in(config)
    if not collector:
        return POD_STATEMENTS
    scope, resource = POD_STATEMENTS
    namespace, attribute, name = collector
    return [scope, {**resource, "statements": [
        *resource["statements"],
        f'set(attributes["pod.confirmed"], true) where attributes["sender.k8s.namespace.name"] == "{namespace}" and '
        f'attributes["sender.{attribute}"] == "{name}" and attributes["k8s.pod.name"] != nil',
        'delete_matching_keys(attributes, "^sender[.]")']}]


def problems(objects):
    """What is wrong with the rendered objects, as a list of sentences. Empty when nothing is."""
    if not is_on(objects):
        found = [f"rule 1: jvm.enabled is off, and there is {one['kind']} {one['metadata']['name']}" for one in objects
                 if "otlp" in one["metadata"]["name"] or one["kind"] == "Service"]
        said = json.dumps(objects)
        return found + [f"rule 1: jvm.enabled is off, and something says {word}" for word in ("otlp", str(PORT), "jvm.")
                        if word in said.replace("OTLP", "otlp")]
    config = config_in(objects, f"{OTLP}-config")
    return [*received_problems(config), *listed_problems(config), *pod_problems(config), *connector_problems(config),
            *sent_problems(config), *apart_problems(objects), *collector_problems(config)]


def port_problems(rule, receiver, port):
    """What is wrong with an OTLP receiver, whoever sends to it."""
    found = []
    http = (receiver or {}).get("protocols") or {}
    if set(http) != {"http"}:
        found.append(f"{rule}: the receiver speaks {sorted(http)}, not HTTP alone")
    http = http.get("http") or {}
    if http.get("endpoint") != f"${{env:MY_POD_IP}}:{port}":
        found.append(f"{rule}: the receiver listens on {http.get('endpoint')}")
    if not 0 < int(http.get("max_request_body_size", 0)) <= LARGEST_REQUEST:
        found.append(f"{rule}: a request may hold {http.get('max_request_body_size', 'what it likes')} bytes")
    if http.get("compression_algorithms") != ["", "gzip"] or not {"read_header_timeout", "read_timeout"} <= set(http):
        found.append(f"{rule}: the receiver unpacks more than gzip, or waits for a request without end")
    if http.get("include_metadata") or "auth" in http or "cors" in http:
        found.append(f"{rule}: the receiver does more than take a request in: {sorted(http)}")
    return found


def received_problems(config):
    found = []
    pipelines = config["service"]["pipelines"]
    collector = collector_in(config)
    if set(pipelines) != {"metrics/received", "metrics/sent", *(["metrics/collector"] if collector else [])}:
        found.append(f"rule 2: the pipelines are {sorted(pipelines)}")
    received = pipelines.get("metrics/received") or {}
    if received.get("receivers") != ["otlp"] or set(config["receivers"]) != {
            "otlp", *(["otlp/collector"] if collector else [])}:
        found.append(f"rule 2: it receives from {sorted(config['receivers'])}, not from otlp alone")
    if received.get("exporters") != [CONNECTOR] or set(config.get("connectors") or {}) != {CONNECTOR}:
        found.append(f"rule 2: metrics/received ends in {received.get('exporters')}, not in {CONNECTOR} alone")
    if received.get("processors") != RECEIVED:
        found.append(f"rule 2: the steps of metrics/received are {received.get('processors')}, not {RECEIVED}")
    # The legacy form of the filter runs no OTTL. Every other key of it does.
    if config["processors"].get("filter/listed_metrics") != {
            "metrics": {"include": {"match_type": "strict", "metric_names": METRICS}}}:
        found.append("rule 2: filter/listed_metrics is not a list of the five names alone: "
                     f"{config['processors'].get('filter/listed_metrics')}")
    found += port_problems("rule 2", config["receivers"].get("otlp"), PORT)
    limiter = config["processors"].get("memory_limiter") or {}
    if not limiter.get("limit_percentage") or not limiter.get("check_interval"):
        found.append("rule 2: memory_limiter has no limit")
    return found


def listed_problems(config):
    found = []
    step = dict(config["processors"].get("redaction/listed_attributes") or {})
    values = step.pop("allowed_values", None) or []
    if step != {"allow_all_keys": False, "allowed_keys": LABELS, "ignored_keys": CLAIMS, "blocked_values": EVERYTHING,
                "redact_all_types": True, "summary": "silent"}:
        found.append(f"rule 3: redaction/listed_attributes does not keep exactly the three attributes: {step}")
    # As the Collector asks: whether the pattern is found anywhere in the value. Go's $ is the very end of the text.
    patterns = [re.compile(re.sub(r"\$$", r"\\Z", one)) for one in values]
    let_in = [one for one in STRANGE if any(pattern.search(one) for pattern in patterns)]
    if let_in:
        found.append(f"rule 3: an attribute may have the value {let_in}")
    kept_out = [one for names in KNOWN.values() for one in names if not any(pattern.search(one) for pattern in patterns)]
    if kept_out:
        found.append(f"rule 3: a JVM's own names are not let in: {kept_out}")
    # Then each label may have its own names alone: a pool's name for a collector would multiply the series a pod can make.
    conditions = [OWN_VALUES.fullmatch(one) for one in config["processors"]["filter/unsure"]["metrics"]["datapoint"]]
    own = {one[1]: re.compile(re.sub(r"\$$", r"\\Z", one[2])) for one in conditions if one}
    if sorted(own) != sorted(LABELS):
        return [*found, f"rule 3: only {sorted(own)} have to have one of their own names"]
    for label, pattern in own.items():
        others = [one for other, names in KNOWN.items() if other != label for one in names]
        wrong = [one for one in [*STRANGE, *others] if pattern.search(one)] + [
            one for one in KNOWN[label] if not pattern.search(one)]
        if wrong:
            found.append(f"rule 3: {label} has to have one of its own names, and does not: {wrong}")
    return found


def pod_problems(config):
    found = []
    processors = config["processors"]
    finds = processors.get("k8s_attributes") or {}
    if finds.get("pod_association") != [{"sources": [{"from": "connection"}]}] or finds.get("passthrough") is not False:
        found.append(f"rule 4: the pod is not found by the connection's address alone: {finds.get('pod_association')}")
    if finds.get("wait_for_metadata") is not True:
        found.append("rule 4: it takes data in before the pods are known")
    extract = finds.get("extract") or {}
    labels = extract.get("labels") or []
    if extract.get("metadata") != OF_THE_POD or set(extract) - {"metadata", "labels"} or [
            one for one in labels if one.get("from") != "namespace" or one.get("tag_name") != "qloudpulse.environment"]:
        found.append(f"rule 4: k8s_attributes takes more of the pod than its names: {extract}")
    moved = [one for claim in CLAIMS for one in (
        {"action": "insert", "key": f"claimed.{claim}", "from_attribute": claim}, {"action": "delete", "key": claim})]
    if (processors.get("resource/claims") or {}) != {"attributes": moved}:
        found.append("rule 4: what the app says it is stays where the pod's own names go")
    if processors.get("redaction/claims") != {
            "allow_all_keys": False, "allowed_keys": CLAIMED, "ignored_keys": LABELS, "blocked_values": EVERYTHING,
            "hash_function": "sha1", "redact_all_types": True, "summary": "silent"}:
        found.append(f"rule 4: what the app says it is is not hashed: {processors.get('redaction/claims')}")
    if processors.get("transform/pod") != {"error_mode": "silent", "metric_statements": pod_statements(config)}:
        found.append("rule 4: transform/pod does not compare what the app says with the pod that was found, and no more")
    unsure = copy.deepcopy(processors.get("filter/unsure") or {})
    conditions = (unsure.get("metrics") or {}).get("datapoint") or []
    conditions[:] = [(OWN_VALUES.fullmatch(one) or [one, one])[1] for one in conditions]
    if unsure != {"error_mode": "silent", "metrics": {"datapoint": DROPPED}}:
        found.append(f"rule 4: filter/unsure does not drop exactly what is not certain: {processors.get('filter/unsure')}")
    return found


def connector_problems(config):
    connector = (config.get("connectors") or {}).get(CONNECTOR) or {}
    if set(connector) != {"error_mode", "datapoints"} or connector["error_mode"] != "silent":
        return [f"rule 5: {CONNECTOR} makes metrics of more than data points, or says so in the log for each"]

    collector = collector_in(config)
    sender = ["sender.k8s.namespace.name", f"sender.{collector[1]}"] if collector else []

    def made(name, unit, source, labels, what):
        return {"name": name, "unit": unit,
                "include_resource_attributes": [{"key": key} for key in [
                    *OF_THE_POD, "qloudpulse.environment", *CLAIMED, *sender]],
                "attributes": [{"key": f"is.{source}"}, *({"key": label} for label in labels)], **what}
    total = {"keys_expression": 'Split(Concat(["temporality", String(metric.aggregation_temporality)], "."), " ")',
             "default_value": "1"}
    want = [made(name, "By", name, MEMORY_LABELS,
                 {"gauge": {"value": "Double(datapoint.value_int) + datapoint.value_double"}}) for name in MEMORY]
    for part in ("sum", "count"):
        one = made(f"{PAUSES}.seconds.{part}", "", PAUSES, ["jvm.gc.name"], {"sum": {"value": f"Double(datapoint.{part})"}})
        one["attributes"].append(total)
        want.append(one)
    if connector["datapoints"] != want:
        strange = [one for one in connector["datapoints"] if one not in want] or "one is missing"
        return [f"rule 5: {CONNECTOR} makes something else than it has to: {strange}"]
    tags = [{"include": name, "match_type": "strict", "action": "update", "operations": [
        {"action": "add_label", "new_label": f"is.{name}", "new_value": "1"}]} for name in METRICS]
    if config["processors"].get("metrics_transform/tag") != {"transforms": tags}:
        return ["rule 5: metrics_transform/tag does not say which metric each point is of, and no more"]
    return []


def sent_problems(config):
    found = []
    processors = config["processors"]
    sent = config["service"]["pipelines"].get("metrics/sent") or {}
    if sent.get("receivers") != [CONNECTOR] or sent.get("processors") != SENT:
        found.append(f"rule 6: metrics/sent takes from {sent.get('receivers')}, in the steps {sent.get('processors')}")
    if sent.get("exporters") != ["prometheus_remote_write"] or set(config["exporters"]) != {"prometheus_remote_write"}:
        found.append(f"rule 6: the exporters are {sorted(config['exporters'])}, not prometheus_remote_write alone")
    if processors.get("transform/temporality") != {"error_mode": "silent", "metric_statements": TEMPORALITY}:
        found.append("rule 6: transform/temporality does not tell a total from an increase, and no more")
    labels = processors.get("transform/labels") or {}
    groups = labels.get("metric_statements") or [{}, {}]
    if labels.get("error_mode") != "silent" or len(groups) != 2 or groups[0] != {
            "context": "metric", "statements": ["convert_sum_to_gauge() where metric.type == METRIC_DATA_TYPE_SUM"]}:
        found.append("rule 6: transform/labels does more than make gauges and labels")
    strange = [one for one in groups[-1].get("statements") or ["nothing"] if not LABEL_STATEMENT.fullmatch(one)]
    if strange:
        found.append(f"rule 6: a label is made of something else than the pod: {strange}")
    totals = processors.get("delta_to_cumulative") or {}
    if not 0 < int(totals.get("max_streams") or 0) <= 100000 or not totals.get("max_stale"):
        found.append(f"rule 6: delta_to_cumulative keeps what it gets without end: {totals}")
    if set(processors.get("interval") or {}) != {"interval"}:
        found.append(f"rule 6: interval lets samples pass as they come: {processors.get('interval')}")
    used = {*RECEIVED, *SENT, *(OF_THE_COLLECTOR if collector_in(config) else [])}
    if set(processors) != used:
        found.append(f"rule 6: there are processors in no pipeline: {sorted(set(processors) ^ used)}")
    telemetry = config["service"].get("telemetry") or {}
    if telemetry != {"logs": {"level": "info"}, "metrics": {"level": "none"}}:
        found.append(f"rule 6: the receiver says more of itself than its log at level info: {telemetry}")
    return found


def collector_problems(config):
    collector = collector_in(config)
    if not collector:
        return [f"rule 8: no collector is named, and the config has {word}" for word in
                ("otlp/collector", "metrics/collector", str(COLLECTOR_PORT), "sender") if word in json.dumps(config)]
    namespace, attribute, _ = collector
    processors = config["processors"]
    found = port_problems("rule 8", config["receivers"].get("otlp/collector"), COLLECTOR_PORT)
    if config["service"]["pipelines"].get("metrics/collector") != {
            "receivers": ["otlp/collector"], "processors": PASSED_ON, "exporters": [CONNECTOR]}:
        found.append("rule 8: metrics/collector is not from otlp/collector to the connector, in the steps of PASSED_ON: "
                     f"{config['service']['pipelines'].get('metrics/collector')}")
    direct = processors.get("redaction/listed_attributes") or {}
    if processors.get("redaction/collector_attributes") != {
            "allow_all_keys": False, "allowed_keys": [*LABELS, "k8s.pod.uid"],
            "allowed_values": [*(direct.get("allowed_values") or []), UID], "blocked_values": EVERYTHING,
            "redact_all_types": True, "summary": "silent"}:
        found.append("rule 8: more is kept of what the collector passes on than the three attributes and a uid: "
                     f"{processors.get('redaction/collector_attributes')}")
    alike = {"auth_type": "serviceAccount", "passthrough": False, "wait_for_metadata": True, "wait_for_metadata_timeout": "60s"}
    if processors.get("k8s_attributes/sender") != {
            **alike, "filter": {"namespace": namespace}, "pod_association": [{"sources": [{"from": "connection"}]}],
            "extract": {"metadata": ["k8s.namespace.name", attribute]}}:
        found.append("rule 8: the pod that sends is not found by the connection's address, in the named namespace alone: "
                     f"{processors.get('k8s_attributes/sender')}")
    moved = [one for key in ("k8s.namespace.name", attribute) for one in (
        {"action": "insert", "key": f"sender.{key}", "from_attribute": key}, {"action": "delete", "key": key})]
    if processors.get("resource/sender") != {"attributes": [*moved, {"action": "delete", "key": "k8s.pod.ip"}]}:
        found.append("rule 8: the sender's names stay where the other pod's go")
    if processors.get("k8s_attributes/named") != {
            **alike, "pod_association": [{"sources": [{"from": "resource_attribute", "name": "k8s.pod.uid"}]}],
            "extract": (processors.get("k8s_attributes") or {}).get("extract")}:
        found.append("rule 8: the pod the figures are of is not found by its uid alone, or is called something else than "
                     f"on port {PORT}: {processors.get('k8s_attributes/named')}")
    return found


def apart_problems(objects):
    found = []
    collector = collector_in(config_in(objects, f"{OTLP}-config"))
    ports = [PORT, COLLECTOR_PORT] if collector else [PORT]
    agent = config_in(objects, f"{AGENT}-config") or {}
    if any(name.split("/")[0] == "otlp" for name in agent.get("receivers") or {}) or any(
            str(port) in json.dumps(agent) for port in (PORT, COLLECTOR_PORT)):
        found.append("rule 7: the agent's own config takes data in")
    service, pod, own = (named(objects, "Service", OTLP), named(objects, "Deployment", OTLP),
                         named(objects, "Deployment", AGENT))
    if not service or not pod or not own:
        return [*found, "rule 7: there is not one Service and one Deployment of the receiver beside the agent's"]
    labels = pod["spec"]["template"]["metadata"]["labels"]
    others = own["spec"]["template"]["metadata"]["labels"]
    if service["spec"].get("type") != "ClusterIP" or [one["port"] for one in service["spec"]["ports"]] != ports:
        found.append(f"rule 7: the Service is not on {ports}, inside the cluster alone: {service['spec']}")

    def leads(selector, to):
        return selector.items() <= to.items()
    for what, selector in (("the Service", service["spec"]["selector"]),
                           ("the receiver's Deployment", pod["spec"]["selector"]["matchLabels"])):
        if not leads(selector, labels) or leads(selector, others):
            found.append(f"rule 7: {what} does not lead to the receiver's pod alone: {selector}")
    if leads(own["spec"]["selector"]["matchLabels"], labels):
        found.append("rule 7: the agent's Deployment takes the receiver's pod for its own")
    spec = pod["spec"]["template"]["spec"]
    if len(spec["containers"]) != 1 or spec.get("hostNetwork") or pod["spec"].get("replicas") != 1:
        found.append("rule 7: the receiver is not one pod of one container on a network of its own")
    if not {"cpu", "memory"} <= set((spec["containers"][0].get("resources") or {}).get("limits") or {}):
        found.append("rule 7: the receiver's pod has no limit on its CPU or its memory")
    if [one["containerPort"] for one in spec["containers"][0]["ports"]] != [*ports, 13133]:
        found.append(f"rule 7: the receiver's pod has other ports than {ports} and the one of its health")
    if any(one.get("containerPort") == PORT for container in own["spec"]["template"]["spec"]["containers"]
           for one in container.get("ports") or []):
        found.append(f"rule 7: the agent's own pod has the port {PORT}")
    role, bound = named(objects, "ClusterRole", OTLP), named(objects, "ClusterRoleBinding", OTLP)
    by_namespace = "labels" in (config_in(objects, f"{OTLP}-config")["processors"]["k8s_attributes"].get("extract") or {})
    want = [{"apiGroups": [""], "resources": ["pods", *(["namespaces"] if by_namespace else [])], "verbs": ["list", "watch"]}]
    if not role or role.get("rules") != want:
        found.append(f"rule 7: the receiver's role reads more than the pods, or less: {role and role.get('rules')}")
    if not bound or bound["roleRef"]["name"] != OTLP or [one["name"] for one in bound["subjects"]] != [OTLP] or (
            spec.get("serviceAccountName") != OTLP):
        found.append("rule 7: the receiver's pod does not have its own role alone")
    if named(objects, "NetworkPolicy", AGENT):
        policy = named(objects, "NetworkPolicy", OTLP)
        want = [{"from": [{"namespaceSelector": {}}], "ports": [{"protocol": "TCP", "port": PORT}]}]
        if collector:
            want.append({"from": [{"namespaceSelector": {"matchLabels": {"kubernetes.io/metadata.name": collector[0]}}}],
                         "ports": [{"protocol": "TCP", "port": COLLECTOR_PORT}]})
        if not policy or policy["spec"].get("ingress") != want or not leads(
                policy["spec"]["podSelector"]["matchLabels"], labels) or not policy["spec"].get("egress"):
            found.append("rule 7: the receiver's NetworkPolicy does not let in the cluster's pods, on the one port alone")
        elif 10250 in [port.get("port") for rule in policy["spec"]["egress"] for port in rule.get("ports") or []]:
            found.append("rule 7: the receiver's NetworkPolicy lets it reach the kubelets")
        if named(objects, "NetworkPolicy", AGENT)["spec"].get("ingress"):
            found.append("rule 7: something may connect to the agent's own pod")
    return found


def objects_of(path):
    """The objects in a file, read by Helm: a chart of one template that prints them. A config.yaml is read as well."""
    with open(path, encoding="utf-8") as file:
        documents = [one for one in re.split(r"(?m)^---\s*$", file.read()) if re.search(r"(?m)^kind: ", one)]
    with tempfile.TemporaryDirectory() as chart:
        os.makedirs(os.path.join(chart, "templates"))
        os.makedirs(os.path.join(chart, "held"))
        for number, document in enumerate(documents):
            with open(os.path.join(chart, "held", f"{number:03}.yaml"), "w", encoding="utf-8") as file:
                file.write(document)
        for name, text in {
            "Chart.yaml": "apiVersion: v2\nname: read\nversion: 0.0.0\n",
            "templates/read.yaml": '{{ range $path, $_ := .Files.Glob "held/*.yaml" }}{{ $m := $.Files.Get $path | fromYaml }}'
                                   '{{ if (dig "data" "config.yaml" "" $m) }}'
                                   '{{ $_ := set $m.data "config.yaml" (index $m.data "config.yaml" | fromYaml) }}{{ end }}\n'
                                   '# read: {{ $m | toJson | b64enc }}\n{{ end }}\n',
        }.items():
            with open(os.path.join(chart, name), "w", encoding="utf-8") as file:
                file.write(text)
        said = subprocess.run(["helm", "template", "read", chart], check=True, capture_output=True, text=True).stdout
    objects = [json.loads(base64.b64decode(one)) for one in re.findall(r"(?m)^# read: (\S+)$", said)]
    unread = [one for one in objects if "kind" not in one or "Error" in (one.get("data") or {}).get("config.yaml", {})]
    if unread or len(objects) != len(documents) or not config_in(objects, f"{AGENT}-config"):
        raise SystemExit(f"check-jvm-metrics: {path}: {len(objects)} of {len(documents)} objects could be read: {unread}")
    return objects


def broken(objects):
    """Each way to break the rules, as a name and the objects broken that way."""
    def broke(name, change):
        changed = copy.deepcopy(objects)
        config = config_in(changed, f"{OTLP}-config")
        change(changed, config)
        return name, changed

    def configured(name, *path, value):
        """The config with one value put in place of another. A callable makes it of the one that was there."""
        def change(_, config):
            root = config
            for part in path[:-1]:
                root = root[part]
            root[path[-1]] = value(root[path[-1]]) if callable(value) else value
        return broke(name, change)

    def object_(name, kind, held, change):
        return broke(name, lambda changed, _: change(named(changed, kind, held)))

    steps = ("service", "pipelines", "metrics/received", "processors")
    sent = ("service", "pipelines", "metrics/sent")
    http = ("receivers", "otlp", "protocols", "http")
    listed, claims, finds = (("processors", name) for name in
                             ("redaction/listed_attributes", "redaction/claims", "k8s_attributes"))
    made = ("connectors", CONNECTOR, "datapoints")
    remote = "prometheus_remote_write"

    yield broke("rule 1: it is off, and its Service stays", lambda changed, _: changed.remove(
        named(changed, "ConfigMap", f"{OTLP}-config")))
    yield configured("rule 2: another step first", *steps, value=lambda old: ["transform/pod", *old])
    yield configured("rule 2: no list of metrics", *steps, value=lambda old: [one for one in old if "filter" not in one])
    yield configured("rule 2: the pod before the attributes are dropped", *steps,
                     value=lambda old: ["memory_limiter", "k8s_attributes", *[one for one in old[1:] if one != "k8s_attributes"]])
    yield configured("rule 2: no memory limiter", *steps, value=lambda old: old[1:])
    yield configured("rule 2: conditions in the first filter", "processors", "filter/listed_metrics",
                     value={"error_mode": "ignore", "metric_conditions": ['metric.name != "jvm.memory.used"']})
    yield configured("rule 2: metrics by a pattern", "processors", "filter/listed_metrics", "metrics", "include",
                     "match_type", value="regexp")
    yield configured("rule 2: a sixth metric", "processors", "filter/listed_metrics", "metrics", "include",
                     "metric_names", value=lambda old: [*old, "jvm.thread.count"])
    yield configured("rule 2: an exporter beside the connector", *steps[:-1], "exporters", value=[CONNECTOR, remote])
    yield configured("rule 2: an exporter in place of the connector", *steps[:-1], "exporters", value=[remote])
    yield broke("rule 2: a second pipeline takes it in", lambda _, config: config["service"]["pipelines"].__setitem__(
        "metrics/other", {"receivers": ["otlp"], "exporters": [remote]}))
    yield broke("rule 2: gRPC too", lambda _, config: config["receivers"]["otlp"]["protocols"].__setitem__("grpc", {}))
    yield broke("rule 2: no limit on a request", lambda _, config: config["receivers"]["otlp"]["protocols"]["http"].pop(
        "max_request_body_size"))
    yield configured("rule 2: a large request", *http, "max_request_body_size", value=20 << 20)
    yield broke("rule 2: a request without end", lambda _, config: config["receivers"]["otlp"]["protocols"]["http"].pop(
        "read_timeout"))
    yield configured("rule 2: every way to pack", *http, "compression_algorithms", value=["", "gzip", "zstd", "snappy"])
    yield configured("rule 2: another port", *http, "endpoint", value="0.0.0.0:4318")
    yield configured("rule 3: one attribute more", *listed, "allowed_keys", value=lambda old: [*old, "process.command_args"])
    yield configured("rule 3: every attribute", *listed, "allow_all_keys", value=True)
    yield configured("rule 3: any value", *listed, "allowed_values", value=lambda old: [*old, ".*"])
    yield configured("rule 3: a value with more around it", *listed, "allowed_values",
                     value=lambda old: [one.strip("^$") for one in old])
    yield configured("rule 3: no value is masked", *listed, "blocked_values", value=[])
    yield configured("rule 3: a value that is no text", *listed, "redact_all_types", value=False)
    yield configured("rule 3: an attribute that is not looked at", *listed, "ignored_keys",
                     value=lambda old: [*old, "jvm.memory.pool.name"])
    yield configured("rule 3: it says what it dropped", *listed, "summary", value="debug")
    yield configured("rule 3: no name of OpenJ9's", *listed, "allowed_values",
                     value=lambda old: [one for one in old if "nursery" not in one])
    yield configured("rule 4: the pod the app names", *finds, "pod_association", value=[
        {"sources": [{"from": "resource_attribute", "name": "k8s.pod.uid"}]}])
    yield configured("rule 4: the pod the app names, where the address names none", *finds, "pod_association",
                     value=lambda old: [*old, {"sources": [{"from": "resource_attribute", "name": "k8s.pod.name"}]}])
    yield configured("rule 4: before the pods are known", *finds, "wait_for_metadata", value=False)
    yield broke("rule 4: annotations", lambda _, config: config["processors"]["k8s_attributes"]["extract"].__setitem__(
        "annotations", [{"key": "note", "from": "pod"}]))
    yield configured("rule 4: the app's name for its pod stays", "processors", "resource/claims", "attributes",
                     value=lambda old: old[:-1])
    yield broke("rule 4: the app's name is not hashed", lambda _, config: config["processors"]["redaction/claims"].pop(
        "hash_function"))
    yield configured("rule 4: the app's name passes the hash", *claims, "ignored_keys", value=lambda old: [*old, *CLAIMED])
    yield configured("rule 4: a pod not known for certain", "processors", "filter/unsure", "metrics", "datapoint",
                     value=lambda old: old[1:])
    yield configured("rule 4: an app that does not say who it is", "processors", "transform/pod", "metric_statements", 1,
                     "statements", value=lambda old: [*old, 'set(attributes["pod.confirmed"], true)'])
    yield configured("rule 3: a masked name is kept", "processors", "filter/unsure", "metrics", "datapoint",
                     value=lambda old: [one for one in old if "pool" not in one])
    yield configured("rule 3: a pool's name for a collector", "processors", "filter/unsure", "metrics", "datapoint",
                     value=lambda old: [one.replace("^(?:G1 (Young", "^(?:Metaspace|G1 (Young") for one in old])
    yield configured("rule 3: a name with more around it", "processors", "filter/unsure", "metrics", "datapoint",
                     value=lambda old: [one.replace(')$")', ')")') for one in old])
    yield configured("rule 4: a line in the log for each point", "processors", "filter/unsure", "error_mode", value="ignore")
    yield configured("rule 5: a condition in the connector", *made, 0, value=lambda old: {
        **old, "conditions": ["datapoint.value_double > 0"]})
    yield configured("rule 5: the connector takes the whole resource", *made, 0, value=lambda old: {
        key: value for key, value in old.items() if key != "include_resource_attributes"})
    yield configured("rule 5: one attribute more", *made, 0, "attributes", value=lambda old: [*old, {"key": "secret"}])
    yield configured("rule 5: totals and increases taken for one another", *made, -1, "attributes", value=lambda old: old[:-1])
    yield configured("rule 5: no metric of the pauses", *made, value=lambda old: old[:-2])
    yield configured("rule 5: the connector writes to the log", "connectors", CONNECTOR, "error_mode", value="ignore")
    yield configured("rule 5: a tag with the app's text", "processors", "metrics_transform/tag", "transforms",
                     value=lambda old: old[:-1])
    yield configured("rule 6: straight from the receiver", *sent, "receivers", value=[CONNECTOR, "otlp"])
    yield broke("rule 6: a debug exporter", lambda _, config: config["exporters"].__setitem__("debug", {}))
    yield configured("rule 6: the filter is in no pipeline", *sent, "processors", value=lambda old: [
        one for one in old if one != "filter/unsure"])
    yield configured("rule 6: increases before the pod is certain", *sent, "processors", value=lambda old: [
        "delta_to_cumulative", *[one for one in old if one != "delta_to_cumulative"]])
    yield configured("rule 6: a label of the app's", "processors", "transform/labels", "metric_statements", 1, "statements",
                     value=lambda old: [*old, 'set(attributes["service"], resource.attributes["service.name"])'])
    yield broke("rule 6: increases without end", lambda _, config: config["processors"]["delta_to_cumulative"].pop("max_streams"))
    yield broke("rule 6: every sample", lambda _, config: config["processors"]["interval"].__setitem__(
        "pass_through", {"gauge": True}))
    yield configured("rule 6: the log at level debug", "service", "telemetry", "logs", "level", value="debug")
    yield broke("rule 6: the receiver's own traces", lambda _, config: config["service"]["telemetry"].__setitem__(
        "traces", {"level": "basic"}))
    yield broke("rule 7: the agent takes data in", lambda changed, _: config_in(changed, f"{AGENT}-config")[
        "receivers"].__setitem__("otlp", {"protocols": {"http": {}}}))
    yield object_("rule 7: a Service the world can reach", "Service", OTLP, lambda one: one["spec"].__setitem__(
        "type", "LoadBalancer"))
    yield object_("rule 7: a Service for the agent's pod", "Service", OTLP, lambda one: one["spec"].__setitem__(
        "selector", {"app.kubernetes.io/instance": AGENT}))
    yield object_("rule 7: no CPU limit", "Deployment", OTLP, lambda one: one["spec"]["template"]["spec"]["containers"][0][
        "resources"]["limits"].pop("cpu"))
    yield object_("rule 7: no memory limit", "Deployment", OTLP, lambda one: one["spec"]["template"]["spec"]["containers"][
        0]["resources"]["limits"].pop("memory"))
    yield object_("rule 7: the node's network", "Deployment", OTLP, lambda one: one["spec"]["template"][
        "spec"].__setitem__("hostNetwork", True))
    yield object_("rule 7: two of them", "Deployment", OTLP, lambda one: one["spec"].__setitem__("replicas", 2))
    yield object_("rule 7: the agent's role", "ClusterRoleBinding", OTLP, lambda one: one["roleRef"].__setitem__("name", AGENT))
    yield object_("rule 7: a role that reads Secrets", "ClusterRole", OTLP, lambda one: one["rules"][0]["resources"].append(
        "secrets"))
    yield object_("rule 7: every port", "NetworkPolicy", OTLP, lambda one: one["spec"]["ingress"][0].pop("ports"))
    yield object_("rule 7: from outside the cluster", "NetworkPolicy", OTLP, lambda one: one["spec"]["ingress"][0].pop("from"))
    yield object_("rule 7: a way into the agent's pod", "NetworkPolicy", AGENT, lambda one: one["spec"].__setitem__(
        "ingress", [{}]))
    yield broke("rule 7: no NetworkPolicy of its own", lambda changed, _: changed.remove(named(changed, "NetworkPolicy", OTLP)))
    if not collector_in(config_in(objects, f"{OTLP}-config")):
        yield broke("rule 8: a second way in, and no collector named", lambda _, config: config["receivers"].__setitem__(
            "otlp/collector", config["receivers"]["otlp"]))
        yield object_("rule 7: the collector's port, and no collector named", "Service", OTLP, lambda one: one["spec"][
            "ports"].append({"port": COLLECTOR_PORT}))
        return
    passed = ("service", "pipelines", "metrics/collector")
    kept, sender, subject = (("processors", name) for name in (
        "redaction/collector_attributes", "k8s_attributes/sender", "k8s_attributes/named"))
    http = ("receivers", "otlp/collector", "protocols", "http")
    statements = ("processors", "transform/pod", "metric_statements", 1, "statements")
    yield configured("rule 8: the sender compared before the connector", *passed, "processors", value=lambda old: [
        *old, "transform/pod"])
    yield configured("rule 8: the pod before the sender", *passed, "processors", value=lambda old: [
        *old[:3], "k8s_attributes/named", "k8s_attributes/sender", "resource/sender", old[-1]])
    yield configured("rule 8: the attributes after the pods", *passed, "processors", value=lambda old: [
        *old[:2], *old[3:], old[2]])
    yield configured("rule 8: the sender is not asked for", *passed, "processors", value=lambda old: [
        one for one in old if one != "k8s_attributes/sender"])
    yield configured("rule 8: the direct port goes the collector's way", *passed, "receivers", value=["otlp/collector", "otlp"])
    yield configured("rule 8: past the connector", *passed, "exporters", value=[remote])
    yield configured("rule 8: no limit on a request", *http, "max_request_body_size", value=0)
    yield configured("rule 8: a pod's name of the metrics' own", *kept, "allowed_keys", value=lambda old: [*old, "k8s.pod.name"])
    yield configured("rule 8: a sender of the metrics' own", *kept, "allowed_keys", value=lambda old: [
        *old, "sender.k8s.namespace.name"])
    yield configured("rule 8: any text for a uid", *kept, "allowed_values", value=lambda old: [*old[:-1], ".*"])
    yield configured("rule 8: a uid that is not looked at", *kept, "ignored_keys", value=["k8s.pod.uid"])
    yield configured("rule 8: the sender the metrics name", *sender, "pod_association", value=lambda old: [
        *old, {"sources": [{"from": "resource_attribute", "name": "k8s.pod.uid"}]}])
    yield configured("rule 8: a sender of any namespace", *sender, "filter", value={})
    yield configured("rule 8: the sender's names stay", "processors", "resource/sender", "attributes", value=lambda old: [
        one for one in old if one["action"] != "delete"])
    yield configured("rule 8: the pod that sends, for the pod it is about", *subject, "pod_association", value=lambda old: [
        *old, {"sources": [{"from": "connection"}]}])
    yield configured("rule 8: the pod by its name", *subject, "pod_association", value=[
        {"sources": [{"from": "resource_attribute", "name": "k8s.pod.name"}]}])
    yield configured("rule 8: before the pods are known", *subject, "wait_for_metadata", value=False)
    yield configured("rule 4: a pod that is not there", *statements, value=lambda old: [
        one.replace(' and attributes["k8s.pod.name"] != nil', "") for one in old])
    yield configured("rule 4: any workload of the namespace", *statements, value=lambda old: [
        re.sub(r' and attributes\["sender\.k8s\.[a-z]+\.name"\] == "[^"]*"', "", one) for one in old])
    yield configured("rule 5: the sender does not reach the statement", *made, 0, "include_resource_attributes",
                     value=lambda old: old[:-1])
    yield object_("rule 7: the collector's port from every namespace", "NetworkPolicy", OTLP, lambda one: one["spec"][
        "ingress"][1].__setitem__("from", [{"namespaceSelector": {}}]))
    yield object_("rule 7: no port for the collector", "Service", OTLP, lambda one: one["spec"]["ports"].pop())


def main(arguments):
    if arguments[:1] == ["--self-test"]:
        objects = objects_of(arguments[1])
        if not is_on(objects) or not named(objects, "NetworkPolicy", OTLP) or problems(objects):
            raise SystemExit(f"check-jvm-metrics: {arguments[1]} is not good, with jvm.enabled and networkPolicy.enabled on: "
                             + "; ".join(problems(objects)))
        tried = [(name, problems(changed)) for name, changed in broken(objects)]
        passed = [name for name, found in tried if not found]
        if passed:
            raise SystemExit("check-jvm-metrics: these broken configs passed: " + "; ".join(passed))
        others = [name for name, found in tried if not any(one.startswith(name[:7]) for one in found)]
        if others:
            raise SystemExit("check-jvm-metrics: these were refused, and not by their own rule: " + "; ".join(others))
        print(f"each of {len(tried)} broken configs is refused, by the rule it breaks")
        return
    if not arguments:
        raise SystemExit(__doc__)
    failed = False
    with concurrent.futures.ThreadPoolExecutor(8) as readers:  # each waits for a Helm of its own
        read = list(readers.map(objects_of, arguments))
    for path, objects in zip(arguments, read):
        found = problems(objects)
        print(f"{'REFUSED' if found else 'holds  '}   jvm.enabled {'on ' if is_on(objects) else 'off'}  {os.path.basename(path)}")
        for one in found:
            print(f"    {one}")
        failed = failed or bool(found)
    if failed:
        raise SystemExit("check-jvm-metrics: the receiver lets in or sends more than it may, or is not apart")


if __name__ == "__main__":
    main(sys.argv[1:])
