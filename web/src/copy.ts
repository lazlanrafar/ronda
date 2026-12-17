/** Copies the text of a field and returns what to tell the user. */
export async function copy(field: HTMLInputElement | HTMLTextAreaElement): Promise<string> {
  try {
    // The clipboard API is missing on plain http. The old command still works there.
    if (navigator.clipboard) await navigator.clipboard.writeText(field.value)
    else {
      field.select()
      if (!document.execCommand('copy')) throw new Error()
    }
    return 'Copied.'
  } catch {
    field.select()
    return 'Press Ctrl+C or Cmd+C to copy.'
  }
}
