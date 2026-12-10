/**
 * The options of a select, with the selected value among them even before the list has loaded.
 * Render the result as one keyed `v-for`: a second `SelectItem` for the selected value (a
 * fallback beside the list) blanks the trigger, because reka-ui unregisters options by value, so
 * the fallback leaving takes the loaded item's label with it.
 */
export function withSelected(values: readonly string[], selected: string): string[] {
  return values.includes(selected) ? [...values] : [selected, ...values];
}
