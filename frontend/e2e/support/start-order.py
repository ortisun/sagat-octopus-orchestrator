"""Start a pinned order through the Python SDK and repeat its idempotent request."""
import asyncio
import json
import os
import sys
from uuid import uuid4

from sagat_octopus_orchestrator import ClientConfig, SagatClient


async def main() -> None:
    workflow, version, data = sys.argv[1:]
    config = ClientConfig(
        api_url=os.environ["STUDIO_ORIGIN"] + "/v1",
        namespace=os.environ["STUDIO_NAMESPACE"],
        token=os.environ["STUDIO_TOKEN_OPERATOR"],
        timeout=5,
    )
    key = str(uuid4())
    async with SagatClient(config) as client:
        first = await client.start(workflow, json.loads(data), version_id=version, idempotency_key=key)
        replay = await client.start(workflow, json.loads(data), version_id=version, idempotency_key=key)
        observed = await client.get(first.run_id)
        print(json.dumps({"run": first.run_id, "replay": replay.run_id, "pin": observed.version_id}))


if __name__ == "__main__":
    asyncio.run(main())
