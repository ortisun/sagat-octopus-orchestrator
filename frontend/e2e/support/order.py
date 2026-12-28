"""Operate an order through the Python SDK without printing the payload or journal."""
import asyncio
import json
import os
import sys
from uuid import uuid4

from sagat_octopus_orchestrator import ClientConfig, SagatClient, SagatError


async def resolve(client: SagatClient, run: str) -> None:
    before = await client.get(run)
    assert before.status == "MANUAL_REVIEW"
    key = str(uuid4())

    async def decide():
        return await client.operate(
            run, "RESOLVE_STEP", "Fixture reservation was recorded before the reply was lost.",
            step_id="reserve", outcome="SUCCEEDED", expected_run_version=before.version,
            idempotency_key=key,
        )

    try:
        first = await decide()
    except SagatError as exc:
        if exc.status != 403:
            raise
        print(json.dumps({"denied": exc.status}))
        return
    replay = await decide()
    print(json.dumps({"accepted": first.accepted, "replay": replay.accepted}))


async def inspect(client: SagatClient, run: str) -> None:
    completed = await client.get(run)
    cursor = None
    events = []
    while True:
        page = await client.events(run, cursor=cursor, limit=5)
        events.extend(event.event_type for event in page.items if event.step_id == "reserve")
        cursor = page.next_cursor
        if not cursor:
            break
    print(json.dumps({
        "status": completed.status, "version": completed.version_id,
        "leases": events.count("step.leased"), "decisions": events.count("step.resolved"),
    }))


async def main() -> None:
    operation, *args = sys.argv[1:]
    config = ClientConfig(
        api_url=os.environ["STUDIO_ORIGIN"] + "/v1",
        namespace=os.environ["STUDIO_NAMESPACE"],
        token=os.environ["STUDIO_ORDER_TOKEN"],
        timeout=5,
    )
    key = str(uuid4())
    async with SagatClient(config) as client:
        if operation == "resolve":
            await resolve(client, args[0])
            return
        if operation == "inspect":
            await inspect(client, args[0])
            return
        assert operation == "start"
        workflow, version, data = args
        first = await client.start(workflow, json.loads(data), version_id=version, idempotency_key=key)
        replay = await client.start(workflow, json.loads(data), version_id=version, idempotency_key=key)
        observed = await client.get(first.run_id)
        print(json.dumps({"run": first.run_id, "replay": replay.run_id, "pin": observed.version_id}))


if __name__ == "__main__":
    asyncio.run(main())
