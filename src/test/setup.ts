import { configure, getConfig } from "@testing-library/react";
import "@testing-library/jest-dom/vitest";
import { vi } from "vitest";

// Long App flows take ~2 s alone but passed 5 s in the pre-push hook, which
// runs them while Rust compiles; one global cap replaces per-test ones. It is
// set here because bunfig.toml has no key for it and Vitest (coverage) shares
// this file.
vi.setConfig({ testTimeout: 15_000 });

// App.test renders the whole shell; with every worker busy a findBy can
// need more than the default 1 s (long load-then-phases flows reached 5 s
// under the pre-push hook) and fail intermittently.
configure({ asyncUtilTimeout: 5_000 });

// findBy and waitFor could return before React ran the effects of that render
// (React queues them with setImmediate). Under `bun test` on a loaded machine a
// focus test failed 35 of 480 times; with one more setImmediate turn, 0 of 480
// (2026-12-27). The real one is kept: a test with fake timers must not hang.
const realSetImmediate = globalThis.setImmediate;
const { asyncWrapper } = getConfig();
configure({
  asyncWrapper: async (callback) => {
    const result = await asyncWrapper(callback);
    await new Promise<void>((resolve) => { realSetImmediate(resolve); });
    return result;
  },
});

// QA-05: `npm run test:locale` runs the suite as on a
// machine with that regional setting, so assertions cannot depend on the
// separators of the machine that runs them.
const forcedLocale = process.env.COLUMNIA_TEST_LOCALE;
if (forcedLocale) {
  const NativeNumberFormat = Intl.NumberFormat;
  const NativeDateTimeFormat = Intl.DateTimeFormat;
  const withLocale = (locales: Intl.LocalesArgument | undefined) => locales ?? forcedLocale;
  Intl.NumberFormat = Object.assign(
    function NumberFormat(locales?: Intl.LocalesArgument, options?: Intl.NumberFormatOptions) {
      return new NativeNumberFormat(withLocale(locales), options);
    },
    NativeNumberFormat,
  ) as typeof Intl.NumberFormat;
  Intl.DateTimeFormat = Object.assign(
    function DateTimeFormat(locales?: Intl.LocalesArgument, options?: Intl.DateTimeFormatOptions) {
      return new NativeDateTimeFormat(withLocale(locales), options);
    },
    NativeDateTimeFormat,
  ) as typeof Intl.DateTimeFormat;
  const nativeNumberToLocale = Number.prototype.toLocaleString;
  // QA-05: the suite runs as on a machine with another locale; only the
  // default locale changes, the formatting stays native.
  // oxlint-disable-next-line no-extend-native
  Number.prototype.toLocaleString = function toLocaleString(locales?: Intl.LocalesArgument, options?: Intl.NumberFormatOptions) {
    return nativeNumberToLocale.call(this, withLocale(locales), options);
  };
  const nativeDateToLocale = Date.prototype.toLocaleString;
  // oxlint-disable-next-line no-extend-native
  Date.prototype.toLocaleString = function toLocaleString(locales?: Intl.LocalesArgument, options?: Intl.DateTimeFormatOptions) {
    return nativeDateToLocale.call(this, withLocale(locales), options);
  };
}
