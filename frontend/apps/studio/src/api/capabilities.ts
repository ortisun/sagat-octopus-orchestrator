import { useQuery } from '@tanstack/react-query';
import { useApp } from '../app/context';
import type { components } from './schema';

type Version = Pick<components['schemas']['PlatformVersion'], 'capabilities'>;

/** A missing or older answer cannot enable editing. New names are additive. */
export function readCapabilities(version?: Version) {
  const names = Array.isArray(version?.capabilities) ? version.capabilities : [];
  return {
    collectionOperators: names.includes('workflow.collection-operators'),
    resetReapply: names.includes('workflow.reset-reapply'),
  };
}

export function useCapabilities() {
  const { ep } = useApp();
  const query = useQuery({
    queryKey: ['platform', 'version'],
    queryFn: ({ signal }) => ep.platformVersion(signal),
  });
  return readCapabilities(query.isSuccess ? query.data : undefined);
}
