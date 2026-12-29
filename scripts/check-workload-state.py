#!/usr/bin/env python3
"""Checks what workloadState sends and what it does not, in what the chart renders.

  scripts/check-workload-state.py [--on <file>...] [--off <file>...]
                                  each file is what `helm template qloudpulse-agent` wrote, with workloadState on or off
  scripts/check-workload-state.py --self-test <file> <file> <file>
                                  the first with the chart's defaults, the second with `images` on, the third with
                                  workloadState off: breaks their configs in each way the rules below forbid, and
                                  fails if a broken one passes

It puts example figures through the config's own metrics pipeline: every condition of its filters and every statement
of transform/labels is run here, on one figure at a time, and what comes out has to be what docs/agent.md says is sent,
with those labels and no others. So a change that words a condition in another way passes, and one that sends more,
less or something else fails. The rest is read as it stands:

  1. The Collector makes the reason a container waits or stopped, and nothing else that it leaves out by default. The
     message beside the reason is in no figure, and the reason a container ended last time is not asked for.
  2. Nothing reads events or logs: the receivers are the ones that read figures, and runtimeHint's, which
     scripts/check-runtime-hint.py follows.
  3. The kubelet's figures are a pod's, for one network interface. With all of them, dropping the interface's name would
     leave several series with the same labels.
  4. The eight reasons that do not hold are dropped before k8s_attributes and transform/labels, which would do their
     work on nine figures for every container.
  5. A pod's sidecars are read as its ordinary containers are, and its other init containers and its debug containers
     are not. An example pod has one of each: what the Collector makes of it, with the settings the config has, goes
     through the same pipeline. This holds with workloadState off too.

With workloadState off, the same figures give what they gave before there was one, and none of its parts is there.

Needs python3 and helm. What it knows of the Collector's language is what the chart uses; anything else fails.
"""
import copy
import importlib.util
import os
import re
import sys
from concurrent.futures import ThreadPoolExecutor

REASONS = ["ContainerCreating", "CrashLoopBackOff", "CreateContainerConfigError", "ErrImagePull", "ImagePullBackOff",
           "OOMKilled", "Completed", "Error", "ContainerCannotRun"]
REASON = "k8s.container.status.reason"
RECEIVERS = {"k8s_cluster", "receiver_creator", "k8s_objects/runtime_hint"}
FIRST, LAST = "filter/workload_state", "filter/workload_state_ready"
# What is not of a pod or its workload, as the filter's list of names has them.
AROUND = (r"namespace\\.phase", r"cronjob\\.active_jobs")
# The settings of k8s_cluster that say which containers besides the ordinary ones it makes figures of.
SIDECARS, ALL_INIT, DEBUG = ("collect_sidecar_container_metrics", "collect_all_init_container_metrics",
                             "collect_ephemeral_container_metrics")
# A pod with one container of each kind, as its spec has them, and what each requests in cores. The proxy is a sidecar.
POD = {"containers": [{"name": "main", "cpu": 1}],
       "initContainers": [{"name": "migrate", "cpu": 2}, {"name": "proxy", "cpu": 4, "restartPolicy": "Always"}],
       "ephemeralContainers": [{"name": "debugger", "cpu": 8}]}
COUNTED = {"main": 1, "proxy": 4}
# Figures the two receivers make, or can be told to make, that are never sent.
NEVER = ["k8s.container.cpu_limit", "k8s.container.status.state", "k8s.container.storage_request",
         "k8s.daemonset.desired_scheduled_nodes", "k8s.daemonset.ready_nodes", "k8s.hpa.current_replicas",
         "k8s.job.active_pods", "k8s.job.failed_pods", "k8s.node.condition", "k8s.pod.filesystem.usage",
         "k8s.pod.memory.usage", "k8s.pod.network.errors", "k8s.pod.status_reason", "k8s.pod.volume.usage",
         "k8s.replicaset.available", "k8s.replicaset.desired", "k8s.resource_quota.used", "k8s.service.endpoint.count",
         "k8s.statefulset.current_pods", "k8s.statefulset.pod.available", "k8s.statefulset.updated_pods"]


class Unknown(Exception):
    """Something in the config that this does not know how to run."""


class Attributes(dict):
    def __missing__(self, _):
        return None


def run(expression, name, value, attributes, resource):
    """An OTTL expression's value, for one figure. The chart's own config is all this is given."""
    parts = re.split(r'("(?:[^"\\]|\\.)*")', expression)
    for at in range(0, len(parts), 2):
        words = parts[at].replace("resource.attributes", "resource").replace("metric.name", "name")
        words = re.sub(r"\bnil\b", "None", words)
        rest = re.sub(r"\b(name|value_int|attributes|resource|IsMatch|None|and|or|not|\d+)\b|[=!]=|[()\[\],\s]", "", words)
        if rest:
            raise Unknown(f"{rest!r} in {expression}")
        parts[at] = words
    try:
        return eval("".join(parts), {"__builtins__": {}}, {  # pylint: disable=eval-used
            "name": name, "value_int": value, "attributes": attributes, "resource": resource,
            "IsMatch": lambda text, pattern: text is not None and re.search(pattern, text) is not None})
    except (SyntaxError, re.error) as error:
        raise Unknown(expression) from error


def state(statement, attributes, *figure):
    """Runs one statement of transform/labels."""
    what, _, where = statement.partition(") where ")
    if where and not run(where, *figure):
        return
    what = what if where else what[:-1]
    setting = re.fullmatch(r'set\(attributes\["([^"]+)"\], (.+)', what)
    dropping = re.fullmatch(r'delete_key\(attributes, "([^"]+)"', what)
    if setting:
        value = run(setting[2], *figure)
        if value is not None:
            attributes[setting[1]] = value
    elif dropping:
        attributes.pop(dropping[1], None)
    else:
        raise Unknown(statement)


def sent(config, name, value, attributes, resource):
    """The labels a figure leaves the metrics pipeline with, or None when it is dropped."""
    attributes, resource = Attributes(attributes), Attributes(resource)
    figure = (name, value, attributes, resource)
    for step in config["service"]["pipelines"]["metrics"]["processors"]:
        kind, does = step.split("/")[0], config["processors"][step]
        if kind == "filter":
            if set(does) != {"error_mode", "metrics"} or not set(does["metrics"]) <= {"metric", "datapoint"}:
                raise Unknown(f"{step}: {sorted(does)}")
            if any(run(one, *figure) for part in does["metrics"].values() for one in part):
                return None
        elif kind == "transform":
            if set(does) != {"metric_statements"}:
                raise Unknown(f"{step}: {sorted(does)}")
            for group in does["metric_statements"]:
                if group["context"] != "datapoint":
                    raise Unknown(f"{step}: context {group['context']}")
                if "conditions" not in group or any(run(one, *figure) for one in group["conditions"]):
                    for statement in group["statements"]:
                        state(statement, attributes, *figure)
        elif kind not in ("memory_limiter", "k8s_attributes", "batch"):
            raise Unknown(step)
    return dict(attributes)


def examples(on, images, hint, environment):
    """Each figure: what it is, its name, value, attributes and resource, and the labels it has to be sent with."""
    pod = {"k8s.namespace.name": "shop", "k8s.pod.name": "web-1", "k8s.node.name": "node-1", "k8s.pod.uid": "1",
           "k8s.deployment.name": "web"}
    of_pod = {"k8s_namespace_name": "shop", "k8s_pod_name": "web-1", "k8s_node_name": "node-1",
              "k8s_workload_kind": "Deployment", "k8s_workload_name": "web"}
    of_container = {**of_pod, "k8s_container_name": "main"}

    def container(image):
        return {**pod, "k8s.container.name": "main", "container.image.name": image, "container.image.tag": "1"}

    ours = container("registry.example.com/shop/orders")
    for resource, says, answer in ((ours, "", ""), (container("docker.io/library/eclipse-temurin"), " Java", "java"),
                                   (container("mcr.microsoft.com/dotnet/aspnet"), " .NET", "dotnet")):
        mark = {"runtime_hint": answer} if hint and answer else {}
        image = {"container_image_name": resource["container.image.name"], "container_image_tag": "1"} if images else {}
        for value in (0, 1):
            goes = images or mark or (on and value == 0)
            yield (f"a{says} container that is {'' if value else 'not '}ready", "k8s.container.ready", value, {}, resource,
                   {**of_container, **mark, **image} if goes else None)
    for value in (0, 1, 240):
        yield (f"{value} restarts", "k8s.container.restarts", value, {}, ours, of_container if on and value else None)
    for reason in REASONS:
        for value in (0, 1):
            yield (f"{reason} = {value}", REASON, value, {REASON: reason}, ours,
                   {**of_container, "k8s_container_status_reason": reason}
                   if on and value and reason != "Completed" else None)
    for kind, key, names in (("Deployment", "k8s.deployment", ("desired", "available")),
                             ("StatefulSet", "k8s.statefulset", ("desired_pods", "ready_pods"))):
        for name in names:
            for value in (0, 3):
                yield (f"{kind}, {name} {value}", f"{key}.{name}", value, {},
                       {"k8s.namespace.name": "shop", f"{key}.name": "web", f"{key}.uid": "2"},
                       {"k8s_namespace_name": "shop", "k8s_workload_kind": kind, "k8s_workload_name": "web"} if on else None)
    # A namespace and a CronJob are sent whatever they say: 0 is a namespace that is being deleted, and a CronJob between
    # its runs. k8s_attributes puts the namespace labels a company named on both. One it listed is sent on k8s.pod.phase
    # alone, and the one that holds the environment on every figure of the namespace.
    namespace = {"k8s.namespace.name": "shop", "qloudpulse.namespace.label.team": "payments", "qloudpulse.environment": "test"}
    of_namespace = {"k8s_namespace_name": "shop", **({"environment": "test"} if environment else {})}
    for value in (0, 1):
        yield (f"a namespace, {value}", "k8s.namespace.phase", value, {}, {**namespace, "k8s.namespace.uid": "3"},
               of_namespace if on else None)
    for value in (0, 2):
        yield (f"a CronJob with {value} jobs running", "k8s.cronjob.active_jobs", value, {},
               {**namespace, "k8s.cronjob.name": "report", "k8s.cronjob.uid": "4"},
               {**of_namespace, "k8s_workload_kind": "CronJob", "k8s_workload_name": "report"} if on else None)
    for way in ("receive", "transmit"):
        for value in (0, 9000):
            yield (f"{value} bytes, {way}", "k8s.pod.network.io", value, {"direction": way, "interface": "eth0"}, pod,
                   {**of_pod, "direction": way} if on else None)
    # What the agent sent before, the same on and off.
    for name in ("k8s.container.cpu_request", "k8s.container.memory_request", "k8s.container.memory_limit"):
        yield name, name, 1, {}, ours, of_container
    for name in ("k8s.pod.phase", "k8s.pod.cpu.usage", "k8s.pod.memory.working_set"):
        yield name, name, 1, {}, pod, of_pod
    for name in ("k8s.node.allocatable_cpu", "k8s.node.allocatable_memory"):
        yield name, name, 1, {}, {"k8s.node.name": "node-1"}, {"k8s_node_name": "node-1"}
    for name in NEVER:
        yield name, name, 1, {}, ours, None


def made_of(pod, k8s_cluster):
    """The containers of a pod that k8s_cluster makes figures of, as its source has it (internal/pod/pods.go, 0.166.0)."""
    asked = {name: k8s_cluster.get(name, False) for name in (SIDECARS, ALL_INIT, DEBUG)}
    return [*pod["containers"],
            *(one for one in pod["initContainers"]
              if asked[ALL_INIT] or (asked[SIDECARS] and one.get("restartPolicy") == "Always")),
            *(pod["ephemeralContainers"] if asked[DEBUG] else [])]


def of_each_container(config, on):
    """What is wrong with what is sent of the example pod's containers: what they request, and that one is broken."""
    figures = [("k8s.container.cpu_request", None, {}), ("k8s.container.memory_request", None, {}),
               ("k8s.container.memory_limit", None, {})]
    broken_one = [("k8s.container.ready", 0, {}), ("k8s.container.restarts", 3, {}), (REASON, 1, {REASON: "CrashLoopBackOff"})]
    images = any("container_image_name" in one for group in config["processors"]["transform/labels"]["metric_statements"]
                 for one in group["statements"])
    for name, value, attributes in figures + broken_one:
        came = []
        for one in made_of(POD, config["receivers"]["k8s_cluster"]):
            resource = {"k8s.namespace.name": "shop", "k8s.pod.name": "web-1", "k8s.pod.uid": "1", "k8s.node.name": "node-1",
                        "k8s.deployment.name": "web", "k8s.container.name": one["name"],
                        "container.image.name": "registry.example.com/shop/orders", "container.image.tag": "1"}
            figure = one["cpu"] if value is None else value
            labels = as_exported(sent(config, name, figure, attributes, resource))
            if labels is not None:
                came.append((labels.get("k8s_container_name"), figure))
        goes = value is None or on or (images and name == "k8s.container.ready")
        has_to = sorted((container, cpu if value is None else value) for container, cpu in COUNTED.items()) if goes else []
        if sorted(came) != has_to:
            yield (f"rule 5: {name} of a pod with an ordinary container, a sidecar, a regular init container and a debug "
                   f"container: {sorted(came)}, and has to be {has_to}")


def as_exported(labels):
    """The exporter writes every character Prometheus does not take in a label's name as _."""
    return labels and {re.sub(r"[^a-zA-Z0-9_]", "_", key): value for key, value in labels.items()}


def problems(config, on):
    """What is wrong with a Collector config that has workloadState on, or off. Empty when nothing is."""
    found = []
    receivers, processors = config["receivers"], config["processors"]
    pipeline = config["service"]["pipelines"]["metrics"]["processors"]
    if not set(receivers) <= RECEIVERS:
        found.append(f"rule 2: something else is read: {sorted(set(receivers) - RECEIVERS)}")
    if set(receivers["receiver_creator"]["receivers"]) != {"kubeletstats"}:
        found.append(f"rule 2: receiver_creator starts {sorted(receivers['receiver_creator']['receivers'])}")
    more = {key: value for key, value in receivers["k8s_cluster"].items()
            if key not in ("auth_type", "collection_interval", "allocatable_types_to_report")
            and (key, value) != ("node_conditions_to_report", []) and (key, value) != (SIDECARS, True)}
    if more != ({"metrics": {REASON: {"enabled": True}}} if on else {}):
        found.append(f"rule 1: k8s_cluster is told to make {more or 'nothing more than it does by default'}")
    kubelet = receivers["receiver_creator"]["receivers"].get("kubeletstats", {}).get("config", {})
    if kubelet.get("metric_groups") != ["pod"] or not set(kubelet) <= {
            "auth_type", "collection_interval", "endpoint", "insecure_skip_verify", "metric_groups"}:
        found.append(f"rule 3: kubeletstats is told to make more than a pod's figures: {kubelet}")

    statements = [one for group in processors["transform/labels"]["metric_statements"] for one in group["statements"]]
    images = any("container_image_name" in one for one in statements)
    environment = any('attributes["environment"]' in one for one in statements)
    hint = "k8s_objects/runtime_hint" in receivers
    parts = {name for name in processors if "workload_state" in name}
    if parts != ({FIRST} | (set() if images else {LAST}) if on else set()):
        found.append(f"workloadState's parts are {sorted(parts)}")
    if on and FIRST in pipeline and pipeline.index(FIRST) > pipeline.index("k8s_attributes"):
        found.append(f"rule 4: {FIRST} comes after k8s_attributes")
    for name in parts:
        if processors[name].get("error_mode") != "ignore":
            found.append(f"{name} loses the other figures when one cannot be judged")
    for what, name, value, attributes, resource, goes in examples(on, images, hint, environment):
        try:
            does = as_exported(sent(config, name, value, attributes, resource))
        except Unknown as unknown:
            return [*found, f"this check cannot run {unknown}"]
        if does != goes:
            found.append(f"{what}: {f'sent with {does}' if does else 'not sent'}, and has to be "
                         f"{f'sent with {goes}' if goes else 'left out'}")
    return [*found, *of_each_container(config, on)]


def broken_containers(config):
    """The ways to read other containers than rule 5 says, whether workloadState is on or off."""
    for what, settings in (("a sidecar is not read", {}), ("a sidecar is not asked for", {SIDECARS: False}),
                           ("every init container is read", {SIDECARS: True, ALL_INIT: True}),
                           ("every init container is read, and no word of sidecars", {ALL_INIT: True}),
                           ("a debug container is read", {SIDECARS: True, DEBUG: True})):
        changed = copy.deepcopy(config)
        changed["receivers"]["k8s_cluster"].pop(SIDECARS)
        changed["receivers"]["k8s_cluster"].update(settings)
        yield f"rule 5: {what}", changed
    for name in COUNTED:
        changed = copy.deepcopy(config)
        changed["processors"]["filter/only_cost_metrics"]["metrics"]["datapoint"] = [
            f'resource.attributes["k8s.container.name"] == "{name}"']
        yield f"rule 5: a filter drops the container {name}", changed


def broken(config, with_images):
    """Each way to break the rules, as a name and the config broken that way."""
    names = ("processors", "filter/only_cost_metrics", "metrics", "metric", 0)
    first = ("processors", FIRST, "metrics", "datapoint")
    last = ("processors", LAST, "metrics", "datapoint", 0)
    labels = ("processors", "transform/labels", "metric_statements", 0, "statements")
    kubelet = ("receivers", "receiver_creator", "receivers", "kubeletstats", "config")
    steps = config["service"]["pipelines"]["metrics"]["processors"]
    order = ("service", "pipelines", "metrics", "processors")

    def at(root, path):
        for part in path:
            root = root[part]
        return root

    def put(path, value, of=config):
        changed = copy.deepcopy(of)
        at(changed, path[:-1])[path[-1]] = value
        return changed

    def swap(path, old, new, of=config):
        text = at(of, path)
        if old not in text:
            raise SystemExit(f"check-workload-state: {old} is not in {text}, so there is nothing to break")
        return put(path, text.replace(old, new), of)

    def moved(step, before):
        rest = [one for one in steps if one != step]
        rest.insert(rest.index(before), step)
        return put(order, rest)

    made = ("receivers", "k8s_cluster", "metrics")
    yield "rule 1: the reason is not made", put(made, {})
    yield "rule 1: the state is made too", put(made, {REASON: {"enabled": True}, "k8s.container.status.state": {"enabled": True}})
    for name in ("k8s.namespace.phase", "k8s.cronjob.active_jobs"):
        yield f"rule 1: {name} is not made", put(made, {REASON: {"enabled": True}, name: {"enabled": False}})
    yield "rule 1: the reason a container ended last time", put(
        ("receivers", "k8s_cluster", "resource_attributes"), {"k8s.container.status.last_terminated_reason": {"enabled": True}})
    yield "rule 2: events", put(("receivers", "k8s_events"), {"auth_type": "serviceAccount"})
    yield "rule 2: logs", put(("receivers", "file_log"), {"include": ["/var/log/pods/*/*/*.log"]})
    yield "rule 2: logs from the receiver creator", put(("receivers", "receiver_creator", "receivers", "file_log"), {})
    yield "rule 3: every network interface", put(kubelet + ("collect_all_network_interfaces",), {"pod": True})
    yield "rule 3: a container's figures", put(kubelet + ("metric_groups",), ["pod", "container"])
    yield "rule 4: the reasons go through every step", moved(FIRST, "transform/labels")
    for name in ("restarts", "reason", "deployment", "available", "statefulset", "(desired|ready)_pods", r"network\\.io",
                 r"container\\.ready", *AROUND):
        yield f"{name} is not let through", swap(names, name, "nothing")
    yield "every figure of a StatefulSet", swap(names, "(desired|ready)_pods", ".*")
    yield "every figure of a Deployment's kind", swap(names, "deployment", "(deployment|replicaset)")
    yield "a Job's figure beside a CronJob's", swap(names, r"cronjob\\.active_jobs", r"(cron)?job\\.active_(job|pod)s")
    yield "network errors", swap(names, r"network\\.io", r"network\\.(io|errors)")
    yield "the container's state", swap(names, r"status\\.reason", r"status\\.(reason|state)")
    yield "every restart count", put(first, at(config, first)[1:])
    yield "every reason", put(first, at(config, first)[:1])
    yield "a CronJob between its runs", put(first, [*at(config, first), 'metric.name == "k8s.cronjob.active_jobs" and value_int == 0'])
    yield "a namespace that is being deleted", put(first, [*at(config, first), 'metric.name == "k8s.namespace.phase" and value_int != 1'])
    yield "no restart count", swap(first + (0,), " and value_int == 0", "")
    yield "one restart is not enough", swap(first + (0,), "value_int == 0", "(value_int == 0 or value_int == 1)")
    yield "the reasons that do not hold", swap(first + (1,), "value_int != 1 or ", "")
    yield "the reasons that do not hold, and no other", swap(first + (1,), "value_int != 1", "value_int != 0")
    yield "a container that has done its work", swap(first + (1,), "Completed", "Done")
    yield "the first filter is in no pipeline", put(order, [one for one in steps if one != FIRST])
    yield "the last filter is in no pipeline", put(order, [one for one in steps if one != LAST])
    yield "the last filter comes before the mark", moved(LAST, "transform/labels")
    yield "a marked container that is ready says nothing", swap(last, ' and attributes["runtime_hint"] == nil', "")
    yield "only a marked container says it is not ready", swap(last, "value_int != 0 and ", "")
    yield "only an image that says Java says it is not ready", put(
        names[:-1], [*at(config, names[:-1]), 'metric.name == "k8s.container.ready" and not (IsMatch('
                     'resource.attributes["container.image.name"], "temurin"))'])
    yield "with images, a ready container says nothing", put(order, [*steps], put(
        ("processors", LAST), config["processors"][LAST], with_images))
    yield "a filter that fails loses the rest", put(("processors", FIRST, "error_mode"), "propagate")
    drop = next(one for one in at(config, labels) if one.startswith("delete_key"))
    others = [one for one in at(config, labels) if one != drop]
    yield "the interface's name is sent", put(labels, others)
    yield "the direction is not sent", put(labels, [*others, drop, drop.replace("interface", "direction")])
    yield "the reason's name is not sent", put(labels, [*others, drop, f'delete_key(attributes, "{REASON}")'])
    for kind in ("Deployment", "CronJob"):
        yield f"a {kind}'s figures do not say what it is", put(labels, [one for one in at(config, labels) if f'"{kind}"' not in one])
    yield "a CronJob's figure does not name it", put(labels, [
        one for one in at(config, labels) if 'k8s_workload_name' not in one or 'k8s.cronjob.name' not in one])
    yield "a namespace's figure does not name it", put(labels, [one for one in at(config, labels) if '"k8s_namespace_name"' not in one])
    for name in ("k8s.namespace.phase", "k8s.cronjob.active_jobs"):
        yield f"a namespace's label is sent on {name}", put(labels, [*at(config, labels), 'set(attributes["k8s_namespace_label_team"], '
              f'resource.attributes["qloudpulse.namespace.label.team"]) where metric.name == "{name}"'])
    yield "something this check does not know", put(first + (0,), 'HasPrefix(metric.name, "k8s")')


def broken_off(config):
    """The same of a config that has workloadState off: a figure that is let through all the same."""
    for name in (r"container\\.restarts", r"pod\\.network\\.io", *AROUND):
        changed = copy.deepcopy(config)
        dropped = changed["processors"]["filter/only_cost_metrics"]["metrics"]["metric"]
        if r"|pod\\.phase|" not in dropped[0]:
            raise SystemExit(f"check-workload-state: k8s.pod.phase is not in {dropped[0]}, so there is nothing to break")
        dropped[0] = dropped[0].replace(r"|pod\\.phase|", rf"|pod\\.phase|{name}|")
        yield f"{name} is let through with it off", changed


def config_reader():
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "check-runtime-hint.py")
    spec = importlib.util.spec_from_file_location("check_runtime_hint", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.config_of


def main(arguments):
    config_of = config_reader()
    if arguments[:1] == ["--self-test"] and len(arguments) == 4:
        config, with_images, with_it_off = (config_of(path) for path in arguments[1:])
        for path, one, on in zip(arguments[1:], (config, with_images, with_it_off), (True, True, False)):
            if problems(one, on):
                raise SystemExit(f"check-workload-state: {path} is not a good config with workloadState {'on' if on else 'off'}")
        ways = [*((name, one, True) for name, one in broken(config, with_images)),
                *((name, one, False) for name, one in broken_off(with_it_off)),
                *((name, one, True) for name, one in broken_containers(config)),
                *((name, one, True) for name, one in broken_containers(with_images)),
                *((name, one, False) for name, one in broken_containers(with_it_off)),
                ("the parts are there with it off", config, False), ("and with images", with_images, False)]
        # One that breaks rule 5 has to be refused by it, and not only by the list of what k8s_cluster is told.
        passed = [name for name, one, on in ways
                  if not any(one.startswith("rule 5" if name.startswith("rule 5") else "") for one in problems(one, on))]
        if passed:
            raise SystemExit("check-workload-state: these broken configs passed: " + "; ".join(passed))
        print(f"each of {len(ways)} broken configs is refused")
        return
    files, on = [], None
    for one in arguments:
        if one in ("--on", "--off"):
            on = one == "--on"
        elif on is None:
            raise SystemExit(__doc__)
        else:
            files.append((one, on))
    if not files:
        raise SystemExit(__doc__)
    failed = False
    with ThreadPoolExecutor(8) as pool:
        configs = list(pool.map(config_of, [path for path, _ in files]))
    for (path, on), config in zip(files, configs):
        found = problems(config, on)
        print(f"{'REFUSED' if found else 'holds  '}   workloadState {'on ' if on else 'off'}  {os.path.basename(path)}")
        for one in found:
            print(f"    {one}")
        failed = failed or bool(found)
    if failed:
        raise SystemExit("check-workload-state: the agent sends something else than docs/agent.md says")


if __name__ == "__main__":
    main(sys.argv[1:])
