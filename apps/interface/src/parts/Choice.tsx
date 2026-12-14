// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / Choice
//  A row of buttons where one is always pressed.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

interface Props<T extends string> {
  label: string;
  options: readonly (readonly [T, string])[];
  chosen: T | null;
  choose: (value: T) => void;
  strong?: boolean;
}

export function Choice<T extends string>({ label, options, chosen, choose, strong }: Props<T>) {
  return (
    <div className={strong ? "choice strong" : "choice"} role="group" aria-label={label}>
      {options.map(([value, text]) => (
        <button key={value} type="button" aria-pressed={value === chosen} onClick={() => choose(value)}>
          {text}
        </button>
      ))}
    </div>
  );
}
