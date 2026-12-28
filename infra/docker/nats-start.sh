#!/bin/sh
set -eu

if [ "${SAGAT_WAKE:-false}" != "true" ] || [ "${SAGAT_EVENT_TRANSPORT:-nats}" != "nats" ]; then
    exec nats-server -js -sd /data -m 8222
fi

: "${SAGAT_NATS_ENGINE_WAKE_PASSWORD:?set SAGAT_NATS_ENGINE_WAKE_PASSWORD when SAGAT_WAKE=true}"
: "${SAGAT_NATS_CONTROL_WAKE_PASSWORD:?set SAGAT_NATS_CONTROL_WAKE_PASSWORD when SAGAT_WAKE=true}"
exec nats-server -c /etc/nats/nats-wake.conf
