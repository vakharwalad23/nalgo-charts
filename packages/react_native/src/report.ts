declare const ErrorUtils: { reportError(error: unknown): void }

/** Hands an error of the app's own code to React Native, as if nothing had caught it. */
export const report = (error: unknown): void => ErrorUtils.reportError(error)
