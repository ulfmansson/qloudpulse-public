#!/usr/bin/env python3
"""Tries runtimeHint's image names on names of real images, in the patterns a render of the chart holds.

  scripts/check-java-images.py <file>           the file is what `helm template` wrote, with runtimeHint on
  scripts/check-java-images.py --names          prints every name below, and whether it has to match

The names are of images people run, and of the kind of name a company gives its own. WRONG_BUT_KNOWN are the ones the
list gets wrong and is left to: a list of names cannot tell them apart. A change to the list that puts one of them
right, or gets another name wrong, fails here, so both lists stay true.

Needs python3. The patterns are RE2 in the Collector, and use nothing that Python reads differently.
"""
import re
import sys

JAVA = """
openjdk eclipse-temurin docker.io/library/eclipse-temurin amazoncorretto azul/zulu-openjdk azul/zulu-openjdk-alpine
bellsoft/liberica-openjdk-alpine bellsoft/liberica-runtime-container ibm-semeru-runtimes ghcr.io/graalvm/jdk-community
container-registry.oracle.com/java/openjdk gcr.io/distroless/java17-debian12 cgr.dev/chainguard/jre
registry.access.redhat.com/ubi9/openjdk-21-runtime mcr.microsoft.com/openjdk/jdk tomcat bitnami/tomcat jetty
quay.io/wildfly/wildfly quay.io/keycloak/keycloak quay.io/keycloak/keycloak-operator bitnami/keycloak apache/kafka
bitnami/kafka confluentinc/cp-kafka confluentinc/cp-kafka-connect confluentinc/cp-zookeeper quay.io/strimzi/kafka
zookeeper cassandra k8ssandra/cass-management-api-cassandra docker.elastic.co/elasticsearch/elasticsearch
docker.elastic.co/logstash/logstash opensearchproject/opensearch solr apache/activemq-classic apache/activemq-artemis
jenkins/jenkins sonarqube sonatype/nexus3 neo4j flink apache/flink-kubernetes-operator apache/spark apache/spark-py
trinodb/trino quay.io/debezium/connect quay.io/debezium/server provectuslabs/kafka-ui ghcr.io/kafbat/kafka-ui
registry.example.com:5000/shop/orders-java registry.example.com/shop/java-orders registry.example.com/shop/spring-boot-app
registry.example.com/platform/base_jdk21 registry.example.com/platform/acme-keycloak
""".split()

NOT_JAVA = """
nginx redis postgres busybox node python golang envoyproxy/envoy registry.k8s.io/pause registry.k8s.io/kube-proxy
danielqsj/kafka-exporter bitnami/kafka-exporter quay.io/prometheuscommunity/elasticsearch-exporter
prometheuscommunity/elasticsearch-exporter bitnami/logstash-exporter sscaling/tomcat-exporter
opensearchproject/opensearch-dashboards opensearchproject/opensearch-operator docker.elastic.co/kibana/kibana
docker.elastic.co/eck/eck-operator docker.elastic.co/beats/filebeat quay.io/jenkins-kubernetes-operator/operator
ghcr.io/kubeflow/spark-operator/controller ghcr.io/kubeflow/spark-operator kubeflow/spark-operator
ghcr.io/k8ssandra/cass-operator k8ssandra/k8ssandra-operator k8ssandra/medusa docker.io/k8ssandra/cassandra-medusa
apache/solr-operator pravega/zookeeper-operator untergeek/curator bitnami/elasticsearch-curator
quay.io/fluentd_elasticsearch/fluentd gcr.io/google-containers/fluentd-elasticsearch mobz/elasticsearch-head
elastichq/elasticsearch-hq docker.redpanda.com/redpandadata/console grepplabs/kafka-proxy edenhill/kcat
landoop/kafka-topics-ui confluentinc/confluent-kafka-python
kiwigrid/k8s-sidecar javascript-app registry.example.com/shop/javascript-web registry.example.com/shop/sparkling
registry.example.com/shop/springfield java.example.com/shop/web registry.example.com/java/web kafka.example.com/web
registry.example.com/spring-team/node-app registry.example.com/shop/orders-kafka-consumer
registry.example.com/shop/kafka-producer registry.example.com/shop/kafka-client registry.example.com/shop/spring-ui
""".split()

WRONG_BUT_KNOWN = {
    # Marked, and not Java: a program of your own named after what it talks to, with no word on the second list.
    "registry.example.com/shop/kafka-bridge-worker": True,
    "registry.example.com/shop/elasticsearch-sync": True,
    "registry.example.com/shop/spring-campaign": True,
    # Not marked, and Java: a word on the second list, or a name that is on no list.
    "seglo/kafka-lag-exporter": False,
    "registry.example.com/shop/openjdk-with-python": False,
    "confluentinc/cp-schema-registry": False,
    "quay.io/strimzi/operator": False,
    "apache/nifi": False,
    "registry.example.com/shop/orders": False,
}


def patterns(path):
    """The four patterns the statement that sets runtime_hint on k8s.container.ready has, in their order."""
    with open(path, encoding="utf-8") as file:
        held = [line for line in file if 'set(attributes["runtime_hint"], "java") where metric.name ==' in line]
    if len(held) != 1:
        raise SystemExit(f"check-java-images: {path}: {len(held)} statements set runtime_hint, not one")
    found = re.findall(r'IsMatch\(resource\.attributes\["container\.image\.name"\], "([^"]*)"\)', held[0])
    shape = re.sub(r'IsMatch\([^"]*"[^"]*"[^"]*"[^"]*"\)', "M", held[0].split(" and ", 1)[1])
    if len(found) != 4 or shape.strip().rstrip("'") != "(((M or M) and not M) or M)":
        raise SystemExit(f"check-java-images: {path}: the condition is not one this can read: {shape}")
    return [re.compile(one) for one in found]


def says_java(path):
    """What the chart's condition answers for an image's name, as a function of the name."""
    java, folder, other, after_all = patterns(path)
    return lambda name: bool((java.search(name) or folder.search(name)) and not other.search(name)
                             or after_all.search(name))


def main(arguments):
    names = {**{n: True for n in JAVA}, **{n: False for n in NOT_JAVA}, **WRONG_BUT_KNOWN}
    if arguments == ["--names"]:
        for name, java in names.items():
            print("java" if java else "other", name)
        return
    if len(arguments) != 1:
        raise SystemExit(__doc__)
    says = says_java(arguments[0])
    wrong = []
    for name, expected in names.items():
        said = says(name)
        if said != expected:
            wrong.append(f"{name} is {'marked' if said else 'not marked'}")
    if wrong:
        raise SystemExit("check-java-images: not as the list says:\n  " + "\n  ".join(wrong))
    print(f"{len(JAVA)} images of Java programs are marked and {len(NOT_JAVA)} others are not; "
          f"{len(WRONG_BUT_KNOWN)} names it is known to get wrong still are")


if __name__ == "__main__":
    main(sys.argv[1:])
