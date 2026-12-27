/** Hands an error of the app's own code to the page, as if nothing had caught it. */
export const report = (error: unknown): void => reportError(error)
