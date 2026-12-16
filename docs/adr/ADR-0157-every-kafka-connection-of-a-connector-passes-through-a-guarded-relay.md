# ADR-0157: Every Kafka connection of a connector passes through a relay that judges it with the broker guard

**Status:** Accepted (2026-12-15), when the third reading of the independent security review of the change that
builds it found nothing open
**Decided by:** agent, under the owner's delegation to decide open questions for the stronger option (Owner decision
2026-11-20-6), for a blocker of release 0.3.0 the owner adopted in the plan of versions (Owner decision 2026-12-12-1).
The owner may overrule it.
**Refines / supersedes:** refines ADR-0025 (outbound brokers apply the guard before the library connects); supersedes none
**Enforced by:** the unit tests of `crates/infra-connectors/src/relay.rs` and `kafka.rs`, and two integration tests
against a real Kafka: `a_broker_the_kafka_cluster_advertises_is_judged_by_the_guard` (`outbound_brokers.rs`) and
`a_kafka_reader_stops_when_the_cluster_advertises_a_broker_the_guard_refuses` (`connectors.rs`), both under
`tests/integration/events-webhooks-messaging/`

## Context

A Kafka client library opens its own sockets. The broker guard (`crates/infra-connectors/src/guard.rs`) judged only the
bootstrap servers of a connector, before the library connected. The library then:

- resolves the bootstrap names again when it connects, so a second DNS answer can lead it elsewhere;
- connects to every broker the cluster advertises in its metadata (the advertised listeners), which nobody judged.

A tenant who controls a Kafka cluster, or its DNS, can therefore lead the engine to any address the engine can reach,
the platform's own services included. Until now this was a recorded limit: the default policy of a namespace allows
nothing, and the operator was told to restrict the network of the engine. The plan of versions lists it as a blocker of
0.3.0.

NATS and Redis no longer have this gap. Their clients dial exactly the addresses the guard returned, and the NATS
client ignores the servers a server advertises. rskafka 0.6 has no hook to choose the address of a connection. It is
vendored as an exact snapshot that `scripts/check-vendor.py` checks byte by byte. It does have one optional transport:
a SOCKS5 proxy (feature `transport-socks5`). With that feature the library opens a TCP connection to the proxy and asks
it to CONNECT to `host:port`, using the name as written in the configuration or in the metadata. It never resolves the
name itself. TLS is then negotiated through the proxied stream, with the broker's name as the server name.

## Decision

1. Every connection that a Kafka client of a connector opens, whether a consumer or a publisher, MUST go through a relay
   that belongs to that client. The relay is a SOCKS5 listener on `127.0.0.1`, on a port the system chooses.
2. Nothing of the client may outlive its relay:
   - the relay MUST live inside the future that uses the client, never as a task of its own;
   - every task that holds the client, such as a partition reader, MUST be aborted when that future is dropped, even
     when the supervisor aborts the consumer before it could stop them.

   A leftover task would retry against the relay's port after the relay closed. Another tenant's relay can later take
   that port and judge the attempt under its own policy.
3. For each CONNECT, the relay MUST judge the requested host and port with `BrokerGuard::resolve`, for the connector's
   tenant and namespace and with the bootstrap's encryption.
   - It MUST dial only the addresses the guard returned, in their order, and stop at the first that answers.
   - It MUST NOT resolve the name again.
   - It MUST NOT cut the guard's answer short: the guard may be writing the audit record of a refusal. The guard
     bounds its own lookup of the tenant's name to 10 seconds, after the name was judged, and counts a lookup that
     takes longer as a network failure. The bound is in the shared guard, so it applies to the NATS and Redis
     connections too, which waited on a lookup with no end before.
4. When the guard refuses, the relay MUST dial nothing and MUST answer SOCKS5 reply `0x02`, "connection not allowed by
   ruleset". The other answers:
   - a network failure, or no checked address that answers: `0x04`, "host unreachable";
   - a command other than CONNECT: `0x07`;
   - an address it cannot read as a broker address: `0x08`;
   - a client that offers no "no authentication" method: `0xFF`.
5. The relay MUST bound what one client can hold:
   - at most 64 relayed connections at once;
   - the greeting and the request within 10 seconds;
   - the dial over every checked address within 10 seconds;
   - a connection that carried nothing for 5 minutes is closed.
6. An open connection MUST be judged again every minute with `BrokerGuard::admits`, on the address it was dialled at and
   with no lookup, as a NATS consumer is. A refusal closes it and counts as a refusal of the client.
7. At the first refusal, the connector MUST stop using the client and report a refusal by the egress policy. rskafka
   retries a failed connection with no end, so a client sent to a refused broker would otherwise wait for ever.
   - A consumer stops with "the egress policy of the namespace does not allow a broker the Kafka cluster advertises".
     It tells its partition readers to stop, waits 10 seconds for all of them together, then aborts the rest.
   - A publisher fails the delivery as `Denied`.

   Every wait of a consumer on the broker MUST also end when the consumer is told to stop.
8. TLS stays end to end. The relay copies bytes in both directions and never reads them.

## Considered options

1. **A relay inside the process, through rskafka's SOCKS5 transport (chosen).**
   - The vendored snapshot does not change.
   - Every connection is judged when it is opened, with the same guard as NATS and Redis: the namespace policy, the
     platform's own addresses, and DNS pinning.
   - The cost is one small dependency (`async-socks5` 0.6, which rskafka uses as the client), a loopback port while a
     client lives, and one more copy of the bytes.
2. **Patch the vendored rskafka with a hook that chooses the address.**
   - It lost because the snapshot exists only to move one codec version, and it is checked byte by byte.
   - A patch would make the project the maintainer of a Kafka client.
3. **Read the metadata first and check the advertised brokers before using the client.**
   - It lost because the library still resolves each name again when it connects, so DNS can change the answer.
   - The metadata can also change between the check and the connection. The window stays open.
4. **Move to librdkafka (rdkafka), which has a resolve callback.**
   - It lost because it adds a C library to the engine image and to every build.
   - It would rewrite both Kafka paths for a fix that the current library can already support.
5. **Keep the limit and rely on the network of the engine.**
   - It lost because the plan of versions makes this a release blocker.
   - A policy that the platform states must also be enforced by the platform.

## Consequences

**Advertised hosts must be allowed.** The egress policy of a namespace must now allow every host the cluster
advertises, and not only the bootstrap hosts. A cluster that advertises a name or an address outside the policy stops
working after the upgrade, and the release notes must say so. An advertised literal address is judged as that address.
A policy that narrows takes effect on open connections within a minute.

**Failures that are not refusals.** A broker that does not answer (`0x04`), or whose advertised name the relay cannot
read as a broker address (`0x08`, for instance a name with an underscore), is retried by rskafka with no end, as it was
before this change. A consumer stays in that state until it is stopped, or until its reader gives up after its own
failures. A publish ends at its timeout.

**IPv6.** rskafka splits a broker address on `:` before it asks the proxy. A cluster can therefore not be reached at
an IPv6 literal, whether it is advertised or given as a bootstrap server. Such a cluster must use names.

**Loopback.** Any process that shares the engine's network namespace can connect to a relay while it lives. In the
chart, that is the engine and, when OpenBao is enabled, the OpenBao Agent sidecar. Such a process:
- reaches only what the guard allows for that connector's namespace, and never the platform's own services;
- can send a CONNECT for a refused name, which stops the consumer or denies the publish, and writes a denial audit
  record in that namespace for a host name it chooses;
- can hold the relay's 64 connections: an idle one for up to 5 minutes, and one that keeps carrying bytes to a broker
  the policy allows for as long as it does. Meanwhile the client waits.

A deployment outside Kubernetes MUST NOT run the engine where untrusted local users share its loopback.

**Observability.** Each refusal increments `connector_relay_refusals_total{kind="KAFKA", when}`, where `when` is
`connect` for a broker refused when the client asked for it and `recheck` for an open connection that a narrowed policy
closed. The metric has no tenant label. A refusal is also the guard's denial, so it is audited in the namespace. The
relay logs it with the tenant and the namespace, never the host. A stopped consumer reports it as its `lastError`.

**Rollback.** Revert the change. The consumer and the publisher then connect directly again, and the gap is back.

## Evidence

- The relay's unit tests (`crates/infra-connectors/src/relay.rs`):
  - a host the guard refuses is never dialled and gets reply `0x02`;
  - the work hears of a refusal while it waits;
  - with the real `PolicyGuard`, an advertised platform address and a loopback address are refused although the
    policy allows their networks, and each refusal is audited;
  - a name is dialled at the address the guard returned and never looked up again, and the checked addresses are
    tried in order;
  - an open connection is closed when the policy narrows, and the work hears of it;
  - a connection that carries nothing is closed, and one that carries stays open;
  - an IPv6 literal is judged as that address, and a bracketed name is refused;
  - a CONNECT with no authentication is the only request served;
  - every byte value crosses the relay unchanged, as a TLS record must;
  - the 64-connection bound holds;
  - the relay and its connections end with its work.
- The consumer's unit tests (`crates/infra-connectors/src/kafka.rs`):
  - readers that do not stop are aborted after one bound for all of them;
  - readers are aborted when the consumer is dropped before its wind-down. Without the abort, this test was seen to
    fail;
  - a wind-down over a reader that already ended and one that does not stop aborts the stuck one only. It was seen
    to fail first, with "JoinHandle polled after completion", the defect the second review found;
  - a wait on the broker ends when the consumer is told to stop, and when a broker is refused.
- The integration tests, against a real Kafka whose advertised listener is `127.0.0.1:<port>`:
  - the bootstrap is `localhost:<port>`, and a guard allows `localhost` but not `127.0.0.1`;
  - before this change the publish succeeded (seen failing: `left: Ok(())`, `right: Err(Denied)`). With it, the publish
    is refused as `Denied`, and the same publish succeeds when every broker is allowed;
  - a consumer stops with the refusal and does not wait on the broker it was refused;
  - the existing real Kafka publish and the two end-to-end Kafka stories pass through the relay.
- `scripts/check-vendor.py` still passes: the snapshot is unchanged.
- An independent security review of the first version found that readers could outlive the relay, that open
  connections were not judged again, that the loopback exposure was understated, and that several claims had no test.
  Each is answered above. Its second reading closed those findings and found the wind-down panic, which is fixed
  above, along with the lookup bound and the metric it asked for.

**Not proven by a test.** TLS through the relay is not tested against a TLS Kafka: the test Kafka is plaintext. The
claim rests on two facts. The relay is byte-transparent, which is tested. rskafka's TLS code takes the server name from
the broker's name and is unchanged.
