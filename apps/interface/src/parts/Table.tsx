// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / Table
//  Rows to scan, columns to sort, arrow keys to move.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useId, useMemo, useState, type KeyboardEvent, type ReactNode } from "react";

export interface Column<T> {
  key: string;
  label: string;
  cell: (row: T) => ReactNode;
  /** What the column sorts by. Leave it out and the column does not sort. */
  sort?: (row: T) => number | string;
  /** "num" lines figures up on the right. "fill" takes the room that is left. */
  className?: string;
}

interface Props<T> {
  label: string;
  rows: T[];
  columns: Column<T>[];
  idOf: (row: T) => string;
  chosen?: string;
  choose: (id: string) => void;
  /** The order it opens in. Without one, the rows keep the order they came in. */
  order?: Order;
  empty: string;
  rowClass?: (row: T) => string | undefined;
}

interface Order {
  key: string;
  down: boolean;
}

export function Table<T>({ label, rows, columns, idOf, chosen, choose, order: first, empty, rowClass }: Props<T>) {
  const [order, setOrder] = useState<Order | undefined>(first);
  const base = useId();

  const sorted = useMemo(() => {
    const by = columns.find((c) => c.key === order?.key)?.sort;
    if (!by || !order) return rows;
    return [...rows].sort((a, b) => {
      const [x, y] = [by(a), by(b)];
      const result = typeof x === "number" && typeof y === "number" ? x - y : String(x).localeCompare(String(y));
      return order.down ? -result : result;
    });
  }, [rows, columns, order]);

  const at = sorted.findIndex((row) => idOf(row) === chosen);
  const rowId = (index: number) => `${base}-${index}`;

  const sortBy = (column: Column<T>) => {
    if (!column.sort) return;
    // Figures start with the largest, names with A.
    const numeric = rows.length > 0 && typeof column.sort(rows[0]!) === "number";
    setOrder(order?.key === column.key ? { key: column.key, down: !order.down } : { key: column.key, down: numeric });
  };

  const move = (event: KeyboardEvent) => {
    const steps: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, PageDown: 10, PageUp: -10 };
    let next: number | undefined;
    if (event.key in steps) next = Math.min(Math.max((at < 0 ? -1 : at) + steps[event.key]!, 0), sorted.length - 1);
    if (event.key === "Home") next = 0;
    if (event.key === "End") next = sorted.length - 1;
    if (next === undefined || !sorted[next]) return;
    event.preventDefault();
    choose(idOf(sorted[next]!));
    document.getElementById(rowId(next))?.scrollIntoView({ block: "nearest" });
  };

  return (
    <div
      className="table"
      tabIndex={0}
      role="grid"
      aria-label={label}
      aria-activedescendant={at >= 0 ? rowId(at) : undefined}
      onKeyDown={move}
    >
      <table>
        <thead>
          <tr>
            {columns.map((column) => (
              <th
                key={column.key}
                scope="col"
                className={column.className}
                aria-sort={order?.key === column.key ? (order.down ? "descending" : "ascending") : undefined}
              >
                {column.sort ? (
                  <button type="button" tabIndex={-1} onClick={() => sortBy(column)}>
                    {column.label}
                  </button>
                ) : (
                  column.label
                )}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {sorted.map((row, index) => {
            const id = idOf(row);
            return (
              <tr
                key={id}
                id={rowId(index)}
                aria-selected={id === chosen}
                className={rowClass?.(row)}
                onClick={() => choose(id)}
              >
                {columns.map((column) => (
                  <td key={column.key} className={column.className}>
                    {column.cell(row)}
                  </td>
                ))}
              </tr>
            );
          })}
        </tbody>
      </table>
      {sorted.length === 0 && <p className="empty">{empty}</p>}
    </div>
  );
}
