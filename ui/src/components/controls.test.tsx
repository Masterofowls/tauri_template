import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { Button, TextField } from './controls.tsx';

it('ties the label and the error to the field', () => {
  const { rerender } = render(<TextField label="Name" />);
  const field = screen.getByRole('textbox', { name: 'Name' });
  expect(field).toBeValid();
  rerender(<TextField label="Name" error="Enter a name" />);
  expect(field).toBeInvalid();
  expect(field).toHaveAccessibleDescription('Enter a name');
});

it('does not submit a form unless it is told to', () => {
  render(<Button icon={<svg />} aria-label="Refresh" />);
  const button = screen.getByRole('button', { name: 'Refresh' });
  expect(button).toHaveAttribute('type', 'button');
  expect(button).toHaveAttribute('data-icon-only');
});
