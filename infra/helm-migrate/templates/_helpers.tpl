{{- define "migrate.name" -}}
{{- printf "%s-migrate" .Release.Name -}}
{{- end -}}

{{- define "migrate.labels" -}}
app.kubernetes.io/name: sagat-octopus-migrate
app.kubernetes.io/instance: {{ .Release.Name | quote }}
{{- end -}}

{{- define "migrate.peer" -}}
namespaceSelector:
  matchLabels:
    kubernetes.io/metadata.name: {{ required "a dependency namespace is required" .namespace | quote }}
podSelector:
  matchLabels:
    {{- required "select explicit dependency pods" .podLabels | toYaml | nindent 4 }}
{{- end -}}
