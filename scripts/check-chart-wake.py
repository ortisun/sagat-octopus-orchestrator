#!/usr/bin/env python3
"""Render and check the Helm contract for the worker wake transport."""

from pathlib import Path
import shutil
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
CHART = ROOT / "infra" / "helm"
VALUES = CHART / "examples" / "ha.yaml"
EVENTS = ROOT / "contracts" / "events.asyncapi.yaml"


class ContractError(RuntimeError):
    pass


def render(*settings: str, succeeds: bool = True) -> str:
    command = [
        "helm",
        "template",
        "wake-check",
        str(CHART),
        "-f",
        str(VALUES),
        "--set",
        "schedules.autoHandover.enabled=false",
    ]
    for setting in settings:
        command.extend(["--set", setting])
    completed = subprocess.run(command, capture_output=True, text=True, check=False)
    if succeeds and completed.returncode != 0:
        raise ContractError(completed.stderr.strip() or "helm template failed")
    if not succeeds and completed.returncode == 0:
        raise ContractError("helm template accepted an invalid wake configuration")
    return completed.stdout if succeeds else completed.stderr


def document(rendered: str, kind: str, name_suffix: str) -> str:
    for candidate in rendered.split("\n---\n"):
        names = [line.strip() for line in candidate.splitlines() if line.startswith("  name: ")]
        if f"kind: {kind}" in candidate and any(
            name.endswith(f"-{name_suffix}") for name in names
        ):
            return candidate
    raise ContractError(f"rendered {kind} ending in {name_suffix!r} was not found")


def require(text: str, fragment: str, context: str) -> None:
    if fragment not in text:
        raise ContractError(f"{context} does not contain {fragment!r}")


def refuse(text: str, fragment: str, context: str) -> None:
    if fragment in text:
        raise ContractError(f"{context} unexpectedly contains {fragment!r}")


def check() -> None:
    event_contract = EVENTS.read_text()
    require(
        event_contract,
        "address: sagat.wake.v1.{tenant}.{namespace}.{activityToken}",
        "AsyncAPI wake channel",
    )
    require(event_contract, "x-stored: false", "AsyncAPI wake channel")

    off = render("wake.enabled=false")
    off_engine = document(off, "Deployment", "engine")
    off_control = document(off, "Deployment", "control-plane")
    off_control_egress = document(off, "NetworkPolicy", "control-plane-egress")
    refuse(off_engine, "SAGAT_WAKE", "engine with wake disabled")
    refuse(off_control, "SAGAT_WAKE", "control plane with wake disabled")
    refuse(off_control_egress, "port: 4222", "control-plane egress with wake disabled")

    redis = render(
        "wake.enabled=true",
        "eventTransport=redis",
        "nats.url=",
        "redis.urlSecret=sagat-redis",
        "networkPolicy.enabled=false",
    )
    redis_engine = document(redis, "Deployment", "engine")
    redis_control = document(redis, "Deployment", "control-plane")
    require(redis_engine, "name: SAGAT_WAKE", "Redis engine local wake")
    refuse(redis_engine, "SAGAT_NATS_WAKE_CREDENTIALS_FILE", "Redis engine")
    refuse(redis_control, "SAGAT_WAKE", "Redis control plane")

    enabled = render(
        "wake.enabled=true",
        "eventTransport=nats",
        "nats.wakeCredentialsSecret=sagat-nats-wake",
    )
    enabled_engine = document(enabled, "Deployment", "engine")
    enabled_control = document(enabled, "Deployment", "control-plane")
    enabled_control_egress = document(enabled, "NetworkPolicy", "control-plane-egress")
    for workload, key in [
        (enabled_engine, "engine.creds"),
        (enabled_control, "control-plane.creds"),
    ]:
        require(workload, "name: SAGAT_WAKE", "NATS wake workload")
        require(workload, "name: SAGAT_NATS_WAKE_CREDENTIALS_FILE", "NATS wake workload")
        require(workload, "mountPath: /etc/sagat/nats-wake", "NATS wake workload")
        require(workload, key, "NATS wake workload identity")
        require(workload, "secretName:", "NATS wake workload identity")
        require(workload, "sagat-nats-wake", "NATS wake workload identity")
    require(enabled_control_egress, "port: 4222", "control-plane NATS wake egress")

    refused = render(
        "wake.enabled=true",
        "eventTransport=nats",
        "nats.wakeCredentialsSecret=",
        succeeds=False,
    )
    require(refused, "nats.wakeCredentialsSecret is required", "production refusal")

    development = render(
        "environment=dev",
        "wake.enabled=true",
        "eventTransport=nats",
        "nats.wakeCredentialsSecret=",
    )
    development_engine = document(development, "Deployment", "engine")
    development_control = document(development, "Deployment", "control-plane")
    require(development_engine, "name: SAGAT_WAKE", "development local wake")
    refuse(development_engine, "SAGAT_NATS_WAKE_CREDENTIALS_FILE", "development local wake")
    refuse(development_control, "SAGAT_WAKE", "development control plane without wake credentials")


def main() -> int:
    if shutil.which("helm") is None:
        print("helm is required to check the wake chart contract", file=sys.stderr)
        return 2
    try:
        check()
    except ContractError as error:
        print(f"wake chart contract failed: {error}", file=sys.stderr)
        return 1
    print("wake chart contract passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
