import { fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { DateTimePicker } from './DateTimePicker';

it('keeps direct ISO typing and exposes it to FormData', async () => {
  const user = userEvent.setup();
  render(<form noValidate aria-label="filters"><label htmlFor="from">From</label><DateTimePicker id="from" name="from" /></form>);
  const input = screen.getByLabelText('From');
  await user.type(input, '2026-12-01T09:15:00+02:00');
  expect(new FormData(screen.getByRole<HTMLFormElement>('form')).get('from')).toBe('2026-12-01T09:15:00+02:00');
});

it('does not replace invalid typed text until a calendar choice is applied', async () => {
  const user = userEvent.setup();
  render(<><label htmlFor="when">When</label><DateTimePicker id="when" value="leave this alone" onValueChange={vi.fn()} /></>);
  await user.click(screen.getByRole('button', { name: 'Open date and time picker' }));
  expect(screen.getByRole('dialog', { name: 'Choose date and time' })).toBeVisible();
  expect(screen.getByLabelText('When')).toHaveValue('leave this alone');
  await user.click(screen.getByRole('button', { name: 'Cancel date and time choice' }));
  expect(screen.getByLabelText('When')).toHaveValue('leave this alone');
});

it('chooses a calendar day and local time only when applied', async () => {
  const user = userEvent.setup();
  const change = vi.fn();
  render(<><label htmlFor="when">When</label><DateTimePicker id="when" value="2026-12-01T09:00:00Z" onValueChange={change} /></>);
  await user.click(screen.getByRole('button', { name: 'Open date and time picker' }));
  const dialog = screen.getByRole('dialog', { name: 'Choose date and time' });
  await user.clear(within(dialog).getByLabelText('Local time'));
  await user.type(within(dialog).getByLabelText('Local time'), '14:30');
  await user.click(within(dialog).getByRole('button', { name: 'Use date and time' }));
  const chosen = change.mock.calls.at(-1)?.[0] as string;
  expect(chosen).toBe(new Date(2026, 11, 1, 14, 30).toISOString());
});

it('keeps calendar choices in local form for filters that convert them on submit', async () => {
  const user = userEvent.setup();
  render(<form noValidate aria-label="filters"><label htmlFor="from">From</label><DateTimePicker id="from" name="from" output="local" defaultValue="2026-12-01T09:00" /></form>);
  await user.click(screen.getByRole('button', { name: 'Open date and time picker' }));
  const dialog = screen.getByRole('dialog', { name: 'Choose date and time' });
  await user.clear(within(dialog).getByLabelText('Local time'));
  await user.type(within(dialog).getByLabelText('Local time'), '14:30');
  await user.click(within(dialog).getByRole('button', { name: 'Use date and time' }));
  expect(screen.getByLabelText('From')).toHaveValue('2026-12-01T14:30');
  expect(new FormData(screen.getByRole<HTMLFormElement>('form')).get('from')).toBe('2026-12-01T14:30');
});

it('moves through days with the keyboard and restores focus when cancelled', async () => {
  const user = userEvent.setup();
  render(<><label htmlFor="when">When</label><DateTimePicker id="when" value="2026-12-01T09:00:00Z" onValueChange={vi.fn()} /></>);
  const trigger = screen.getByRole('button', { name: 'Open date and time picker' });
  await user.click(trigger);
  const selected = screen.getByRole('button', { name: /December 1, 2026/i });
  expect(selected).toHaveFocus();
  fireEvent.keyDown(selected, { key: 'ArrowRight' });
  expect(await screen.findByRole('button', { name: /December 2, 2026/i })).toHaveFocus();
  fireEvent.keyDown(document.activeElement as Element, { key: 'Escape' });
  expect(trigger).toHaveFocus();
});

it('preserves native form reset behaviour', async () => {
  const user = userEvent.setup();
  render(<form noValidate aria-label="filters"><label htmlFor="from">From</label><DateTimePicker id="from" name="from" defaultValue="2026-01-01T00:00" /><button type="reset">Clear</button></form>);
  const input = screen.getByLabelText('From');
  await user.clear(input);
  await user.type(input, '2026-03-03T03:03');
  await user.click(screen.getByRole('button', { name: 'Clear' }));
  expect(input).toHaveValue('2026-01-01T00:00');
  expect(new FormData(screen.getByRole<HTMLFormElement>('form')).get('from')).toBe('2026-01-01T00:00');
});
