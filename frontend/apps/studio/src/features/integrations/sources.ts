import { BellRing, Boxes, HardDrive, ListOrdered, Radio, Waypoints } from 'lucide-react';
import type { Connector } from './api';

export const queueSources = {
  SNS: {
    label: 'Amazon SNS', icon: BellRing, eventType: 'sns.notification',
    setup: 'Subscribe the SQS queue to the SNS topic. Enable raw message delivery and publish a JSON object.',
  },
  EVENTBRIDGE: {
    label: 'Amazon EventBridge', icon: Waypoints, eventType: 'eventbridge.event',
    setup: 'Set the SQS queue as the rule target in EventBridge. Forward the full event as a JSON object.',
  },
  S3: {
    label: 'Amazon S3', icon: HardDrive, eventType: 's3.notification',
    setup: 'Send bucket notifications to a standard SQS queue in the same AWS region. Allow the bucket to publish to that queue.',
  },
};
export type Source = Connector['kind'] | keyof typeof queueSources;

export const sources = {
  KAFKA: { label: 'Kafka', icon: Boxes, detail: 'Read a topic' },
  NATS: { label: 'NATS JetStream', icon: Radio, detail: 'Use a durable consumer' },
  SQS: { label: 'Amazon SQS', icon: ListOrdered, detail: 'Receive queue messages' },
  ...queueSources,
};

export const sourceKeys = Object.keys(sources) as Source[];

export function isQueueSource(source: Source): source is keyof typeof queueSources {
  return Object.hasOwn(queueSources, source);
}

export function sourceLabel(source: Source) {
  return sources[source].label + (isQueueSource(source) ? ' via SQS' : '');
}
