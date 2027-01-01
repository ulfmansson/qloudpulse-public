{{- define "qloudpulse-agent.labels" -}}
app.kubernetes.io/name: qloudpulse-agent
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version }}
{{- end }}

{{- define "qloudpulse-agent.selectorLabels" -}}
app.kubernetes.io/name: qloudpulse-agent
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end }}

{{/* A label key as a metric label's name: team stays team, app.kubernetes.io/name becomes app_kubernetes_io_name. */}}
{{- define "qloudpulse-agent.labelName" -}}
{{- regexReplaceAll "[^a-zA-Z0-9_]" . "_" -}}
{{- end }}

{{/*
The node labels the agent sends, as a YAML list: what a node is, so that qloudpulse can price it. Kubernetes or the
cloud sets them and they describe the machine, so they are sent without being listed in the values. A node sends only
the ones it carries. qloudpulse reads them by name: docs/agent.md, "What each node is", and scripts/check-chart.sh
list the same ten, and change with this list.
*/}}
{{- define "qloudpulse-agent.nodeLabels" -}}
- node.kubernetes.io/instance-type
- topology.kubernetes.io/region
- topology.kubernetes.io/zone
- kubernetes.io/os
- kubernetes.azure.com/priority
- kubernetes.azure.com/scalesetpriority
- kubernetes.azure.com/agentpool
- node-role.kubernetes.io/master
- node-role.kubernetes.io/infra
- node-role.kubernetes.io/worker
{{- end }}

{{/*
The environment variables that say a container runs Java (runtimeHint), as a YAML list. Only their names are looked
for: what they are set to is dropped before anything reads it.
*/}}
{{- define "qloudpulse-agent.javaVariables" -}}
- JAVA_TOOL_OPTIONS
- JDK_JAVA_OPTIONS
- _JAVA_OPTIONS
- JAVA_OPTS
- JAVA_HOME
- CATALINA_OPTS
- SPRING_PROFILES_ACTIVE
{{- end }}

{{/*
The same for .NET. Each is matched whole and as it is written here, since a program on Linux reads them so. The last two
are what the OpenTelemetry Operator sets on a container it adds its .NET agent to.
*/}}
{{- define "qloudpulse-agent.dotnetVariables" -}}
- ASPNETCORE_ENVIRONMENT
- DOTNET_ENVIRONMENT
- ASPNETCORE_URLS
- ASPNETCORE_HTTP_PORTS
- DOTNET_gcServer
- DOTNET_GCHeapHardLimit
- DOTNET_GCHeapHardLimitPercent
- CORECLR_ENABLE_PROFILING
- DOTNET_STARTUP_HOOKS
{{- end }}

{{/*
Whether an image's name says Java, as an OTTL condition on the resource k8s_cluster makes for a container. It reads the
last part of the name alone, so neither a registry's host nor a team's folder can match: a runtime or a program that
runs on one, as a whole word with or without a version's digits (openjdk, java17, cp-kafka). Debezium's images are named
after their part, so for those the folder counts.
A word in the second list says it is something else named after such a program: kafka-exporter is written in Go. The
third list is the names that word would wrongly take out. scripts/check-java-images.py has the names this was tried on.
*/}}
{{- define "qloudpulse-agent.javaImage" -}}
{{- $java := list "java" "jre" "jdk" "openjdk" "temurin" "corretto" "amazoncorretto" "zulu" "liberica" "semeru" "graalvm"
      "tomcat" "jetty" "wildfly" "spring" "keycloak" "kafka" "zookeeper" "cassandra" "elasticsearch" "opensearch"
      "logstash" "solr" "activemq" "jenkins" "sonarqube" "nexus3" "neo4j" "flink" "spark" "trino" "debezium" -}}
{{- $other := list "exporter" "operator" "ui" "dashboard" "dashboards" "console" "client" "clients" "cli" "proxy"
      "consumer" "producer" "curator" "medusa" "backup" "monitor" "head" "hq" "sidecar" "fluentd" "fluent" "python"
      "nodejs" "golang" "go" "php" "ruby" "dotnet" "rust" -}}
{{- $javaAfterAll := list "keycloak-operator" "flink-kubernetes-operator" "kafka-ui" -}}
{{- $name := "resource.attributes[\"container.image.name\"]" -}}
((IsMatch({{ $name }}, "(^|[/._-])({{ join "|" $java }})[0-9]*([._-][^/]*)?$") or IsMatch({{ $name }}, "(^|/)debezium/[^/]+$")) and not IsMatch({{ $name }}, "(^|[/._-])({{ join "|" $other }})([._-][^/]*)?$")) or IsMatch({{ $name }}, "(^|/)({{ join "|" $javaAfterAll }})$")
{{- end }}

{{/*
Whether an image's name says .NET, as an OTTL condition like the one above. Any of four things says so:
  1. It is one of Microsoft's own, under dotnet/ in its registry, or its Aspire dashboard.
  2. It is a copy of one of those in another registry: a folder dotnet/ and then one of the names Microsoft has there.
     A folder dotnet/ with any other name in it is a team's, and says nothing.
  3. The last part of the name has the runtime's own name in it as a whole word, with or without a version's digits
     (dotnet-runtime, dotnet8, aspnet, orders-dotnet).
  4. It is a program that runs on .NET, by the whole last part of the name, so that neither a program's exporter nor
     a service of a company's own that is named after one matches. Where that part alone is too common a name, its
     folder counts too. scripts/check-dotnet-images.py says for each where its own source or docs say so.
An image that says Java as well is Java (mcr.microsoft.com/dotnet/spark): where this is used, Java is asked first.
*/}}
{{- define "qloudpulse-agent.dotnetImage" -}}
{{- $microsofts := list "aspnet" "runtime" "runtime-deps" "sdk" "samples" "monitor" "monitor/base" "aspire-dashboard"
      "reverse-proxy" "yarp" "framework/(runtime|aspnet|wcf|sdk|samples)" -}}
{{- $programs := list "bagetter" "btcpayserver" "data-api-builder" "duplicati" "jackett" "jellyfin" "kavita" "kurrentdb"
      "lidarr" "nethermind" "nopcommerce" "ombi" "orchardcore-cms-linux" "prowlarr" "radarr" "ravendb" "readarr"
      "servicecontrol(-audit|-monitoring)?" "servicepulse" "sonarr" "squidex"
      "bitwarden/(admin|api|attachments|events|icons|identity|notifications|scim|sso)" "eventstore/eventstore"
      "microsoft/garnet" "octopusdeploy/(octopusdeploy|tentacle|kubernetes-agent-tentacle)" "technitium/dns-server" -}}
{{- $name := "resource.attributes[\"container.image.name\"]" -}}
IsMatch({{ $name }}, "^mcr[.]microsoft[.]com/(dotnet/|aspire/(nightly/)?dashboard$)") or IsMatch({{ $name }}, "(^|/)dotnet/((core|nightly)/)?({{ join "|" $microsofts }})$") or IsMatch({{ $name }}, "(^|[/._-])(dotnet|aspnet)(core)?[0-9]*([._-][^/]*)?$") or IsMatch({{ $name }}, "(^|/)({{ join "|" $programs }})$")
{{- end }}

{{/*
How often runtimeHint lists the pods. A list is every pod's whole spec, so this is not collectionInterval. Under five
minutes, which is how long a Prometheus query looks back for a series' last sample.
*/}}
{{- define "qloudpulse-agent.runtimeHintInterval" -}}
4m
{{- end }}

{{/*
What workloadState lets through the filter, as the end of its list of names: nothing when it is off. Whether a
container is ready is in the list already when `images` or `runtimeHint` is on. The last two are what says that a
namespace is there when it has no pods, and that it has a CronJob when none of its runs is going on.
*/}}
{{- define "qloudpulse-agent.workloadStateMetrics" -}}
{{- if .Values.workloadState -}}
{{- if not (or .Values.images .Values.runtimeHint) }}|container\\.ready{{ end -}}
|container\\.(restarts|status\\.reason)|deployment\\.(desired|available)|statefulset\\.(desired|ready)_pods|pod\\.network\\.io|namespace\\.phase|cronjob\\.active_jobs
{{- end -}}
{{- end }}

{{/*
A pod's node selector, as YAML: the one given, with kubernetes.io/os: linux beside it unless it names an operating
system itself. Both images are Linux images, so a pod put on a Windows node would never start. It is added here and
is not a default in values.yaml, so that it holds however the values arrive: a selector of your own cannot replace it,
and an upgrade with --reuse-values, which keeps the older chart's defaults, gets it too.
*/}}
{{- define "qloudpulse-agent.nodeSelector" -}}
{{- toYaml (merge (dict) (default (dict) .) (dict "kubernetes.io/os" "linux")) -}}
{{- end }}

{{/*
The image: repository:tag@digest. With no tag set, the chart's appVersion and its digest from Chart.yaml. A tag you
set never gets that digest, since it is another image's: it gets image.digest if you gave one, and none otherwise.
*/}}
{{- define "qloudpulse-agent.image" -}}
{{- $digest := .Values.image.digest -}}
{{- if and (not .Values.image.tag) (not $digest) -}}
{{- $digest = index .Chart.Annotations "qloudpulse.com/image-digest" -}}
{{- end -}}
{{- printf "%s:%s" .Values.image.repository (.Values.image.tag | default .Chart.AppVersion) -}}
{{- with $digest }}@{{ . }}{{- end -}}
{{- end }}

{{- define "qloudpulse-agent.secretName" -}}
{{- default .Release.Name .Values.existingSecret -}}
{{- end }}

{{/* The port `endpoint` names, or its scheme's own. */}}
{{- define "qloudpulse-agent.endpointPort" -}}
{{- $url := urlParse .Values.endpoint -}}
{{- regexFind "[0-9]+$" (regexFind ":[0-9]+$" $url.host) | default (ternary "80" "443" (eq $url.scheme "http")) -}}
{{- end }}

{{/*
The profiles DaemonSet's labels. Its own app.kubernetes.io/name, so that the Deployment's selector, the metrics pod's
NetworkPolicy and `kubectl logs deploy/...` never take its pods for the metrics pod's.
*/}}
{{- define "qloudpulse-agent.profiles.selectorLabels" -}}
app.kubernetes.io/name: qloudpulse-agent-profiles
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end }}

{{- define "qloudpulse-agent.profiles.labels" -}}
{{ include "qloudpulse-agent.profiles.selectorLabels" . }}
app.kubernetes.io/part-of: qloudpulse-agent
app.kubernetes.io/version: {{ index .Chart.Annotations "qloudpulse.com/alloy-version" | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version }}
{{- end }}

{{/*
Alloy's image, as qloudpulse-agent.image does it for the Collector: with no tag set, the version and digest Chart.yaml
pins (qloudpulse.com/alloy-version and qloudpulse.com/alloy-image-digest); a tag you set gets profiles.image.digest or
none, never the chart's digest.
*/}}
{{- define "qloudpulse-agent.profiles.image" -}}
{{- $image := .Values.profiles.image -}}
{{- $digest := $image.digest -}}
{{- if and (not $image.tag) (not $digest) -}}
{{- $digest = index .Chart.Annotations "qloudpulse.com/alloy-image-digest" -}}
{{- end -}}
{{- printf "%s:%s" $image.repository ($image.tag | default (index .Chart.Annotations "qloudpulse.com/alloy-version")) -}}
{{- with $digest }}@{{ . }}{{- end -}}
{{- end }}

{{/*
The OTTL statements that put a pod's workload on its series, from what k8s_attributes found. The agent's own series and
those the OTLP receiver makes have to say it alike, or nothing could be read from the two together.
*/}}
{{- define "qloudpulse-agent.workloadLabels" -}}
# One workload name and kind. A CronJob comes last, so it wins over the Job it made.
- set(attributes["k8s_workload_name"], resource.attributes["k8s.deployment.name"]) where resource.attributes["k8s.deployment.name"] != nil
- set(attributes["k8s_workload_kind"], "Deployment") where resource.attributes["k8s.deployment.name"] != nil
- set(attributes["k8s_workload_name"], resource.attributes["k8s.statefulset.name"]) where resource.attributes["k8s.statefulset.name"] != nil
- set(attributes["k8s_workload_kind"], "StatefulSet") where resource.attributes["k8s.statefulset.name"] != nil
- set(attributes["k8s_workload_name"], resource.attributes["k8s.daemonset.name"]) where resource.attributes["k8s.daemonset.name"] != nil
- set(attributes["k8s_workload_kind"], "DaemonSet") where resource.attributes["k8s.daemonset.name"] != nil
- set(attributes["k8s_workload_name"], resource.attributes["k8s.job.name"]) where resource.attributes["k8s.job.name"] != nil
- set(attributes["k8s_workload_kind"], "Job") where resource.attributes["k8s.job.name"] != nil
- set(attributes["k8s_workload_name"], resource.attributes["k8s.cronjob.name"]) where resource.attributes["k8s.cronjob.name"] != nil
- set(attributes["k8s_workload_kind"], "CronJob") where resource.attributes["k8s.cronjob.name"] != nil
{{- end }}

{{/*
What a JVM is asked for (jvm.enabled), as a YAML list. This and jvmLabels below are all that is Java's own: the OTLP
receiver, how it finds the pod and how it drops the rest do not know which runtime sends (templates/otlp-*.yaml). A
second runtime is two more lists like these, a switch of its own, and a line in each of the two otlp helpers.
  name    the metric, as OpenTelemetry's semantic conventions call it
  series  what it is called when it leaves, before the exporter writes its dots as underscores and adds the unit
  unit    the unit it is said to have, whatever the app says
  kind    value: the last one is sent. histogram: how many and their sum are sent, as <series>.count and <series>.sum,
          over everything the labels do not tell apart. No bucket is.
  labels  the data point's attributes that are sent. A point without one of them is dropped.
docs/agent.md, "What a JVM uses of its memory", and scripts/check-jvm-metrics.py name the same ones, and change with this.
*/}}
{{- define "qloudpulse-agent.jvmMetrics" -}}
- { name: jvm.memory.used, series: jvm.memory.used, unit: By, kind: value, labels: [jvm.memory.type, jvm.memory.pool.name] }
- { name: jvm.memory.committed, series: jvm.memory.committed, unit: By, kind: value, labels: [jvm.memory.type, jvm.memory.pool.name] }
- { name: jvm.memory.limit, series: jvm.memory.limit, unit: By, kind: value, labels: [jvm.memory.type, jvm.memory.pool.name] }
- { name: jvm.memory.used_after_last_gc, series: jvm.memory.used_after_last_gc, unit: By, kind: value, labels: [jvm.memory.type, jvm.memory.pool.name] }
- { name: jvm.gc.duration, series: jvm.gc.duration.seconds, unit: s, kind: histogram, labels: [jvm.gc.name] }
{{- end }}

{{/*
Every value each of those labels may have, as regular expressions for the whole value. A label's value is text the app
chose, so one that is not here is not sent, and its point is dropped: neither a secret nor an endless number of series
can come in that way. They are the names the JVMs give their memory pools and collectors.
*/}}
{{- define "qloudpulse-agent.jvmLabels" -}}
jvm.memory.type:
- heap|non_heap
jvm.memory.pool.name:
# HotSpot's: what is no heap, then G1, Parallel, Serial, ConcurrentMarkSweep, ZGC, Shenandoah and Epsilon.
- CodeCache|Code Cache|CodeHeap '(non-nmethods|profiled nmethods|non-profiled nmethods)'|Metaspace|Compressed Class Space
- G1 (Eden Space|Survivor Space|Old Gen)|PS (Eden Space|Survivor Space|Old Gen|Perm Gen)|(Par )?(Eden|Survivor) Space|Tenured Gen|CMS Old Gen
- ZHeap|ZGC (Young|Old) Generation|Shenandoah( Young Gen| Old Gen)?|Epsilon Heap
# OpenJ9's.
- class storage|miscellaneous non-heap storage|JIT (code|data) cache|tenured(-[LS]OA)?|nursery-(allocate|survivor)|balanced-(eden|survivor|old|reserved)
# Those of GraalVM's native images.
- eden space|survivor space|old generation space|epsilon heap
jvm.gc.name:
# HotSpot's, OpenJ9's, then those of GraalVM's native images.
- G1 (Young Generation|Old Generation|Concurrent GC)|PS (Scavenge|MarkSweep)|Copy|MarkSweepCompact|ParNew|ConcurrentMarkSweep
- ZGC( (Minor |Major )?(Cycles|Pauses))?|Shenandoah (Cycles|Pauses)|Epsilon
- scavenge|global( garbage collect)?|partial gc
- young generation scavenger|complete scavenger|epsilon scavenger
{{- end }}

{{/*
What takes in metrics from the company's own apps, over OTLP (templates/otlp-*.yaml). It is there when a runtime's
switch asks for it. It is a pod of its own: any pod in the cluster can send to it, and the pod that reads the cluster
for the cost split must not be the one such a pod can fill.
*/}}
{{- define "qloudpulse-agent.otlp.enabled" -}}
{{- if (.Values.jvm).enabled }}true{{ end -}}
{{- end }}

{{/* The metrics it lets in, of every runtime whose switch is on. */}}
{{- define "qloudpulse-agent.otlp.metrics" -}}
{{- if (.Values.jvm).enabled }}
{{ include "qloudpulse-agent.jvmMetrics" . }}
{{- end }}
{{- end }}

{{/* The values it lets each label have, of every runtime whose switch is on. */}}
{{- define "qloudpulse-agent.otlp.labelValues" -}}
{{- if (.Values.jvm).enabled }}
{{ include "qloudpulse-agent.jvmLabels" . }}
{{- end }}
{{- end }}

{{/*
The collector that may pass on the metrics of other pods (jvm.collector), as YAML: its namespace, its name, and the
attribute k8s_attributes puts a workload of its kind in. Nothing when none is named. The names end up in the config's
statements, so what is no Kubernetes name is refused here too, for a render that skips the schema.
*/}}
{{- define "qloudpulse-agent.otlp.collector" -}}
{{- $collector := (.Values.jvm).collector | default dict -}}
{{- $namespace := $collector.namespace | default "" | toString -}}
{{- $kind := $collector.kind | default "" | toString -}}
{{- $name := $collector.name | default "" | toString -}}
{{- if or $namespace $kind $name -}}
{{- if not (.Values.jvm).enabled }}{{ fail "jvm.collector needs jvm.enabled=true" }}{{ end -}}
{{- if not (and $namespace $kind $name) }}{{ fail "jvm.collector needs all three of namespace, kind and name" }}{{ end -}}
{{- $attribute := get (dict "Deployment" "k8s.deployment.name" "DaemonSet" "k8s.daemonset.name" "StatefulSet" "k8s.statefulset.name") $kind -}}
{{- if not $attribute }}{{ fail "jvm.collector.kind has to be Deployment, DaemonSet or StatefulSet" }}{{ end -}}
{{- range list $namespace $name -}}
{{- if not (regexMatch "^[a-z0-9]([a-z0-9.-]{0,251}[a-z0-9])?$" .) }}{{ fail "jvm.collector.namespace and jvm.collector.name have to be names of Kubernetes objects" }}{{ end -}}
{{- end -}}
namespace: {{ $namespace | quote }}
name: {{ $name | quote }}
attribute: {{ $attribute }}
{{- end -}}
{{- end }}

{{/* Its labels. Its own app.kubernetes.io/name, for the reason the profiles pods have one. */}}
{{- define "qloudpulse-agent.otlp.selectorLabels" -}}
app.kubernetes.io/name: qloudpulse-agent-otlp
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end }}

{{- define "qloudpulse-agent.otlp.labels" -}}
{{ include "qloudpulse-agent.otlp.selectorLabels" . }}
app.kubernetes.io/part-of: qloudpulse-agent
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version }}
{{- end }}
