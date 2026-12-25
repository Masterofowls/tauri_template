import type { ComponentProps, ReactNode } from 'react';
import { useId } from 'react';

export interface ButtonProps extends ComponentProps<'button'> {
  /** At most one `primary` in a window. */
  kind?: 'primary' | 'plain';
  icon?: ReactNode;
}

/** Without `children` it needs `aria-label`. */
export function Button({ kind, icon, className = '', children, ...rest }: ButtonProps) {
  return (
    <button
      type="button"
      className={`nd-button ${className}`}
      data-kind={kind}
      data-icon-only={icon && !children ? '' : undefined}
      {...rest}
    >
      {icon}
      {children}
    </button>
  );
}

export interface TextFieldProps extends ComponentProps<'input'> {
  label: string;
  error?: string;
}

export function TextField({ label, error, id, className = '', ...rest }: TextFieldProps) {
  const ownId = useId();
  const inputId = id ?? ownId;
  return (
    <div className="nd-label">
      <label htmlFor={inputId}>{label}</label>
      <input
        id={inputId}
        className={`nd-field ${className}`}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? `${inputId}-error` : undefined}
        autoComplete="off"
        {...rest}
      />
      {error && (
        <span id={`${inputId}-error`} className="nd-error" role="alert">
          {error}
        </span>
      )}
    </div>
  );
}

export interface SelectProps<T extends string> extends Omit<
  ComponentProps<'select'>,
  'value' | 'onChange'
> {
  value: T;
  options: readonly { value: T; label: string }[];
  onChange: (value: T) => void;
}

export function Select<T extends string>({
  value,
  options,
  onChange,
  className = '',
  ...rest
}: SelectProps<T>) {
  return (
    <select
      className={`nd-select ${className}`}
      value={value}
      onChange={(event) => onChange(event.target.value as T)}
      {...rest}
    >
      {options.map((option) => (
        <option key={option.value} value={option.value}>
          {option.label}
        </option>
      ))}
    </select>
  );
}

export interface SwitchProps extends Omit<ComponentProps<'input'>, 'checked' | 'onChange'> {
  checked: boolean;
  onChange: (checked: boolean) => void;
}

// The browser itself tells the state of a checkbox to a screen reader.
// oxlint-disable jsx-a11y/role-has-required-aria-props
export function Switch({ checked, onChange, className = '', ...rest }: SwitchProps) {
  return (
    <input
      type="checkbox"
      role="switch"
      className={`nd-switch ${className}`}
      checked={checked}
      onChange={(event) => onChange(event.target.checked)}
      {...rest}
    />
  );
}

// oxlint-enable jsx-a11y/role-has-required-aria-props

/** Without `value` the length of the work is not known. */
export function Progress({ value, label }: { value?: number; label: string }) {
  return value === undefined ? (
    <div className="nd-spinner" role="progressbar" aria-label={label} />
  ) : (
    <progress className="nd-progress" max={100} value={value} aria-label={label} />
  );
}
