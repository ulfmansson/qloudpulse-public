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
