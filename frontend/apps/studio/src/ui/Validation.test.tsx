import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import { renderApp } from '../../test/render';
import { SignIn } from '../app/SignIn';
import { Banner } from './Banner';

it('uses Studio validation for an invalid access token and clears it on edit', async () => {
  const user = userEvent.setup();
  renderApp(<SignIn />);
  const token = screen.getByLabelText('Access token');
  expect(token.closest('form')).toHaveAttribute('novalidate');
  await user.type(token, 'invalid');
  await user.tab();
  expect(token).toHaveAttribute('aria-invalid', 'true');
  expect(token).toHaveAccessibleDescription(/Enter a valid access token/);
  expect(screen.getByRole('alert').querySelector('svg')).toHaveAttribute('aria-hidden', 'true');
  await user.clear(token);
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
});

it('keeps a readable error alongside a decorative status icon', () => {
  renderApp(<Banner tone="error" title="Could not save">Review the settings.</Banner>);
  expect(screen.getByRole('alert')).toHaveTextContent('Could not save Review the settings.');
  expect(screen.getByRole('alert').querySelector('svg')).toHaveAttribute('aria-hidden', 'true');
});
