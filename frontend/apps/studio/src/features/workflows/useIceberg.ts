import { useQuery } from '@tanstack/react-query';
import { useApp, useCan, useNamespace } from '../../app/context';
import { connectionsApi } from '../connections/api';

export function useNamespaceId() {
  const { ep } = useApp();
  const slug = useNamespace();
  const canRead = useCan('namespace:read');
  const namespaces = useQuery({ queryKey: ['namespaces'], enabled: canRead, queryFn: ({ signal }) => ep.namespaces(signal) });
  return canRead && namespaces.isSuccess ? namespaces.data.items.find(n => n.slug === slug)?.id : undefined;
}

export function useIceberg() {
  const { api } = useApp();
  const namespace = useNamespaceId();
  const drivers = useQuery({
    queryKey: ['database-drivers', namespace], retry: false, enabled: namespace !== undefined,
    queryFn: ({ signal }) => connectionsApi(api, namespace!).drivers(signal),
  });
  return namespace !== undefined && drivers.isSuccess && drivers.data.items.some(driver => driver.id === 'iceberg');
}
