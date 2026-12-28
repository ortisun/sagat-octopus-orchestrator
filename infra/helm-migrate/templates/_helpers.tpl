{{- define "migrate.name" -}}
{{- printf "%s-migrate" .Release.Name -}}
{{- end -}}

{{- define "migrate.labels" -}}
app.kubernetes.io/name: sagat-octopus-migrate
app.kubernetes.io/instance: {{ .Release.Name | quote }}
{{- end -}}
