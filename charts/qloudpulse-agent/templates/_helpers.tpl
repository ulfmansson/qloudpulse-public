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
