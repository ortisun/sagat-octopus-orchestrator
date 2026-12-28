import { useEffect, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import { useApp, useCan } from '../../app/context';
import { Banner } from '../../ui/Banner';
import { isQueueSource, queueSources, sourceKeys, sourceLabel } from './sources';
import type { Source } from './sources';
import { Field } from '../../ui/Field';
import { Button } from '../../ui/Button';
import { ErrorState } from '../../ui/ErrorState';
import { useAnnounce } from '../../ui/Announcer';
import { integrationsApi } from './api';
import type { Connector, ConnectorInput } from './api';

type Auth = 'none' | 'existing' | 'token' | 'user' | 'creds' | 'sasl' | 'aws';
export function IntegrationForm({ namespace, connector, initialSource, onClose }: { initialSource: Source; namespace: string; connector: Connector | undefined; onClose: () => void }) {
  const { api, queries, session } = useApp();
  const canSecret = useCan('secret:manage');
  const announce = useAnnounce();
  const credentialRequest = useRef<string | undefined>(undefined);
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  const settings = connector?.settings;
  const [source, setSource] = useState(initialSource);
  const guide = isQueueSource(source) ? queueSources[source] : undefined;
  const kind = isQueueSource(source) ? 'SQS' : source;
  const form = useRef<HTMLFormElement>(null);
  const [review, setReview] = useState(0);
  useEffect(() => {
    if (review) form.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
  }, [review]);
  const [slug, setSlug] = useState(connector?.slug ?? '');
  const [servers, setServers] = useState(settings && 'servers' in settings ? settings.servers.join('\n') : '');
  const [topic, setTopic] = useState(settings && 'topic' in settings ? settings.topic : '');
  const [startFrom, setStartFrom] = useState<'earliest' | 'latest'>(settings && 'startFrom' in settings ? settings.startFrom : 'earliest');
  const [stream, setStream] = useState(settings && 'stream' in settings ? settings.stream : '');
  const [consumer, setConsumer] = useState(settings && 'consumer' in settings ? settings.consumer : '');
  const [filter, setFilter] = useState(settings && 'filterSubject' in settings ? settings.filterSubject ?? '' : '');
  const [queue, setQueue] = useState(settings && 'queueUrl' in settings ? settings.queueUrl : '');
  const [region, setRegion] = useState(settings && 'region' in settings ? settings.region : '');
  const [status, setStatus] = useState<Connector['status']>(connector?.status ?? 'PAUSED');
  const [eventType, setEventType] = useState(connector?.defaultEventType ?? guide?.eventType ?? '');
  const [auth, setAuth] = useState<Auth>(connector?.secretName || guide ? 'existing' : 'none');
  const [secretName, setSecretName] = useState(connector?.secretName ?? '');
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [token, setToken] = useState('');
  const [mechanism, setMechanism] = useState('SCRAM-SHA-256');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>();
  const [notice, setNotice] = useState<'failed' | 'saved'>();
  const addresses = servers.split(/[\n,]+/).map((value) => value.trim()).filter(Boolean);
  const writingSecret = !['none', 'existing'].includes(auth);
  const validServers = addresses.length > 0 && addresses.every((value) => /^(?:(?:tls|ssl|nats|kafka):\/\/)?(?:[a-zA-Z0-9.-]+|\[[a-fA-F0-9:]+\]):[0-9]{1,5}$/.test(value) && Number(value.split(':').at(-1)) > 0 && Number(value.split(':').at(-1)) <= 65535);
  const secure = kind === 'SQS' ? queue.startsWith('https://') : addresses.every((value) => /^(tls|ssl):\/\//.test(value));
  const validName = /^[a-z][a-z0-9-]{1,61}[a-z0-9]$/.test(slug) && !slug.includes('--');
  const awsQueue = /^https:\/\/sqs[.-]([a-z0-9-]+)\.amazonaws\.com(?:\.cn)?\/\d{12}\/[\w-]{1,80}(?:\.fifo)?$/.exec(queue);
  const validQueue = guide ? !!awsQueue && !(source === 'S3' && queue.endsWith('.fifo')) : /^https:\/\/[^@?#\s]+$/.test(queue);
  const validRegion = /^[a-z0-9-]{1,32}$/.test(region) && (!guide || !awsQueue || region === awsQueue[1]);
  const validType = (!guide && !eventType) || /^[a-zA-Z0-9][a-zA-Z0-9_.:-]{0,127}$/.test(eventType);
  const validReference = /^[a-z][a-z0-9_.-]{0,63}$/.test(secretName);
  const credentialsValid = auth === 'none' ? !guide : auth === 'existing' ? validReference
    : canSecret && (auth === 'token' || auth === 'creds' ? !!token.trim() : !!username.trim() && !!password);
  const validTarget = kind === 'SQS' ? validQueue && validRegion : validServers && (kind === 'KAFKA' ? !!topic.trim() : !!stream.trim() && !!consumer.trim());
  const valid = validName && validTarget && validType && credentialsValid && (!writingSecret || secure);
  function issue(value: string, ok: boolean, message: string) {
    return (value || review) && !ok ? message : undefined;
  }
  function choose(next: Source) {
    const preset = isQueueSource(next) ? queueSources[next] : undefined;
    setSource(next);
    setAuth(preset ? 'existing' : 'none');
    setEventType(preset?.eventType ?? '');
    setQueue('');
    setRegion('');
    setSecretName('');
    clearCredentials();
    setError(undefined);
    setNotice(undefined);
    setReview(0);
  }
  function clearCredentials() { credentialRequest.current = undefined; setUsername(''); setPassword(''); setToken(''); }
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy || !valid) return;
    setBusy(true); setError(undefined); setNotice(undefined);
    const sessionToken = session.token();
    const live = () => mounted.current && session.token() === sessionToken;
    const service = integrationsApi(api, namespace);
    let reference = auth === 'existing' ? secretName : undefined;
    if (writingSecret) {
      const value = auth === 'token' ? { token } : auth === 'creds' ? { creds: token } : auth === 'user' ? { user: username, password } : auth === 'sasl' ? { mechanism, username, password } : { accessKeyId: username, secretAccessKey: password, ...(token ? { sessionToken: token } : {}) };
      const requestId = credentialRequest.current ??= crypto.randomUUID();
      reference = `integration-${requestId}`;
      try { await service.credentials(reference, JSON.stringify(value), requestId); }
      catch {
        if (live()) { setNotice('failed'); setBusy(false); }
        return;
      }
      if (!live()) return;
      clearCredentials(); setSecretName(reference); setAuth('existing');
      setNotice('saved');
    }
    const body: ConnectorInput = { slug, kind, settings: kind === 'NATS' ? { servers: addresses, stream, consumer, ...(filter ? { filterSubject: filter } : {}) } : kind === 'KAFKA' ? { servers: addresses, topic, startFrom } : { queueUrl: queue, region }, ...(reference ? { secretName: reference } : {}), ...(eventType ? { defaultEventType: eventType } : {}), ratePerSecond: connector?.ratePerSecond ?? 200, status };
    try {
      await service.save(body, connector?.id);
      if (!live()) return;
      await queries.invalidateQueries({ queryKey: ['integrations', namespace] });
      if (live()) { announce(`Integration ${slug} saved.`); onClose(); }
    } catch (problem) { if (live()) setError(problem); }
    finally { if (live()) setBusy(false); }
  }
  return <form className="integration-form" ref={form} onSubmit={(event) => { void submit(event); }} noValidate>
    <fieldset disabled={busy}>
      <Field label="Name" error={issue(slug, validName, 'Start with a letter and avoid trailing or consecutive hyphens. Use 3–63 lowercase letters, digits or hyphens.')} hint="A unique name of 3–63 lower-case letters, digits and hyphens."><input value={slug} onChange={(event) => setSlug(event.target.value)} disabled={!!connector} maxLength={63} autoComplete="off" /></Field>
      <Field label="Type">
        <select value={source} disabled={!!connector} onChange={event => choose(event.target.value as Source)}>
          {sourceKeys.map(key => <option key={key} value={key}>{sourceLabel(key)}</option>)}
        </select>
      </Field>
      {guide ? <Banner tone="info" title="Set up in AWS">
        <span>{guide.setup}</span> Allow the queue host on port 443 in Network access. This saves an SQS connector.
      </Banner> : null}
      {kind !== 'SQS' ? <Field label="Servers" hint="One host:port per line. Use tls://host:port for TLS. Do not include credentials in addresses." error={issue(servers, validServers, 'Enter broker host:port addresses without credentials, paths or query strings.') ?? (writingSecret && !secure ? 'Use TLS broker addresses before saving credentials.' : undefined)}><textarea value={servers} onChange={(event) => setServers(event.target.value)} rows={2} spellCheck={false} /></Field> : <>
        <Field label="Queue URL" error={issue(queue, validQueue, source === 'S3' && queue.endsWith('.fifo') ? 'Use a standard SQS queue for S3 notifications.' : 'Enter the HTTPS URL of the SQS queue without credentials or query parameters.')}>
          <input value={queue} placeholder="https://sqs.us-east-1.amazonaws.com/123456789012/payments" onChange={event => {
            const url = event.target.value;
            setQueue(url);
            const detected = /^https:\/\/sqs[.-]([a-z0-9-]+)\.amazonaws\.com\b/.exec(url)?.[1];
            if (guide && detected) setRegion(detected);
          }} />
        </Field>
        <Field label="AWS region" error={issue(region, validRegion, 'Enter the region of the SQS queue, for example us-east-1.')}>
          <input value={region} onChange={event => setRegion(event.target.value)} />
        </Field>
      </>}
      {kind === 'KAFKA' ? <><Field label="Topic" error={issue(topic, !!topic.trim(), 'Enter the topic name.')}><input value={topic} onChange={(event) => setTopic(event.target.value)} /></Field><Field label="Initial offset"><select value={startFrom} onChange={(event) => setStartFrom(event.target.value as 'earliest' | 'latest')}><option value="earliest">Earliest</option><option value="latest">Latest</option></select></Field></> : null}
      {kind === 'NATS' ? <><Field label="Stream" error={issue(stream, !!stream.trim(), 'Enter the stream name.')}><input value={stream} onChange={(event) => setStream(event.target.value)} /></Field><Field label="Durable consumer" error={issue(consumer, !!consumer.trim(), 'Enter the durable consumer name.')}><input value={consumer} onChange={(event) => setConsumer(event.target.value)} /></Field><Field label="Subject filter (optional)"><input value={filter} onChange={(event) => setFilter(event.target.value)} /></Field></> : null}
      <Field label="Authentication"><select value={auth} onChange={(event) => { setAuth(event.target.value as Auth); clearCredentials(); }}>{!guide ? <option value="none">No credentials</option> : null}<option value="existing">Existing secret reference</option>{canSecret && kind === 'NATS' ? <><option value="token">Token</option><option value="user">Username and password</option><option value="creds">NATS credentials file contents</option></> : null}{canSecret && kind === 'KAFKA' ? <option value="sasl">SASL username and password</option> : null}{canSecret && kind === 'SQS' ? <option value="aws">AWS access keys</option> : null}</select></Field>
      {auth === 'existing' ? <Field label="Secret reference" error={issue(secretName, validReference, 'Start with a lowercase letter. Use up to 64 lowercase letters, digits, dots, underscores or hyphens.')} hint="An existing credential secret in this namespace. Stored values are never shown."><input value={secretName} onChange={(event) => setSecretName(event.target.value)} autoComplete="off" /></Field> : null}
      {auth === 'sasl' ? <Field label="SASL mechanism"><select value={mechanism} onChange={(event) => { credentialRequest.current = undefined; setMechanism(event.target.value); }}><option>PLAIN</option><option>SCRAM-SHA-256</option><option>SCRAM-SHA-512</option></select></Field> : null}
      {['user', 'sasl', 'aws'].includes(auth) ? <><Field label={auth === 'aws' ? 'Access key ID' : 'Username'} error={issue(username, !!username.trim(), 'Enter the credential identifier.')}><input value={username} onChange={(event) => { credentialRequest.current = undefined; setUsername(event.target.value); }} autoComplete="off" /></Field><Field label={auth === 'aws' ? 'Secret access key' : 'Password'} error={issue(password, !!password, 'Enter the credential value.')}><input type="password" value={password} onChange={(event) => { credentialRequest.current = undefined; setPassword(event.target.value); }} autoComplete="new-password" /></Field></> : null}
      {['token', 'creds', 'aws'].includes(auth) ? <Field label={auth === 'creds' ? 'Credentials file contents' : auth === 'aws' ? 'Session token (optional)' : 'Token'} error={issue(token, auth === 'aws' || !!token.trim(), 'Enter the credential value.')}>{auth === 'creds' ? <textarea value={token} onChange={(event) => { credentialRequest.current = undefined; setToken(event.target.value); }} autoComplete="off" spellCheck={false} rows={4} /> : <input type="password" value={token} onChange={(event) => { credentialRequest.current = undefined; setToken(event.target.value); }} autoComplete="new-password" />}</Field> : null}
      {!canSecret ? <p className="hint">Entering new credentials requires secret:manage permission. You can reference an existing secret.</p> : null}
      <Field label={guide ? 'Default event type' : 'Default event type (optional)'} error={issue(eventType, validType, 'Start with a letter or digit. Use up to 128 letters, digits, dots, colons, underscores or hyphens.')}><input value={eventType} onChange={(event) => setEventType(event.target.value)} /></Field>
      <Field label="Status" hint="Activating starts consumption. Existing messages may be processed according to the broker settings."><select value={status} onChange={(event) => setStatus(event.target.value as Connector['status'])}><option value="PAUSED">Paused</option><option value="ACTIVE">Active</option></select></Field>
    </fieldset>
    {notice === 'failed' ? <Banner tone="error">Credentials could not be saved. Check secret:manage permission and the namespace secret configuration, then retry.</Banner> : null}
    {notice === 'saved' ? <Banner tone="info">Credentials saved. If saving the integration fails, retry to attach the saved credential reference.</Banner> : null}
    {error ? <ErrorState error={error} what="Saving the integration" /> : null}
    <div className="dialog-actions">
      {!valid && !busy ? <Button className="review-fields" onClick={() => setReview(count => count + 1)}>Review fields</Button> : null}
      <Button disabled={busy} onClick={onClose}>Cancel</Button><Button type="submit" variant="primary" disabled={busy || !valid}>{busy ? 'Saving…' : 'Save integration'}</Button></div>
  </form>;
}
