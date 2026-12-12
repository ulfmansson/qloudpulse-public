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

{{/* The Secret the setup code reaches the pod through. */}}
{{- define "qloudpulse-collect.setupSecretName" -}}
{{- printf "%s-setup" .Release.Name -}}
{{- end }}

{{/*
Where the client's config is. With a setup code, on the volume, where the pod writes it beside the key, the view token
and the source's upload token; otherwise in the read-only ConfigMap.
*/}}
{{- define "qloudpulse-collect.configPath" -}}
{{- if .Values.setup.code -}}
/var/lib/qloudpulse/config/qloudpulse-collect.toml
{{- else -}}
/etc/qloudpulse/qloudpulse-collect.toml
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
{{- if .Values.setup.code -}}
{{- if or .Values.config .Values.existingConfigMap .Values.extraConfigFiles .Values.existingSecret -}}
{{- fail "setup.code sets the config, the key and the view token up in the pod: leave config, existingConfigMap, extraConfigFiles and existingSecret empty with it" -}}
{{- end -}}
{{- if not .Values.persistence.enabled -}}
{{- fail "setup.code needs persistence.enabled: the code works once, and what it sets up is kept on the volume" -}}
{{- end -}}
{{- if not (regexMatch "^qpsc_[A-Za-z0-9_-]+$" .Values.setup.code) -}}
{{- fail "setup.code is qpsc_ followed by letters, digits, - and _, as the Offline collection page shows it" -}}
{{- end -}}
{{- if and (not .Values.image.tag) (semverCompare "<=0.2.4" .Chart.AppVersion) -}}
{{- fail (printf "setup.code needs a qloudpulse-collect release that takes a setup code, after 0.2.4; this chart runs %s" .Chart.AppVersion) -}}
{{- end -}}
{{- end -}}
{{- with .Values.image.digest -}}
{{- if not (regexMatch "^sha256:[0-9a-f]{64}$" .) -}}
{{- fail (printf "image.digest %q is not sha256:<64 hex digits>" .) -}}
{{- end -}}
{{- end -}}
{{- end }}
