#!/usr/bin/env python3
"""Says whether what the agents sent of the workloads in scripts/try-workload-state.sh is what it has to be.

  scripts/workload-state-arrived.py <file>    the lines scripts/remote-write-sink.py wrote, from agents that ran beside
                                              each other as the clusters agent-on, agent-off and agent-images

Each line is a series and its value. The workloads are in the namespace shop, and one with a name not known here fails.
"""
import re
import sys

NEW = {"k8s_container_restarts", "k8s_container_status_reason", "k8s_deployment_desired", "k8s_deployment_available",
       "k8s_statefulset_desired_pods", "k8s_statefulset_ready_pods", "k8s_pod_network_io_bytes_total"}
READY, REASON, NETWORK = "k8s_container_ready", "k8s_container_status_reason", "k8s_pod_network_io_bytes_total"
EVERY = {"environment", "k8s_cluster_name", "k8s_namespace_name", "k8s_workload_kind", "k8s_workload_name",
         "otel_scope_name", "otel_scope_version"}
POD = EVERY | {"k8s_pod_name", "k8s_node_name"}
LABELS = {READY: POD | {"k8s_container_name"}, "k8s_container_restarts": POD | {"k8s_container_name"},
          REASON: POD | {"k8s_container_name", REASON}, NETWORK: POD | {"direction"},
          **{name: EVERY for name in NEW if "deployment" in name or "statefulset" in name}}
KIND = {"db": "StatefulSet", "done": "Job", "oom-once": "Job"}
CONTAINERS = {"healthy": ["beside", "main"]}
WORKLOADS = ["crash", "db", "done", "healthy", "host-net", "never-ready", "no-image", "no-pod", "oom", "oom-once"]
RESTARTED = ["crash", "oom"]
NOT_READY = ["crash", "done", "never-ready", "no-image", "oom", "oom-once"]
# A container that starts again and again is seen between two starts, and now and then as it ends or starts. So: what
# has to be seen of each, any one of these, and what may be.
WAITS = {"crash": ({"CrashLoopBackOff"}, {"CrashLoopBackOff", "Error", "ContainerCreating"}),
         "oom": ({"CrashLoopBackOff", "OOMKilled"}, {"CrashLoopBackOff", "OOMKilled", "ContainerCreating"}),
         "oom-once": ({"OOMKilled"}, {"OOMKilled"}),
         "no-image": ({"ErrImagePull", "ImagePullBackOff"}, {"ErrImagePull", "ImagePullBackOff"})}
WANTS = {"db": (2, 2), "no-pod": (3, 0), "healthy": (1, 1), "host-net": (1, 1), **{
    name: (1, 0) for name in ("crash", "never-ready", "no-image", "oom")}}
STEADY = {"healthy", "db", "never-ready", "no-pod", "done"}

wrong = []


def expect(what, has_to_be, is_):
    good = has_to_be == is_
    print(f"{'ok   ' if good else 'WRONG'} {what}: {is_}{'' if good else f', and has to be {has_to_be}'}")
    if not good:
        wrong.append(what)


def read(path):
    """agent -> metric -> workload -> the series, as (labels, values in the order they came)."""
    agents = {}
    with open(path, encoding="utf-8") as file:
        for line in file:
            held = re.fullmatch(r"(\w+)\{(.*)\} (\S+)\n?", line)
            if not held:
                raise SystemExit(f"workload-state-arrived: not a series: {line}")
            labels = dict(re.findall(r'(\w+)="([^"]*)"', held[2]))
            if labels.get("k8s_namespace_name") != "shop":
                continue
            of = agents.setdefault(labels["k8s_cluster_name"], {}).setdefault(held[1], {})
            series = of.setdefault(labels.get("k8s_workload_name", "none"), {})
            series.setdefault(tuple(sorted(labels.items())), []).append(float(held[3]))
    return agents


def flat(sent, metric):
    return [(dict(labels), values, workload) for workload, series in sent.get(metric, {}).items()
            for labels, values in series.items()]


def judge(name, sent, images):
    """The new figures of an agent that sends them."""
    print(f"\n{name}")
    expect("workloads named in the new figures", WORKLOADS, sorted({w for metric in NEW | {READY} for w in sent.get(metric, {})}))
    more = {"container_image_name", "container_image_tag"}
    for metric in sorted(NEW | {READY}):
        found = {tuple(sorted(set(labels) - (more if images and metric == READY else set()))) for labels, _, _ in flat(sent, metric)}
        expect(f"{metric}: its labels", [tuple(sorted(LABELS[metric]))], sorted(found))
    kinds = {(w, dict(labels)["k8s_workload_kind"]) for metric in NEW for w, all_ in sent.get(metric, {}).items() for labels in all_}
    expect("kinds that are not the workload's", [], sorted(k for k in kinds if k[1] != KIND.get(k[0], "Deployment")))

    restarts = flat(sent, "k8s_container_restarts")
    expect("restarts, of", RESTARTED, sorted({w for _, _, w in restarts}))
    expect("restarts of 0", 0, sum(v <= 0 for _, values, _ in restarts for v in values))

    ready = flat(sent, READY)
    expect("containers that say they are not ready", [(w, "main") for w in NOT_READY],
           sorted({(w, labels["k8s_container_name"]) for labels, values, w in ready if 0 in values}))
    said = sorted({(w, labels["k8s_container_name"]) for labels, values, w in ready if values[-1] == 1 and w not in RESTARTED})
    expect("containers that say they are ready", [(w, c) for w in WORKLOADS if w not in NOT_READY and w != "no-pod"
                                                  for c in CONTAINERS.get(w, ["main"])] if images else [], said)

    reasons = {}
    for labels, values, workload in flat(sent, REASON):
        reasons.setdefault(workload, {})[labels[REASON]] = len(values)
        expect(f"{workload}, {labels[REASON]}: its values", [1.0], sorted(set(values)))
    expect("a reason, of", sorted(WAITS), sorted(reasons))
    for workload, (some, may) in WAITS.items():
        seen = reasons.get(workload, {})
        expect(f"{workload}: its reason is one of {', '.join(sorted(some))}", True, bool(some & set(seen)) and set(seen) <= may)
        print(f"      seen, and how often: {seen}")

    for workload, (wants, has) in sorted(WANTS.items()):
        one, two = (("k8s_statefulset_desired_pods", "k8s_statefulset_ready_pods") if KIND.get(workload) == "StatefulSet"
                    else ("k8s_deployment_desired", "k8s_deployment_available"))
        values = [[v for all_ in sent.get(m, {}).get(workload, {}).values() for v in all_] for m in (one, two)]
        # One that starts again and again can be there for a moment.
        expect(f"{workload}: pods wanted and there", (wants, has),
               (max(values[0], default=None), (min if workload in RESTARTED else max)(values[1], default=None)))

    for workload, pods in (("healthy", 1), ("never-ready", 1), ("db", 2)):
        ways = sorted(labels["direction"] for labels, _, w in flat(sent, NETWORK) if w == workload)
        expect(f"{workload}: network series", ["receive"] * pods + ["transmit"] * pods, ways)
    grown = min((values[-1] - values[0] for _, values, w in flat(sent, NETWORK) if w == "healthy"), default=0)
    expect("healthy calls db, and both ways its bytes grow", True, grown > 0)
    print("      bytes, first and last: " + "; ".join(
        f"{w} {labels['direction']} {values[0]:.0f} {values[-1]:.0f}" for labels, values, w in sorted(flat(sent, NETWORK), key=str)))


def main(path):
    agents = read(path)
    expect("agents that sent", ["agent-images", "agent-off", "agent-on"], sorted(set(agents) & {"agent-images", "agent-off", "agent-on"}))
    if wrong:
        raise SystemExit("workload-state-arrived: not every agent sent something")
    on, off = agents["agent-on"], agents["agent-off"]
    judge("agent-on", on, False)
    judge("agent-images", agents["agent-images"], True)
    print("\nagent-off")
    expect("new figures it sent", [], sorted(set(off) & (NEW | {READY})))

    def series(sent, workloads, metrics):
        return {(m, tuple(one for one in labels if one[0] != "k8s_cluster_name"))
                for m in metrics for w in workloads for labels in sent.get(m, {}).get(w, {})}
    old = (set(on) | set(off)) - NEW - {READY}
    expect("what agent-on sent besides the new ones is what agent-off sent", set(),
           series(on, STEADY, old) ^ series(off, STEADY, old))
    expect("series a healthy pod with two containers adds", 2,
           len(series(on, {"healthy"}, set(on) - {"k8s_deployment_desired", "k8s_deployment_available"}))
           - len(series(off, {"healthy"}, set(off))))
    print("\none of each, as agent-on sent it")
    for metric in sorted(NEW | {READY}):
        for labels, values, _ in flat(on, metric)[:1]:
            print(f"  {metric}{{{', '.join(f'{k}={v!r}' for k, v in labels.items())}}} {values[-1]:g}")
    if wrong:
        raise SystemExit(f"workload-state-arrived: {len(wrong)} not what they have to be")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
