{{- define "qloudpulse-collect.labels" -}}
app.kubernetes.io/name: qloudpulse-collect
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version }}
{{- end }}

{{- define "qloudpulse-collect.selectorLabels" -}}
app.kubernetes.io/name: qloudpulse-collect
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end }}

{{/*
The image: repository:tag@digest. With no tag set, the chart's appVersion and its digest from Chart.yaml. A tag you
set never gets that digest, since it is another image's: it gets image.digest if you gave one, and none otherwise.
*/}}
{{- define "qloudpulse-collect.image" -}}
{{- $digest := .Values.image.digest -}}
{{- if and (not .Values.image.tag) (not $digest) -}}
{{- $digest = index .Chart.Annotations "qloudpulse.com/image-digest" -}}
{{- end -}}
{{- printf "%s:%s" .Values.image.repository (.Values.image.tag | default .Chart.AppVersion) -}}
{{- with $digest }}@{{ . }}{{- end -}}
{{- end }}

{{/* The ConfigMap the config is read from: the chart's own when `config` is given, else one you manage. */}}
{{- define "qloudpulse-collect.configMapName" -}}
{{- if .Values.config -}}
{{- printf "%s-config" .Release.Name -}}
{{- else -}}
{{- default .Release.Name .Values.existingConfigMap -}}
{{- end -}}
{{- end }}

{{- define "qloudpulse-collect.secretName" -}}
{{- default .Release.Name .Values.existingSecret -}}
{{- end }}

{{- define "qloudpulse-collect.uploadSecretName" -}}
{{- default (printf "%s-upload" .Release.Name) .Values.uploadToken.existingSecret -}}
{{- end }}

{{- define "qloudpulse-collect.serviceAccountName" -}}
{{- default .Release.Name .Values.serviceAccount.name -}}
{{- end }}

{{- define "qloudpulse-collect.claimName" -}}
{{- default .Release.Name .Values.persistence.existingClaim -}}
{{- end }}

{{/*
What the schema cannot say, checked again for a render that skips it (--skip-schema-validation): one place for the
config, and files beside it only where the chart makes the ConfigMap.
*/}}
{{- define "qloudpulse-collect.validate" -}}
{{- if and .Values.config .Values.existingConfigMap -}}
{{- fail "give either config or existingConfigMap, not both: the pod reads one ConfigMap" -}}
{{- end -}}
{{- if and .Values.extraConfigFiles (not .Values.config) -}}
{{- fail "extraConfigFiles go in the ConfigMap the chart makes from config; with existingConfigMap, put them in that ConfigMap" -}}
{{- end -}}
{{- if hasKey .Values.extraConfigFiles "qloudpulse-collect.toml" -}}
{{- fail "extraConfigFiles cannot hold qloudpulse-collect.toml: give the config as config" -}}
{{- end -}}
{{- with .Values.image.digest -}}
{{- if not (regexMatch "^sha256:[0-9a-f]{64}$" .) -}}
{{- fail (printf "image.digest %q is not sha256:<64 hex digits>" .) -}}
{{- end -}}
{{- end -}}
{{- end }}
