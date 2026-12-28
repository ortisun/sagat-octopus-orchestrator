import { useState } from 'react';
import { ArrowRight } from 'lucide-react';
import { StudioMark } from './StudioMark';
import type { FormEvent } from 'react';
import { endpoints } from '../api/endpoints';
import { isApiError } from '../api/errors';
import { startLogin } from '../auth/oidc';
import type { OidcSettings } from '../auth/oidc';
import { SessionStore } from '../auth/session';
import { Banner } from '../ui/Banner';
import { Button } from '../ui/Button';
import { Field } from '../ui/Field';
import { useApp, useSession } from './context';

const REASONS = {
  expired: 'Your session ended because the token expired.',
  rejected: 'The platform no longer accepts your token.',
  'signed-out': '',
} as const;

/** The way in: a bearer token pasted by the user, kept in memory only (D144). */
export function SignIn() {
  const { session, api, settings } = useApp();
  const { ended } = useSession();
  const [token, setToken] = useState('');
  const [error, setError] = useState<string | undefined>();
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setError(undefined);
    setBusy(true);
    try {
      await session.signIn(token, (candidate) => endpoints(api.withToken(candidate)).authContext());
      setToken('');
    } catch (cause) {
      setError(isApiError(cause) && cause.status === 403 ? 'That token is valid but has no access here.' : cause instanceof Error ? cause.message : 'Sign-in failed.');
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="signin" id="main">
      <div className="signin-brand">
        <StudioMark />
        <h1>Sagat Studio</h1>
      </div>
      {ended !== undefined && REASONS[ended] !== '' ? <Banner tone="warn">{REASONS[ended]}</Banner> : null}
      <form noValidate onSubmit={(event) => void submit(event)}>
        <Field label="Access token" hint="A token issued for you by your identity provider. It stays in this page's memory and is gone when you close or reload it." {...(error ? { error } : {})}>
          <textarea
            value={token}
            onChange={(event) => { setToken(event.target.value); setError(undefined); }}
            onBlur={() => {
              if (token && !SessionStore.looksLikeToken(token.trim())) setError('Enter a valid access token with three parts separated by dots.');
            }}
            rows={4}
            spellCheck={false}
            autoComplete="off"
            autoCapitalize="off"
            required
            aria-required="true"
          />
        </Field>
        <Button type="submit" variant="primary" disabled={busy || !SessionStore.looksLikeToken(token.trim())}>
          {busy ? 'Signing in…' : 'Sign in'}
          <ArrowRight size={16} aria-hidden="true" />
        </Button>
      </form>
      {settings.oidc ? (
        <section aria-labelledby="sso">
          <h2 id="sso">Or sign in with your organisation</h2>
          <Button
            onClick={() => {
              setError(undefined);
              void startLogin(settings.oidc as OidcSettings).catch((cause: unknown) => setError(cause instanceof Error ? cause.message : 'Sign-in failed.'));
            }}
          >
            Sign in with your organisation
          </Button>
        </section>
      ) : null}
    </main>
  );
}
