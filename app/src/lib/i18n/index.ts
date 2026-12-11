import { en, type Messages } from "./en";

/** The active message catalog. Only English exists for now. */
export const m: Messages = en;

/** Fills {placeholders} in a message. Unknown placeholders are left visible on purpose.
 *  `{n|game|games}` picks the singular when the value of `n` is 1, else the plural. */
export function fmt(message: string, values: Record<string, string | number>): string {
  return message
    .replace(/\{(\w+)\|([^|{}]*)\|([^|{}]*)\}/g, (match, key: string, one: string, other: string) =>
      key in values ? (isOne(values[key]) ? one : other) : match,
    )
    .replace(/\{(\w+)\}/g, (match, key: string) => (key in values ? String(values[key]) : match));
}

/** 1, "1" or a formatted "1" counts as one; anything else as more. */
function isOne(value: string | number): boolean {
  return Number(String(value).replace(/[^\d.-]/g, "")) === 1;
}
