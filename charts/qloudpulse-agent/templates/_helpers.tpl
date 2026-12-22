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
How often runtimeHint lists the pods. A list is every pod's whole spec, so this is not collectionInterval. Under five
minutes, which is how long a Prometheus query looks back for a series' last sample.
*/}}
{{- define "qloudpulse-agent.runtimeHintInterval" -}}
4m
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
